//! What an encrypted file says of itself without a key (ADR-172, 7): its
//! format, and who or what opens it. Read from its first bytes as the
//! formats are written (age: C2SP's age-encryption.org/v1; OpenPGP: RFC
//! 9580's packets), no key read and no program run.

use base64::Engine as _;

/// How much of a file is read for its header: an age header of many
/// recipients, or OpenPGP's session key packets, fit well within.
pub const HEAD: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Format {
    Age,
    OpenPgp,
}

/// What opens a file: a passphrase, or a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opener {
    Passphrase,
    /// A key of age's (`X25519`, `mlkem768x25519`, a plugin's), whose
    /// recipient the file does not name.
    AgeKey {
        kind: String,
    },
    /// An SSH key, which the file names by the first four bytes of its
    /// public key's SHA-256 (the stanza's tag).
    SshKey {
        kind: String,
        tag: [u8; 4],
    },
    /// An OpenPGP key, by its 64-bit id (hexadecimal, upper case), or a
    /// recipient left unnamed.
    PgpKey {
        id: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub format: Format,
    pub armored: bool,
    /// What opens it, each once: an age key is not named, so several of
    /// one kind are one here.
    pub openers: Vec<Opener>,
    /// How many recipients it says, equal ones and those that say nothing
    /// (grease) counted; `None` where it goes on past what was read.
    pub recipients: Option<usize>,
}

impl Header {
    /// Whether a passphrase alone opens it.
    pub fn by_passphrase(&self) -> bool {
        self.openers.contains(&Opener::Passphrase)
    }

    /// Whether `openers` is all that opens it, one opener a recipient: what
    /// may be encrypted again for the same. Else someone it was for could
    /// be left out unseen.
    pub fn names_all(&self) -> bool {
        self.recipients == Some(self.openers.len())
    }
}

/// The header of an encrypted file from its first bytes, if it is one.
pub fn read(head: &[u8]) -> Option<Header> {
    let start = head.strip_prefix(b"\xef\xbb\xbf").unwrap_or(head);
    let (format, armored, (openers, recipients)) = if start.starts_with(b"age-encryption.org/v1\n")
    {
        (Format::Age, false, age(start))
    } else if let Some(bytes) = armored(start, "AGE ENCRYPTED FILE") {
        (Format::Age, true, age(&bytes))
    } else if let Some(bytes) = armored(start, "PGP MESSAGE") {
        (Format::OpenPgp, true, pgp(&bytes)?)
    } else {
        (Format::OpenPgp, false, pgp(start)?)
    };
    Some(Header {
        format,
        armored,
        openers,
        recipients,
    })
}

/// The bytes inside an ASCII armor of `label`, as far as `head` holds
/// them: its header lines (OpenPGP's `Key: value`) and checksum left out.
fn armored(head: &[u8], label: &str) -> Option<Vec<u8>> {
    let text = String::from_utf8_lossy(head);
    let begin = format!("-----BEGIN {label}-----");
    let body = text.trim_start().strip_prefix(&begin)?;
    let mut encoded = String::new();
    for line in body.lines() {
        let line = line.trim();
        if line.starts_with("-----END") || line.starts_with('=') {
            break;
        }
        if line.contains(':') || line.is_empty() {
            continue;
        }
        encoded.push_str(line);
    }
    // A head cut within the armor: only whole groups of four decode.
    encoded.truncate(encoded.len() / 4 * 4);
    base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
}

/// age's recipient stanzas: `-> type args…` lines up to `---`; and how
/// many there are, where that end was read.
fn age(bytes: &[u8]) -> (Vec<Opener>, Option<usize>) {
    let text = String::from_utf8_lossy(bytes);
    let mut openers = Vec::new();
    let mut count = 0;
    for line in text.lines().skip(1) {
        if line.starts_with("---") {
            return (openers, Some(count));
        }
        let Some(stanza) = line.strip_prefix("-> ") else {
            continue;
        };
        count += 1;
        let mut parts = stanza.split(' ');
        let kind = parts.next().unwrap_or_default();
        let opener = match kind {
            "scrypt" => Opener::Passphrase,
            "ssh-ed25519" | "ssh-rsa" => {
                let tag = parts.next().and_then(|tag| {
                    let tag = base64::engine::general_purpose::STANDARD_NO_PAD
                        .decode(tag)
                        .ok()?;
                    <[u8; 4]>::try_from(tag.as_slice()).ok()
                });
                match tag {
                    Some(tag) => Opener::SshKey {
                        kind: kind.to_owned(),
                        tag,
                    },
                    None => Opener::AgeKey {
                        kind: kind.to_owned(),
                    },
                }
            }
            // A stanza a sender adds to hide the others' count says nothing.
            kind if kind.ends_with("-grease") || kind.is_empty() => continue,
            kind => Opener::AgeKey {
                kind: kind.to_owned(),
            },
        };
        if !openers.contains(&opener) {
            openers.push(opener);
        }
    }
    (openers, None)
}

