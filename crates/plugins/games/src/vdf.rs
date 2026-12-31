//! Valve's `KeyValues`, the text and the binary one, as Steam writes its
//! libraries in them. Another program's files: bounded in size by whoever
//! reads them, in depth and in keys here, and a file cut short (Steam
//! writing it, a full disk) is an error, never half an answer.

use anyhow::ensure;

/// How deep keys go in keys: Steam's own files go ten deep at most.
const DEPTH: usize = 64;

/// How many keys a file may hold.
const KEYS: usize = 1_000_000;

/// A key's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Number(u64),
    Keys(Vec<(String, Value)>),
}

impl Value {
    /// The value of `key` in it, its case ignored as Steam ignores it.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Keys(keys) => keys
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(key))
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<u64> {
        match self {
            Value::Number(number) => Some(*number),
            Value::Text(text) => text.trim().parse().ok(),
            Value::Keys(_) => None,
        }
    }

    pub fn keys(&self) -> &[(String, Value)] {
        match self {
            Value::Keys(keys) => keys,
            _ => &[],
        }
    }
}

/// What a text file is made of.
#[derive(Debug, PartialEq, Eq)]
enum Token {
    Text(String),
    Open,
    Close,
}

struct Tokens<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Tokens<'a> {
    fn of(bytes: &'a [u8]) -> Tokens<'a> {
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        Tokens { bytes, at: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    /// Past spaces, comments to the end of their line, and conditions
    /// (`[$WIN32]`), which none of the files read here need.
    fn skip(&mut self) {
        while let Some(byte) = self.peek() {
            match byte {
                b'/' if self.bytes.get(self.at + 1) == Some(&b'/') => {
                    self.past(|byte| byte != b'\n');
                }
                b'[' => {
                    self.past(|byte| byte != b']' && byte != b'\n');
                    self.at += 1;
                }
                byte if byte.is_ascii_whitespace() || byte == 0 => self.at += 1,
                _ => return,
            }
        }
    }

    fn past(&mut self, goes_on: impl Fn(u8) -> bool) {
        while self.peek().is_some_and(&goes_on) {
            self.at += 1;
        }
    }

    /// The next token, a text's words not kept.
    fn pass(&mut self) -> anyhow::Result<Option<Token>> {
        self.skip();
        if self.peek() != Some(b'"') {
            return self.next();
        }
        self.at += 1;
        loop {
            let byte = self.peek();
            self.at += 1;
            match byte {
                None => anyhow::bail!("a text is cut short"),
                Some(b'"') => return Ok(Some(Token::Text(String::new()))),
                Some(b'\\') => {
                    ensure!(self.peek().is_some(), "a text is cut short");
                    self.at += 1;
                }
                Some(_) => {}
            }
        }
    }

    fn next(&mut self) -> anyhow::Result<Option<Token>> {
        self.skip();
        let Some(byte) = self.peek() else {
            return Ok(None);
        };
        self.at += 1;
        Ok(Some(match byte {
            b'{' => Token::Open,
            b'}' => Token::Close,
            b'"' => Token::Text(self.quoted()?),
            _ => {
                let start = self.at - 1;
                self.past(|byte| {
                    !byte.is_ascii_whitespace() && !matches!(byte, b'{' | b'}' | b'"' | 0)
                });
                Token::Text(lossy(self.bytes[start..self.at].to_vec()))
            }
        }))
    }

    /// The rest of a text begun by a quote, its escapes undone.
    fn quoted(&mut self) -> anyhow::Result<String> {
        let mut out = Vec::new();
        loop {
            let byte = self.peek();
            self.at += 1;
            match byte {
                None => anyhow::bail!("a text is cut short"),
                Some(b'"') => return Ok(lossy(out)),
                Some(b'\\') => {
                    let escaped = self.peek();
                    self.at += 1;
                    match escaped {
                        None => anyhow::bail!("a text is cut short"),
                        Some(b'n') => out.push(b'\n'),
                        Some(b't') => out.push(b'\t'),
                        Some(byte @ (b'\\' | b'"')) => out.push(byte),
                        // Written as it is by an older Steam: a path's.
                        Some(byte) => out.extend([b'\\', byte]),
                    }
                }
                Some(byte) => out.push(byte),
            }
        }
    }
}

fn lossy(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

/// The keys of a text file.
///
/// # Errors
/// When it is cut short, too deep, holds too many keys or is no `KeyValues`.
pub fn text(bytes: &[u8]) -> anyhow::Result<Value> {
    let mut tokens = Tokens::of(bytes);
    let read = keys(&mut tokens)?;
    ensure!(tokens.next()?.is_none(), "a brace closes nothing");
    Ok(read)
}

/// The value `path` leads to in a text file (keys, or a text), a key after
/// the other, and nothing else of it: every other value is passed over,
/// never copied, so that a file which holds more than is wanted (an
/// account's settings) says what is asked of it alone. None where the path
/// leads nowhere.
///
/// # Errors
/// As [`text`].
pub fn text_at(bytes: &[u8], path: &[&str]) -> anyhow::Result<Option<Value>> {
    let mut tokens = Tokens::of(bytes);
    let mut found = None;
    // How many braces are open, and how many of those are the path's.
    let (mut open, mut along) = (0, 0);
    let mut count = 0;
    loop {
        // On the path a key's name is looked at; beside it, passed over.
        let on_path = open == along && found.is_none();
        let key = if on_path {
            tokens.next()?
        } else {
            tokens.pass()?
        };
        match key {
            None => break,
            Some(Token::Open) => anyhow::bail!("a brace after no key"),
            Some(Token::Close) => {
                ensure!(open > 0, "a brace closes nothing");
                along -= usize::from(open == along);
                open -= 1;
            }
            Some(Token::Text(key)) => {
                count += 1;
                ensure!(count <= KEYS, "too many keys");
                let leads = on_path && key.eq_ignore_ascii_case(path[along]);
                let last = leads && along + 1 == path.len();
                let value = if last { tokens.next()? } else { tokens.pass()? };
                match value {
                    Some(Token::Text(text)) => {
                        if last {
                            found = Some(Value::Text(text));
                        }
                    }
                    Some(Token::Open) => {
                        ensure!(open < DEPTH, "keys too deep");
                        if leads {
                            if last {
                                found = Some(keys(&mut tokens)?);
                                let end = tokens.next()?;
                                ensure!(end == Some(Token::Close), "the file is cut short");
                                continue;
                            }
                            along += 1;
                        }
                        open += 1;
                    }
                    Some(Token::Close) | None => anyhow::bail!("a key has no value"),
                }
            }
        }
    }
    ensure!(open == 0, "the file is cut short");
    Ok(found)
}

/// Keys up to the end of the file, or to the brace that closes them, which
/// is left to be read.
fn keys(tokens: &mut Tokens<'_>) -> anyhow::Result<Value> {
    let mut open: Vec<(String, Vec<(String, Value)>)> = Vec::new();
    let mut top: Vec<(String, Value)> = Vec::new();
    let mut count = 0;
    loop {
        let before = tokens.at;
        let Some(token) = tokens.next()? else {
            break;
        };
        match token {
            Token::Open => anyhow::bail!("a brace after no key"),
            Token::Close => {
                let Some((key, keys)) = open.pop() else {
                    tokens.at = before;
                    break;
                };
                let holds = open.last_mut().map_or(&mut top, |(_, keys)| keys);
                holds.push((key, Value::Keys(keys)));
            }
            Token::Text(key) => {
                count += 1;
                ensure!(count <= KEYS, "too many keys");
                match tokens.next()? {
                    Some(Token::Open) => {
                        ensure!(open.len() < DEPTH, "keys too deep");
                        open.push((key, Vec::new()));
                    }
                    Some(Token::Text(value)) => {
                        let holds = open.last_mut().map_or(&mut top, |(_, keys)| keys);
                        holds.push((key, Value::Text(value)));
                    }
                    Some(Token::Close) | None => anyhow::bail!("a key has no value"),
                }
            }
        }
    }
    ensure!(open.is_empty(), "the file is cut short");
    Ok(Value::Keys(top))
}

/// The keys of a binary file (`shortcuts.vdf`).
///
/// # Errors
/// As [`text`].
pub fn binary(bytes: &[u8]) -> anyhow::Result<Value> {
    let mut at = 0;
    let mut open: Vec<(String, Vec<(String, Value)>)> = Vec::new();
    let mut top: Vec<(String, Value)> = Vec::new();
    let mut count = 0;
    while let Some(&kind) = bytes.get(at) {
        at += 1;
        if kind == 8 || kind == 11 {
            let Some((key, keys)) = open.pop() else {
                // The end of the file's own keys.
                break;
            };
            let holds = open.last_mut().map_or(&mut top, |(_, keys)| keys);
            holds.push((key, Value::Keys(keys)));
            continue;
        }
        count += 1;
        ensure!(count <= KEYS, "too many keys");
        let key = zero_ended(bytes, &mut at)?;
        let value = match kind {
            0 => {
                ensure!(open.len() < DEPTH, "keys too deep");
                open.push((key, Vec::new()));
                continue;
            }
            1 => Value::Text(zero_ended(bytes, &mut at)?),
            // A number, a pointer, a color, all of four bytes; a float too,
            // which nothing here reads.
            2 | 3 | 4 | 6 => {
                let four = taken::<4>(bytes, &mut at)?;
                Value::Number(u64::from(u32::from_le_bytes(four)))
            }
            7 | 10 => Value::Number(u64::from_le_bytes(taken::<8>(bytes, &mut at)?)),
            _ => anyhow::bail!("a value of no known kind"),
        };
        let holds = open.last_mut().map_or(&mut top, |(_, keys)| keys);
        holds.push((key, value));
    }
    ensure!(open.is_empty(), "the file is cut short");
    Ok(Value::Keys(top))
}

fn zero_ended(bytes: &[u8], at: &mut usize) -> anyhow::Result<String> {
    let rest = bytes.get(*at..).unwrap_or_default();
    let end = rest.iter().position(|byte| *byte == 0);
    let Some(end) = end else {
        anyhow::bail!("a text is cut short");
    };
    *at += end + 1;
    Ok(lossy(rest[..end].to_vec()))
}

fn taken<const N: usize>(bytes: &[u8], at: &mut usize) -> anyhow::Result<[u8; N]> {
    let taken = bytes
        .get(*at..*at + N)
        .and_then(|taken| taken.try_into().ok());
    let Some(taken) = taken else {
        anyhow::bail!("a number is cut short");
    };
    *at += N;
    Ok(taken)
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Value {
        /// The value `path` leads to, a key after the other.
        fn at(&self, path: &[&str]) -> Option<&Value> {
            path.iter().try_fold(self, |value, key| value.get(key))
        }
    }

    #[test]
    fn text_is_read_with_its_escapes_and_whatever_its_case() {
        let read = text(
            b"\xef\xbb\xbf// a note\n\"LibraryFolders\"\n{\n\t\"0\" { \"Path\" \"D:\\\\Games \\\"x\\\"\" }\n\tplain 12 [$WIN32]\n}\n",
        )
        .unwrap();
        let folders = read.get("libraryfolders").unwrap();
        assert_eq!(
            folders.at(&["0", "path"]).and_then(Value::text),
            Some("D:\\Games \"x\"")
        );
        assert_eq!(folders.get("PLAIN").and_then(Value::number), Some(12));
        assert_eq!(folders.at(&["1", "path"]), None);
    }

    /// Whatever is cut off a file, or put in it, is an error or a smaller
    /// answer: never a panic, never without end.
    #[test]
    fn a_file_cut_short_is_refused_wherever_it_is_cut() {
        let whole = "\"A\" { \"b\" \"c\" \"d\" { \"e\" \"ف\" } }".as_bytes();
        assert!(text(whole).is_ok());
        for end in 1..whole.len() {
            assert!(text(&whole[..end]).is_err(), "cut at {end}");
        }
        assert!(text(b"}").is_err());
        assert!(text(b"\"a\" { { } }").is_err());
        let deep = "\"a\" {".repeat(100_000);
        assert!(text(deep.as_bytes()).is_err());
        assert_eq!(text(b"").unwrap(), Value::Keys(Vec::new()));
    }

    /// Of a file that holds more, the keys a path leads to alone; its
    /// other half still says whether it is whole.
    #[test]
    fn one_section_is_read_and_the_others_passed_over() {
        let whole = "\"Store\" { \"key\" \"a \\\" {\" \"Other\" { \"apps\" { \"1\" \"no\" } } \
                     \"Steam\" { \"x\" { } \"Apps\" { \"7\" { \"Playtime\" \"5\" } } } \"last\" \"z\" }";
        let path = ["store", "steam", "apps"];
        let apps = text_at(whole.as_bytes(), &path).unwrap().unwrap();
        assert_eq!(
            apps,
            text(b"\"7\" { \"Playtime\" \"5\" }").unwrap(),
            "and nothing else"
        );
        for end in 1..whole.len() {
            assert!(text_at(&whole.as_bytes()[..end], &path).is_err(), "{end}");
        }
        // A text at its end, and that alone.
        let key = |path: &[&str]| text_at(whole.as_bytes(), path).unwrap();
        assert_eq!(key(&["store", "KEY"]), Some(Value::Text("a \" {".into())));
        assert_eq!(key(&["store", "last"]), Some(Value::Text("z".into())));
        assert_eq!(key(&["store", "key", "more"]), None);
        assert_eq!(text_at(b"\"Store\" { }", &path).unwrap(), None);
        assert_eq!(text_at(b"\"Store\" \"x\"", &path).unwrap(), None);
        assert!(text_at(b"\"Store\" { } }", &path).is_err());
        let deep = "\"a\" {".repeat(100_000);
        assert!(text_at(deep.as_bytes(), &path).is_err());
    }

    #[test]
    fn binary_keys_are_read_and_a_cut_is_refused() {
        let mut bytes = Vec::new();
        bytes.extend(b"\x00shortcuts\x00\x000\x00");
        bytes.extend(b"\x02appid\x00\x01\x00\x00\x80");
        bytes.extend("\x01AppName\0港の灯\0".as_bytes());
        bytes.extend(b"\x00tags\x00\x08\x08\x08\x08");
        let read = binary(&bytes).unwrap();
        let game = read.at(&["shortcuts", "0"]).unwrap();
        assert_eq!(game.get("appid").and_then(Value::number), Some(0x8000_0001));
        assert_eq!(game.get("appname").and_then(Value::text), Some("港の灯"));
        for end in 1..bytes.len() - 1 {
            assert!(binary(&bytes[..end]).is_err(), "cut at {end}");
        }
        assert!(binary(b"\x05x\x00").is_err());
        let deep = b"\x00a\x00".repeat(100_000);
        assert!(binary(&deep).is_err());
    }
}
