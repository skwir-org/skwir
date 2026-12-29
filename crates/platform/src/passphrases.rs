//! A passphrase kept in the desktop's keyring when the user asked
//! (ADR-088), for whatever opens by one: an encrypted volume or image (the
//! places plugin), a vault (the encryption plugin). Opening tries the one
//! kept first, once, then the one the desktop keeps, then asks the window,
//! again while what is typed is refused. What the user asked to be
//! remembered is kept once it opened, never before, and one kept that is
//! refused goes once another served.
//!
//! Each owner says its own words, and names what it opens by an id that
//! tells nothing by itself (a container's UUID, a hash). Which ids have a
//! passphrase kept is noted in the owner's data, the ids alone, so that a
//! keyring that is locked is not woken for what was never remembered.

use std::sync::Arc;

use skwir_core::app::{App, NotifyLevel, SecretAnswer};
use skwir_core::cancel::CancelToken;
use skwir_core::words::Words;

/// The keyring as opening reads and writes it; a test's stands in.
pub trait Keyring: Send + Sync {
    /// Skwir's own passphrase for `id`.
    fn own(&self, id: &str) -> Option<String>;
    /// One the desktop keeps for it: GVfs's, Nautilus's. Read only.
    fn desktop(&self, _id: &str) -> Option<String> {
        None
    }
    /// Keep `passphrase` as Skwir's own for `id`, `label` what the
    /// keyring's own window shows.
    ///
    /// # Errors
    /// When no keyring answered, or it refused.
    fn keep(&self, id: &str, label: &str, passphrase: &str) -> anyhow::Result<()>;
    /// Forget Skwir's own passphrase for `id`.
    ///
    /// # Errors
    /// When no keyring answered, or it refused.
    fn forget(&self, id: &str) -> anyhow::Result<()>;
}

/// Skwir's own passphrases in the desktop's keyring ([`crate::secrets`]:
/// the Secret Service, the Keychain, Windows' credentials), those of one
/// owner under `setting`. Each call blocks until it answers (an unlock it
/// asks for included): on a worker, through [`crate::secrets::heard`].
pub struct Own {
    pub setting: &'static str,
}

/// The field a passphrase is kept in, of its owner's record.
pub const FIELD: &str = "passphrase";

impl Own {
    fn at<'a>(&'a self, id: &'a str) -> crate::secrets::SecretRef<'a> {
        crate::secrets::SecretRef {
            setting: self.setting,
            record: id,
            field: FIELD,
        }
    }
}

impl Keyring for Own {
    fn own(&self, id: &str) -> Option<String> {
        match crate::secrets::lookup(self.at(id)) {
            Ok(found) => found.map(|secret| secret.expose().to_owned()),
            Err(error) => {
                tracing::debug!("the keyring was not read: {error:#}");
                None
            }
        }
    }

    fn keep(&self, id: &str, label: &str, passphrase: &str) -> anyhow::Result<()> {
        crate::secrets::store(self.at(id), label, passphrase)
    }

    fn forget(&self, id: &str) -> anyhow::Result<()> {
        crate::secrets::delete(self.at(id))
    }
}

/// The ids whose passphrase Skwir keeps, as `noted` (a key of the owner's
/// data) says.
pub fn remembered(app: &App, noted: &str) -> Vec<String> {
    app.settings.get(noted).unwrap_or_default()
}

/// Note in the owner's data that Skwir keeps a passphrase for `id`
/// (`kept`), or no longer: the id alone.
pub fn note(app: &App, noted: &str, id: &str, kept: bool) {
    let mut remembered = remembered(app, noted);
    if kept == remembered.iter().any(|r| r == id) {
        return;
    }
    if kept {
        remembered.push(id.to_owned());
    } else {
        remembered.retain(|r| r != id);
    }
    app.settings.set(
        noted,
        toml::Value::Array(remembered.into_iter().map(toml::Value::String).collect()),
    );
    if let Err(error) = app.settings.save() {
        tracing::warn!("which passphrases are kept was not saved: {error:#}");
    }
}

