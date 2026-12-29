//! Secrets in memory (ADR-176): a drive's key, and a passphrase or a
//! password once it has left the field it was typed in.
//!
//! Each is kept on a page of its own that the system locks out of swap,
//! leaves out of a core dump and wipes in a child forked (Linux), and that
//! is wiped as it is let go of (memsafe). A key is read by every thread
//! that seals or opens what a drive keeps, so its page stays readable
//! ([`Locked`]); a passphrase is read once in a while, so its page is
//! sealed between reads ([`Phrase`]). Where the system refuses to lock a
//! page (its limit of locked memory reached), or a passphrase is longer
//! than a page holds, it is kept on the heap and wiped all the same: what
//! asks for it still gets it, and the log says so once.
//!
//! Neither tells what it holds: no `Debug`, no `Display`, and the copies
//! handed out are wiped as they go ([`Zeroizing`]).

use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use zeroize::Zeroize;
/// A copy of a secret, wiped when dropped: what [`Phrase::reveal`] gives,
/// and what holds a secret another library hands over as a `String`.
pub use zeroize::Zeroizing;

/// The most a passphrase kept on its sealed page holds, in bytes: one
/// longer is kept on the heap.
const PAGE: usize = 1024;

/// Says once in the log that a secret was kept on the heap.
fn refused(what: &str, why: &memsafe::MemoryError) {
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Ordering::Relaxed) {
        tracing::warn!("{what} kept in memory the system may swap: {why}");
    }
}

/// `N` bytes no other program should read (a drive's key), readable by
/// this one while held, wiped when dropped.
pub struct Locked<const N: usize>(Held<N>);

enum Held<const N: usize> {
    Page(memsafe::type_state::MemSafe<[u8; N], memsafe::type_state::ReadOnly>),
    Heap(Box<Zeroizing<[u8; N]>>),
}

impl<const N: usize> Locked<N> {
    /// The bytes `fill` writes, written where they are kept: no copy of
    /// them is left elsewhere. Called again where the page is refused, to
    /// write them on the heap.
    pub fn with(mut fill: impl FnMut(&mut [u8; N])) -> Self {
        match Self::page() {
            Ok(mut page) => {
                fill(&mut page);
                match page.read_only() {
                    Ok(page) => return Self(Held::Page(page)),
                    Err(why) => refused("a key", &why),
                }
            }
            Err(why) => refused("a key", &why),
        }
        let mut heap = Box::new(Zeroizing::new([0; N]));
        fill(&mut heap);
        Self(Held::Heap(heap))
    }

    /// A locked page, writable.
    fn page() -> Result<
        memsafe::type_state::MemSafe<[u8; N], memsafe::type_state::ReadWrite>,
        memsafe::MemoryError,
    > {
        memsafe::type_state::MemSafe::new([0; N])?.read_write()
    }

    /// What it holds.
    pub fn bytes(&self) -> &[u8; N] {
        match &self.0 {
            Held::Page(page) => page,
            Held::Heap(heap) => heap,
        }
    }

    /// Whether it is on a locked page (a test's question).
    pub fn is_locked(&self) -> bool {
        matches!(self.0, Held::Page(_))
    }
}

/// A passphrase or a password, once it has left the field it was typed
/// in: sealed between reads, wiped when dropped. Read it with
/// [`Phrase::reveal`], for as long as it is handed on.
pub struct Phrase {
    held: Mutex<Kept>,
    len: usize,
}

enum Kept {
    Sealed(memsafe::Secret<PAGE>),
    Heap(Zeroizing<Vec<u8>>),
    /// A copy of one whose page could not be read: it cannot be read
    /// either.
    Lost,
}

impl Phrase {
    /// `text`, kept; the string it was is wiped, all it held.
    pub fn new(mut text: String) -> Self {
        let phrase = Self::copy_of(&text);
        text.zeroize();
        phrase
    }

    /// A copy of `text`, which its owner wipes.
    pub fn copy_of(text: &str) -> Self {
        let bytes = text.as_bytes();
        let len = bytes.len();
        let kept = if len <= PAGE {
            match memsafe::Secret::<PAGE>::new_with(|page| page[..len].copy_from_slice(bytes)) {
                Ok(secret) => Kept::Sealed(secret),
                Err(why) => {
                    refused("a passphrase", &why);
                    Kept::Heap(Zeroizing::new(bytes.to_vec()))
                }
            }
        } else {
            Kept::Heap(Zeroizing::new(bytes.to_vec()))
        };
        Self {
            held: Mutex::new(kept),
            len,
        }
    }

