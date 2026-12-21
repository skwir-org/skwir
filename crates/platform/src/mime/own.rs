//! Types Skwir knows that no installed database has (ADR-037, amended
//! 2026-12-20): written as the database's own files are, loaded behind
//! every database, so that the system's or the desktop's answer wins once
//! it has one. Only a type a plugin must tell apart, registered (IANA)
//! where it can be, its name and its bytes both.

use super::Mime;

/// age's files (ADR-172), `application/vnd.age` as IANA registered it in
/// 2021: `*.age`, and the header of the binary and the armored form.
pub const AGE: &str = "application/vnd.age";

/// A gocryptfs vault's configuration, `gocryptfs.conf` in the folder it
/// encrypts (ADR-172, 12): no registered type names it.
pub const GOCRYPTFS: &str = "application/x-gocryptfs-config";

/// A Cryptomator vault's file, `vault.cryptomator` in the folder it
/// encrypts (ADR-172, 12).
pub const CRYPTOMATOR: &str = "application/x-cryptomator-vault";

/// A volume of `VeraCrypt`'s in a file (ADR-172, 13): `*.hc`, as it names
/// one, and `*.tc`, as `TrueCrypt` did before it. Its bytes say nothing.
pub const VERACRYPT: &str = "application/x-veracrypt-volume";

/// The `globs2` lines: weight, type, pattern. A vault's file by its whole
/// name: gocryptfs and Cryptomator find it by that name alone.
pub const GLOBS2: &str = "50:application/vnd.age:*.age\n\
    60:application/x-gocryptfs-config:gocryptfs.conf\n\
    60:application/x-cryptomator-vault:vault.cryptomator\n\
    50:application/x-veracrypt-volume:*.hc\n\
    50:application/x-veracrypt-volume:*.tc\n";

/// The `magic` file: each rule's value length is two bytes, big-endian.
pub fn magic() -> Vec<u8> {
    let mut magic = b"MIME-Magic\0\n[60:application/vnd.age]\n".to_vec();
    for header in [
        &b"age-encryption.org/v1\n"[..],
        b"-----BEGIN AGE ENCRYPTED FILE-----",
    ] {
        magic.extend_from_slice(b">0=");
        let len = u16::try_from(header.len()).unwrap_or(0);
        magic.extend_from_slice(&len.to_be_bytes());
        magic.extend_from_slice(header);
        magic.push(b'\n');
    }
    magic
}

/// What people call files of a type of Skwir's own, in the user's
/// language.
pub fn description(m: &Mime) -> Option<String> {
    use skwir_core::words;
    match m.0.as_str() {
        AGE => Some(
            words!(
                mime_own_age = "Encrypted file (age)",
                note = "The type of a file encrypted by age, a file encryption tool: in the Type column and a heading of files grouped by type."
            )
            .say_plain(),
        ),
        GOCRYPTFS => Some(
            words!(
                mime_own_gocryptfs = "gocryptfs vault",
                note = "The type of the file that makes a folder a gocryptfs vault (a folder of encrypted files gocryptfs opens): in the Type column."
            )
            .say_plain(),
        ),
        CRYPTOMATOR => Some(
            words!(
                mime_own_cryptomator = "Cryptomator vault",
                note = "The type of the file that makes a folder a Cryptomator vault (a folder of encrypted files Cryptomator opens): in the Type column."
            )
            .say_plain(),
        ),
        VERACRYPT => Some(
            words!(
                mime_own_veracrypt = "VeraCrypt volume",
                note = "The type of a file VeraCrypt opens as an encrypted drive: in the Type column."
            )
            .say_plain(),
        ),
        _ => None,
    }
}