/// What is to be opened, and how it is asked for.
pub struct Opening<'a> {
    pub keyring: &'a Arc<dyn Keyring>,
    /// The key of the owner's data that notes the ids kept.
    pub noted: &'static str,
    /// What its passphrase is kept by; `None` where nothing is.
    pub id: Option<&'a str>,
    /// What the keyring's own window shows for it.
    pub label: Words,
    /// How many passphrases typed may be refused before it is left closed.
    pub tries: usize,
    /// The window's question, saying whether the last one was refused:
    /// `None` where the user cancelled ([`asked`]).
    pub ask: &'a dyn Fn(bool) -> Option<SecretAnswer>,
    /// Whether an error of opening is the passphrase refused, which another
    /// may answer.
    pub refused: fn(&anyhow::Error) -> bool,
    /// What is said where the keyring did not keep one, and why.
    pub not_kept: fn(anyhow::Error) -> Words,
}

/// What gave the passphrase that opened, past Skwir's own.
enum Given {
    Desktop,
    Typed(SecretAnswer),
}

/// Open with the passphrase the keyring keeps, else one the user types, and
/// keep or forget Skwir's own as the module says. `open` opens with one.
/// `None` when the user cancelled or `cancel` came. On a worker.
///
/// # Errors
/// What `open` answered other than a refusal, or the last refusal.
pub fn open_kept_or_asked<T>(
    app: &App,
    opening: &Opening<'_>,
    cancel: &CancelToken,
    open: impl Fn(&str) -> anyhow::Result<T>,
) -> anyhow::Result<Option<T>> {
    let ask_keyring = |ask: fn(&dyn Keyring, &str) -> Option<String>| {
        let (keyring, id) = (Arc::clone(opening.keyring), opening.id?.to_owned());
        // Wiped once tried, as a passphrase typed is (ADR-176).
        crate::secrets::heard(cancel, move || ask(&*keyring, &id))
            .flatten()
            .map(skwir_core::secrets::Zeroizing::new)
    };
    // Skwir's own only where it noted one: what was never remembered does
    // not wake a locked keyring.
    let noted = opening
        .id
        .is_some_and(|id| remembered(app, opening.noted).iter().any(|r| r == id));
    let mut own_refused = false;
    if let Some(own) = noted.then(|| ask_keyring(|k, id| k.own(id))).flatten() {
        match open(&own) {
            Ok(opened) => return Ok(Some(opened)),
            Err(error) if (opening.refused)(&error) => own_refused = true,
            Err(error) => return Err(error),
        }
    }
    let from_desktop = match ask_keyring(|k, id| k.desktop(id)) {
        Some(desktop) => match open(&desktop) {
            Ok(opened) => Some(opened),
            Err(error) if (opening.refused)(&error) => None,
            Err(error) => return Err(error),
        },
        None => None,
    };
    let (opened, given) = if let Some(opened) = from_desktop {
        (opened, Given::Desktop)
    } else {
        let (mut refused, mut typed) = (own_refused, 0);
        loop {
            let Some(answer) = (opening.ask)(refused) else {
                return Ok(None);
            };
            match open(&answer.text.reveal()?) {
                Ok(opened) => break (opened, Given::Typed(answer)),
                Err(error) if (opening.refused)(&error) => {
                    typed += 1;
                    if typed >= opening.tries {
                        return Err(error);
                    }
                    refused = true;
                }
                Err(error) => return Err(error),
            }
        }
    };
    settle(app, opening, given, own_refused, cancel);
    Ok(Some(opened))
}