    /// A copy of it, wiped when dropped: hand it on and let it go.
    ///
    /// # Errors
    /// Where its sealed page cannot be opened to be read (the system
    /// refuses to change what the page allows): never an empty passphrase
    /// in its place, which a file encrypted or a keyring would take.
    pub fn reveal(&self) -> anyhow::Result<Zeroizing<String>> {
        let mut held = self.held.lock();
        let mut text = Zeroizing::new(String::with_capacity(self.len));
        let bytes: &[u8] = match &mut *held {
            Kept::Sealed(secret) => match secret.read() {
                Ok(page) => {
                    // Kept from a `&str`: whole characters.
                    text.push_str(std::str::from_utf8(&page[..self.len]).unwrap_or_default());
                    return Ok(text);
                }
                Err(why) => {
                    tracing::warn!("a passphrase's page could not be read: {why}");
                    return Err(unread().into());
                }
            },
            Kept::Heap(bytes) => bytes,
            Kept::Lost => return Err(unread().into()),
        };
        text.push_str(std::str::from_utf8(bytes).unwrap_or_default());
        Ok(text)
    }

    /// How many bytes it holds.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether it holds nothing (the field left empty).
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Whether it is on a sealed, locked page (a test's question).
    pub fn is_locked(&self) -> bool {
        matches!(*self.held.lock(), Kept::Sealed(_))
    }
}

impl Clone for Phrase {
    fn clone(&self) -> Self {
        match self.reveal() {
            Ok(text) => Self::copy_of(&text),
            Err(_) => Self {
                held: Mutex::new(Kept::Lost),
                len: self.len,
            },
        }
    }
}

/// Why a passphrase kept in memory cannot be given.
fn unread() -> crate::words::Words {
    crate::words!(
        secrets_unread =
            "The passphrase could not be read back from the memory that keeps it: type it again",
        note = "An error, rare: the system refused to let Skwir read the locked memory where it kept a passphrase typed."
    )
}

impl From<&str> for Phrase {
    fn from(text: &str) -> Self {
        Self::copy_of(text)
    }
}

impl From<String> for Phrase {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

#[cfg(test)]
mod tests {
    use super::{Kept, Locked, Mutex, PAGE, Phrase};

    /// A key is written where it is kept and read back whole, locked
    /// where the system lets a page be locked.
    #[test]
    fn a_key_is_kept_whole() {
        let key = Locked::<32>::with(|bytes| bytes.copy_from_slice(&[7; 32]));
        assert_eq!(key.bytes(), &[7; 32]);
        assert!(key.is_locked(), "a page of 4 KiB is within any lock limit");
        // Read from several threads at once, as sealing is.
        let key = std::sync::Arc::new(key);
        let readers: Vec<_> = (0..4)
            .map(|_| {
                let key = std::sync::Arc::clone(&key);
                std::thread::spawn(move || key.bytes()[31])
            })
            .collect();
        for reader in readers {
            assert_eq!(reader.join().unwrap(), 7);
        }
    }

    /// A passphrase gives back what was typed, every time, whatever its
    /// characters; one longer than a page is kept too.
    #[test]
    fn a_passphrase_is_given_back_as_typed() {
        let typed = "corr€ct hörse 'battery' staple\u{1F511}".to_owned();
        let phrase = Phrase::new(typed.clone());
        assert!(phrase.is_locked());
        assert_eq!(phrase.reveal().unwrap().as_str(), typed);
        assert_eq!(
            phrase.reveal().unwrap().as_str(),
            typed,
            "sealed again, read again"
        );
        assert_eq!(phrase.clone().reveal().unwrap().as_str(), typed);
        assert_eq!(phrase.len(), typed.len());
        let long = "x".repeat(PAGE + 1);
        let phrase = Phrase::copy_of(&long);
        assert!(!phrase.is_locked());
        assert_eq!(phrase.reveal().unwrap().as_str(), long);
        let empty = Phrase::copy_of("");
        assert!(empty.is_empty());
        assert_eq!(empty.reveal().unwrap().as_str(), "");
        // One that cannot be read says so, never an empty passphrase, and
        // so does a copy of it.
        let lost = Phrase {
            held: Mutex::new(Kept::Lost),
            len: 4,
        };
        assert!(lost.reveal().is_err());
        assert!(lost.clone().reveal().is_err());
    }

    /// Where the system lets no page be locked, a key and a passphrase are
    /// kept all the same, on the heap. The limit is the process's: this
    /// test has one of its own.
    #[cfg(unix)]
    #[test]
    fn a_page_refused_keeps_them_on_the_heap() {
        use rustix::process::{Resource, Rlimit, setrlimit};
        crate::locale::alone_in_process("the limit of locked memory");
        let none = Rlimit {
            current: Some(0),
            maximum: Some(0),
        };
        if setrlimit(Resource::Memlock, none).is_err() {
            eprintln!("skipped: the limit of locked memory cannot be lowered here");
            return;
        }
        let key = Locked::<32>::with(|bytes| bytes.copy_from_slice(&[9; 32]));
        // Root locks whatever its limit says.
        if !rustix::process::geteuid().is_root() {
            assert!(!key.is_locked());
        }
        assert_eq!(key.bytes(), &[9; 32]);
        let phrase = Phrase::copy_of("kept all the same");
        assert_eq!(phrase.reveal().unwrap().as_str(), "kept all the same");
    }
}