/// OpenPGP's session key packets before the encrypted data: one a
/// recipient (tag 1), or a passphrase (tag 3); and how many there are,
/// where the encrypted data after them was reached. `None` where the bytes
/// are no OpenPGP message.
fn pgp(bytes: &[u8]) -> Option<(Vec<Opener>, Option<usize>)> {
    let mut at = 0;
    let mut openers = Vec::new();
    let mut count = 0;
    while at < bytes.len() {
        let (tag, body, next) = packet(bytes, at)?;
        match tag {
            1 => {
                count += 1;
                let id = match body.first()? {
                    3 => body.get(1..9).map(<[u8]>::to_vec),
                    // Version 6 names the key by its version and
                    // fingerprint, the last eight bytes its id.
                    6 => {
                        let count = usize::from(*body.get(1)?);
                        let named = body.get(2..2 + count)?;
                        (count > 1).then(|| named[named.len().saturating_sub(8)..].to_vec())
                    }
                    _ => return None,
                };
                let id = id.filter(|id| id.iter().any(|b| *b != 0)).map(|id| {
                    id.iter().fold(String::new(), |mut hex, b| {
                        use std::fmt::Write as _;
                        let _ = write!(hex, "{b:02X}");
                        hex
                    })
                });
                let opener = Opener::PgpKey { id };
                if !openers.contains(&opener) {
                    openers.push(opener);
                }
            }
            3 => {
                count += 1;
                if !openers.contains(&Opener::Passphrase) {
                    openers.push(Opener::Passphrase);
                }
            }
            // The encrypted data: what opens it was said before.
            18 | 20 | 9 => return (!openers.is_empty()).then_some((openers, Some(count))),
            // A marker packet may come first; anything else is no message.
            10 => {}
            _ => return None,
        }
        match next {
            Some(next) => at = next,
            // Cut within a packet: more recipients than what was read.
            None if at > 0 => break,
            None => return None,
        }
    }
    (!openers.is_empty()).then_some((openers, None))
}