/// Keep what the user asked to be remembered, which replaces Skwir's own;
/// forget Skwir's own where it was refused and another served.
fn settle(app: &App, opening: &Opening<'_>, given: Given, own_refused: bool, cancel: &CancelToken) {
    let Some(id) = opening.id else { return };
    let (keyring, owned) = (Arc::clone(opening.keyring), id.to_owned());
    match given {
        Given::Typed(answer) if answer.remember => {
            // What the keyring's own window shows: kept there, in the
            // language it was said in, plainly (a text kept, no mark).
            let label = opening.label.say_plain();
            let kept = crate::secrets::heard(cancel, move || {
                keyring.keep(&owned, &label, &answer.text.reveal()?)
            });
            match kept {
                Some(Ok(())) => note(app, opening.noted, id, true),
                Some(Err(error)) => {
                    app.notify(NotifyLevel::Warning, (opening.not_kept)(error));
                }
                None => {}
            }
        }
        Given::Typed(_) | Given::Desktop if own_refused => {
            match crate::secrets::heard(cancel, move || keyring.forget(&owned)) {
                Some(Ok(())) => note(app, opening.noted, id, false),
                Some(Err(error)) => {
                    tracing::warn!("a refused passphrase was not forgotten: {error:#}");
                }
                None => {}
            }
        }
        Given::Typed(_) | Given::Desktop => {}
    }
}

