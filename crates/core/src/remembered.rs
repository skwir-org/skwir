//! The passwords Skwir keeps in the desktop's keyring because the user
//! asked it to remember them (ADR-088, ADR-172): an encrypted volume's or
//! disk image's passphrase, a vault's password, a server's. Each owner
//! keeps its own (a plugin) and says here which it keeps
//! (`Registry::remembered`), so that Settings › Privacy lists them all and
//! forgets any of them while naming no plugin.
//!
//! Forgetting one cannot be undone in Skwir: wherever the user asks for it
//! by hand, they are asked first ([`ask_to_forget`], the same words
//! everywhere); an agent's call is asked in the question that lets it run
//! ([`agent_question`], `Declared::asks_agents`); the list in Settings has
//! its own click again (ADR-172, 16).

use std::sync::Arc;

use crate::app::{App, Asker};
use crate::cancel::CancelToken;
use crate::words::{Arg, Words};

/// What an owner keeps in the keyring, as the list in Settings shows it.
#[derive(Clone)]
pub struct Remembered {
    /// What its rows are headed by: "Drives and disk images".
    pub group: Words,
    /// Where its group stands among the others: the lower first.
    pub order: u32,
    /// What the owner keeps now, from its own memory (its notes in the
    /// settings), never from the keyring: asked on any thread.
    pub kept: Arc<dyn Fn(&App) -> Vec<Kept> + Send + Sync>,
    /// Forget the one kept as `id`: from the keyring, then from the
    /// owner's notes, and what shows it said again. Asks nothing: the
    /// caller asked. Blocks until the keyring answers: on a worker.
    pub forget: Arc<dyn Fn(&App, &str) -> anyhow::Result<()> + Send + Sync>,
}

/// One password an owner keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// What the owner knows it by (a container's UUID, a hash, a server's
    /// key): what `Remembered::forget` takes. It tells nothing by itself.
    pub id: String,
    /// Where the keyring keeps it (`skwir_platform::secrets::SecretRef`):
    /// what its name there is read by.
    pub setting: String,
    pub record: String,
    pub field: String,
    /// What names it without the keyring, where the owner knows (a
    /// server's address): shown however the keyring answers.
    pub name: Option<Words>,
}

/// What a password forgotten opens, as the question says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opens {
    /// An encrypted drive or disk image: its passphrase.
    Volume,
    /// A vault folder: its password.
    Vault,
    /// A server: its password.
    Server,
}

impl Opens {
    fn key(self) -> &'static str {
        match self {
            Opens::Volume => "volume",
            Opens::Vault => "vault",
            Opens::Server => "server",
        }
    }
}

/// The question before a password is forgotten: its title, naming what
/// it opens (`what`: a name as written, or Skwir's words for one without).
pub fn question(what: impl Into<Arg>, opens: Opens) -> Words {
    crate::words!(
        remembered_forget_question = "Forget the { $opens ->
            [volume] passphrase
           *[other] password
        } Skwir keeps for { $what }?",
        what = what.into(),
        opens = opens.key(),
        note = "A question in the window before Skwir removes a password it remembered from the desktop's keyring. what: the drive's, disk image's, vault's or server's name, or words for one without. opens: volume (a drive or disk image: its passphrase), vault, server."
    )
}

/// What the question says under its title: what forgetting does.
pub fn consequence() -> Words {
    crate::words!(
        remembered_forget_consequence = "It is removed from your keyring, and Skwir cannot bring it back: you are asked for it again the next time it is needed.",
        note = "Under the question before Skwir forgets a password it remembered."
    )
}

/// The title of the question that lets an agent forget one.
pub fn agent_question(what: impl Into<Arg>, opens: Opens) -> Words {
    crate::words!(
        remembered_agent_asks = "An agent asks to forget the { $opens ->
            [volume] passphrase
           *[other] password
        } Skwir keeps for { $what }",
        what = what.into(),
        opens = opens.key(),
        note = "A question in the window: may an AI agent have Skwir remove a password it remembered from the desktop's keyring? what: the drive's, disk image's, vault's or server's name, or words for one without. opens: volume (a drive or disk image: its passphrase), vault, server."
    )
}

/// What is said of a volume whose name is not known where it is forgotten.
pub fn a_volume() -> Words {
    crate::words!(
        remembered_a_volume = "an encrypted drive or disk image",
        note = "Said in a question in place of the name of a drive or disk image Skwir does not know the name of: Forget the passphrase Skwir keeps for an encrypted drive or disk image?"
    )
}

/// Ask the user, in the window, whether to forget the password `question`
/// names; `false` for Cancel, with no window to ask, or once `cancel`
/// fires. Blocks until answered: on a worker.
pub fn ask_to_forget(app: &App, question: Words, cancel: &CancelToken) -> bool {
    if !app.can_ask() {
        return false;
    }
    let (id, answer) = app.ask_as(Asker::Forget, question, consequence());
    loop {
        match answer.recv_timeout(std::time::Duration::from_millis(100)) {
            Ok(yes) => return yes,
            Err(crossbeam_channel::RecvTimeoutError::Timeout) if cancel.is_cancelled() => {
                app.withdraw(id);
                return false;
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => return false,
        }
    }
}

/// Whether a forget asked for now is to be asked of the user first: asked
/// by their hand in the window (a menu, the palette, a key), never by an
/// agent, which was asked already (`Declared::asks_agents`), nor by a
/// script, which the user ran.
pub fn asks_first() -> bool {
    crate::scheduler::on_window_thread() && !crate::permissions::from_elsewhere()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The question waits for its answer, Cancel and the window gone
    /// included, and withdraws itself once cancelled.
    #[test]
    fn the_question_waits_for_its_answer() {
        let tmp = tempfile::tempdir().unwrap();
        let app = Arc::new(App::new(crate::app::AppConfig::ephemeral(tmp.path())).unwrap());
        app.set_window_shown();
        for answer in [true, false] {
            let asking = Arc::clone(&app);
            let asked = std::thread::spawn(move || {
                ask_to_forget(
                    &asking,
                    question(crate::words::Name("Photos".into()), Opens::Vault),
                    &CancelToken::new(),
                )
            });
            let question = loop {
                if let Some(q) = app.take_questions().into_iter().next() {
                    break q;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            assert_eq!(question.asker, Asker::Forget);
            assert_eq!(
                question.title.english(),
                "Forget the password Skwir keeps for “Photos”?"
            );
            assert_eq!(question.detail, consequence());
            app.answer(question.id, answer);
            assert_eq!(asked.join().unwrap(), answer);
        }
        let cancel = CancelToken::new();
        cancel.cancel();
        assert!(!ask_to_forget(
            &app,
            question(a_volume(), Opens::Volume),
            &cancel
        ));
        assert!(app.take_questions().is_empty(), "withdrawn once cancelled");
    }
}