/// The packet at `at`: its tag, its body as far as `bytes` holds it, and
/// where the next starts (`None` when it runs past `bytes` or its length is
/// partial, as only the encrypted data's may be).
fn packet(bytes: &[u8], at: usize) -> Option<(u8, &[u8], Option<usize>)> {
    let first = *bytes.get(at)?;
    if first & 0x80 == 0 {
        return None;
    }
    let (tag, start, len) = if first & 0x40 != 0 {
        let tag = first & 0x3f;
        let l1 = usize::from(*bytes.get(at + 1)?);
        match l1 {
            0..=191 => (tag, at + 2, Some(l1)),
            192..=223 => {
                let l2 = usize::from(*bytes.get(at + 2)?);
                (tag, at + 3, Some(((l1 - 192) << 8) + l2 + 192))
            }
            255 => {
                let b = bytes.get(at + 2..at + 6)?;
                (
                    tag,
                    at + 6,
                    Some(u32::from_be_bytes(b.try_into().ok()?) as usize),
                )
            }
            _ => (tag, at + 2, None),
        }
    } else {
        let tag = (first >> 2) & 0x0f;
        match first & 0x03 {
            0 => (tag, at + 2, Some(usize::from(*bytes.get(at + 1)?))),
            1 => {
                let b = bytes.get(at + 1..at + 3)?;
                (
                    tag,
                    at + 3,
                    Some(usize::from(u16::from_be_bytes(b.try_into().ok()?))),
                )
            }
            2 => {
                let b = bytes.get(at + 1..at + 5)?;
                (
                    tag,
                    at + 5,
                    Some(u32::from_be_bytes(b.try_into().ok()?) as usize),
                )
            }
            _ => (tag, at + 1, None),
        }
    };
    let end = len.map(|len| start.saturating_add(len));
    let body = &bytes[start.min(bytes.len())..end.unwrap_or(bytes.len()).min(bytes.len())];
    Some((tag, body, end.filter(|end| *end <= bytes.len())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_says_its_stanzas() {
        let file = b"age-encryption.org/v1\n-> X25519 abc\nxyz\n-> scrypt c2FsdA 18\nabc\n-> ssh-ed25519 AQIDBA def\nghi\n-> zz-grease x\n--- mac\n\0\x01";
        let header = read(file).unwrap();
        assert_eq!(header.format, Format::Age);
        assert!(!header.armored && header.by_passphrase());
        assert_eq!(
            header.openers,
            [
                Opener::AgeKey {
                    kind: "X25519".into()
                },
                Opener::Passphrase,
                Opener::SshKey {
                    kind: "ssh-ed25519".into(),
                    tag: [1, 2, 3, 4]
                },
            ]
        );
    }

    /// What may be left out is never taken for the whole: a second key of
    /// one kind, which age does not name, one that says nothing, and what
    /// goes on past the bytes read.
    #[test]
    fn a_recipient_unseen_is_known_of() {
        let all = |stanzas: &str| {
            let file = format!("age-encryption.org/v1\n{stanzas}");
            read(file.as_bytes()).unwrap().names_all()
        };
        assert!(all("-> X25519 abc\nxyz\n--- mac\n"));
        assert!(!all("-> X25519 abc\nxyz\n-> X25519 def\nxyz\n--- mac\n"));
        assert!(!all("-> X25519 abc\nxyz\n-> zz-grease x\n--- mac\n"));
        assert!(!all("-> X25519 abc\nxyz\n-> mlkem768"));
        assert!(!all("-> X25519 abc\nxyz\n"));
        let key = |id: u8| [0xc1, 12, 3, 1, 2, 3, 4, 5, 6, 7, id, 18, 0, 0];
        let data = [0xd2, 0xe0, 1, 2, 3];
        let one = [&key(8)[..], &data].concat();
        let two = [&key(8)[..], &key(9), &data].concat();
        assert!(read(&one).unwrap().names_all());
        assert_eq!(read(&two).unwrap().openers.len(), 2);
        assert!(read(&two).unwrap().names_all());
        assert!(!read(&two[..14]).unwrap().names_all(), "cut between");
        assert!(!read(&two[..26]).unwrap().names_all(), "cut within");
    }

    #[test]
    fn armored_age_is_read_inside() {
        let inner = b"age-encryption.org/v1\n-> mlkem768x25519 abc\n--- mac\n";
        let body = base64::engine::general_purpose::STANDARD.encode(inner);
        let file = format!(
            "-----BEGIN AGE ENCRYPTED FILE-----\n{body}\n-----END AGE ENCRYPTED FILE-----\n"
        );
        let header = read(file.as_bytes()).unwrap();
        assert!(header.armored);
        assert_eq!(
            header.openers,
            [Opener::AgeKey {
                kind: "mlkem768x25519".into()
            }]
        );
    }

    /// A message for a key, then for a passphrase too, in the new and the
    /// old packet formats, then the encrypted data.
    #[test]
    fn openpgp_names_its_keys_and_passphrase() {
        let mut file = vec![
            0xc1, 12, 3, 0x22, 0xC9, 0xF3, 0xDD, 0x7A, 0xAA, 0x28, 0xE6, 18, 0, 0,
        ];
        file.extend([0x8c, 4, 4, 9, 3, 10]);
        file.extend([0xd2, 0xe0, 1, 2, 3]);
        let header = read(&file).unwrap();
        assert_eq!(header.format, Format::OpenPgp);
        assert_eq!(
            header.openers,
            [
                Opener::PgpKey {
                    id: Some("22C9F3DD7AAA28E6".into())
                },
                Opener::Passphrase
            ]
        );
        // A hidden recipient is unnamed.
        let hidden = [0xc1, 12, 3, 0, 0, 0, 0, 0, 0, 0, 0, 18, 0, 0, 0xd2, 1, 0];
        assert_eq!(
            read(&hidden).unwrap().openers,
            [Opener::PgpKey { id: None }]
        );
    }

    #[test]
    fn what_is_no_encrypted_file_is_none() {
        assert_eq!(read(b"just some text\n"), None);
        assert_eq!(read(&[0x89, b'P', b'N', b'G']), None);
        // A signature alone (tag 2) is no message.
        assert_eq!(read(&[0xc2, 2, 4, 0]), None);
        assert_eq!(read(b""), None);
    }
}