/// Ask the window for a passphrase, offering Remember where `keeping` says
/// what it means. `None` for Cancel, no window, or `cancel`.
pub fn asked(
    app: &App,
    title: Words,
    accept: Words,
    keeping: Option<Words>,
    cancel: &CancelToken,
) -> Option<SecretAnswer> {
    if !app.can_ask() {
        return None;
    }
    let (id, answer) = app.ask_passphrase(title, accept, keeping);
    let cancelled = cancel.subscribe();
    crossbeam_channel::select! {
        recv(answer) -> answer => answer.ok().flatten(),
        recv(cancelled.receiver()) -> _ => {
            app.withdraw_secret(id);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use parking_lot::Mutex;
    use skwir_core::app::AppConfig;

    use super::*;

    const NOTED: &str = "probe.remembered";

    /// A keyring in memory: what it keeps, and how often it was read.
    #[derive(Default)]
    struct Stand {
        kept: Mutex<HashMap<String, String>>,
        read: AtomicUsize,
        closed: bool,
    }

    impl Keyring for Stand {
        fn own(&self, id: &str) -> Option<String> {
            self.read.fetch_add(1, Ordering::Relaxed);
            self.kept.lock().get(id).cloned()
        }
        fn keep(&self, id: &str, _: &str, passphrase: &str) -> anyhow::Result<()> {
            anyhow::ensure!(!self.closed, "no keyring answered");
            self.kept.lock().insert(id.into(), passphrase.into());
            Ok(())
        }
        fn forget(&self, id: &str) -> anyhow::Result<()> {
            self.kept.lock().remove(id);
            Ok(())
        }
    }

    /// Open what `right` opens, the user typing `typed` in order, each
    /// with whether it is to be remembered: whether it opened, and what
    /// each question said of the one before.
    fn open(
        app: &App,
        keyring: &Arc<Stand>,
        right: &str,
        typed: &[(&str, bool)],
    ) -> (anyhow::Result<Option<()>>, Vec<bool>) {
        let asked = Mutex::new(Vec::new());
        let ask = |refused| {
            let mut asked = asked.lock();
            asked.push(refused);
            let (text, remember) = typed.get(asked.len() - 1)?;
            Some(SecretAnswer {
                text: skwir_core::secrets::Phrase::copy_of(text),
                remember: *remember,
            })
        };
        let keyring: Arc<dyn Keyring> = Arc::clone(keyring) as _;
        let opening = Opening {
            keyring: &keyring,
            noted: NOTED,
            id: Some("a hash"),
            label: Words::as_written("Skwir"),
            tries: 3,
            ask: &ask,
            refused: |error| error.to_string() == "wrong",
            not_kept: |error| Words::as_written(format!("not kept: {error}")),
        };
        let opened = open_kept_or_asked(app, &opening, &CancelToken::new(), |given| {
            anyhow::ensure!(given == right, "wrong");
            Ok(())
        });
        (opened, asked.into_inner())
    }

    fn app() -> (tempfile::TempDir, Arc<App>) {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(dir.path())).unwrap();
        (dir, app)
    }

    /// Kept only where asked, and only the one that opened; then it opens
    /// unasked. Never remembered, the keyring is not read.
    #[test]
    fn what_opened_is_kept_where_asked() {
        let (_dir, app) = app();
        let keyring = Arc::new(Stand::default());
        let (opened, asked) = open(&app, &keyring, "right", &[("right", false)]);
        assert_eq!((opened.unwrap(), asked), (Some(()), vec![false]));
        assert!(keyring.kept.lock().is_empty() && remembered(&app, NOTED).is_empty());

        let (opened, asked) = open(&app, &keyring, "right", &[("slip", true), ("right", true)]);
        assert_eq!((opened.unwrap(), asked), (Some(()), vec![false, true]));
        assert_eq!(keyring.kept.lock()["a hash"], "right");
        assert_eq!(remembered(&app, NOTED), ["a hash"]);
        assert_eq!(keyring.read.load(Ordering::Relaxed), 0);

        let (opened, asked) = open(&app, &keyring, "right", &[]);
        assert_eq!((opened.unwrap(), asked), (Some(()), vec![]), "unasked");
    }

    /// Nothing is kept of what never opened, or was given up on.
    #[test]
    fn what_never_opened_is_not_kept() {
        let (_dir, app) = app();
        let keyring = Arc::new(Stand::default());
        let wrong = [("a", true), ("b", true), ("c", true), ("right", true)];
        let (opened, asked) = open(&app, &keyring, "right", &wrong);
        assert_eq!(opened.unwrap_err().to_string(), "wrong");
        assert_eq!(asked, [false, true, true], "three, then it stays closed");
        let (opened, _) = open(&app, &keyring, "right", &wrong[..1]);
        assert_eq!(opened.unwrap(), None, "given up on");
        assert!(keyring.kept.lock().is_empty() && remembered(&app, NOTED).is_empty());
    }

    /// One kept that is refused is tried once, then asked for: it goes
    /// once another opened, and stays where the user gave up.
    #[test]
    fn one_kept_and_refused_is_tried_once_then_asked() {
        let (_dir, app) = app();
        let keyring = Arc::new(Stand::default());
        open(&app, &keyring, "old", &[("old", true)]).0.unwrap();

        let (opened, asked) = open(&app, &keyring, "new", &[]);
        assert_eq!((opened.unwrap(), asked), (None, vec![true]));
        assert_eq!(keyring.read.load(Ordering::Relaxed), 1, "once");
        assert_eq!(
            keyring.kept.lock()["a hash"],
            "old",
            "given up on: it stays"
        );

        let (opened, _) = open(&app, &keyring, "new", &[("new", true)]);
        assert_eq!(opened.unwrap(), Some(()));
        assert_eq!(keyring.kept.lock()["a hash"], "new");

        let (opened, _) = open(&app, &keyring, "third", &[("third", false)]);
        assert_eq!(opened.unwrap(), Some(()));
        assert!(keyring.kept.lock().is_empty() && remembered(&app, NOTED).is_empty());
    }

    /// No keyring: it opens all the same, and says why it is not kept.
    #[test]
    fn without_a_keyring_it_opens_and_says_so() {
        let (_dir, app) = app();
        let keyring = Arc::new(Stand {
            closed: true,
            ..Stand::default()
        });
        let (opened, _) = open(&app, &keyring, "right", &[("right", true)]);
        assert_eq!(opened.unwrap(), Some(()));
        assert!(remembered(&app, NOTED).is_empty());
        let said = app.take_notifications();
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].text.english(), "not kept: no keyring answered");
    }
}
