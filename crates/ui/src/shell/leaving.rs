//! Asked once, the first time the user leaves with tabs to lose (ADR-122,
//! amended 2026-12-18; issue #48): keep them for next time?
//!
//! What opens at startup is a chosen folder by default (General › Startup),
//! and the windows and tabs left open come back only once the user says
//! so. Few find the setting before losing their tabs, so the first time
//! they quit, or close the last of their own windows, with two tabs or more
//! that would be kept, Skwir asks: "Keep and quit" chooses the windows and
//! tabs left open and quits, "Quit" quits as before, Cancel keeps the
//! window. Whichever is answered, it is never asked again; nor where the
//! user chose what opens at startup themselves (`Settings::stored`).
//!
//! It is the user's question: never asked for what an agent or a script
//! asked (`Shell::elsewhere`), which lets one shown go unanswered, in a
//! window answering another program's dialog or a viewer's, nor where the
//! system ends Skwir (a signal, a Mac's log out or Dock: `finishing.rs`),
//! which waits for no one. A desktop that ends the session by closing its
//! windows (Plasma's log out on Wayland, a script's `wmctrl -c`) closes
//! them as their close buttons do, which nothing tells apart: it is asked
//! there, once, as for a close, as an application asks of unsaved work.
//!
//! Leaving asks each time while a file is open in another application
//! whose saves Skwir puts back (`Plugin::being_edited`, ADR-173): Skwir
//! gone, a later save there is lost, and nothing tells Skwir when that
//! application is done with it. "Finish editing and quit" ends the edits
//! as tasks (`PluginHost::end_edits`), which the program finishes without
//! its window as it finishes a copy (ADR-115). Asked whoever leaves, as
//! Quit's question is; where there is no window to ask in, or the system
//! ends Skwir, they are ended.

use gpui::{Context, Window};
use skwir_core::settings::{STARTUP, SettingSpec};
use skwir_core::words::Words;

use super::Shell;
use crate::prompts::Confirmed;

/// Whether the question was asked: answered either way, or the startup
/// chosen by the user.
pub(crate) const ASKED_KEY: &str = "ui.keep_tabs_asked";

/// What the question interrupted, which its answer carries on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    /// Quit (`Shell::quit`).
    Quit,
    /// The last window of the user's own closed (its close button, Close
    /// Window, its last tab closed).
    Close,
}

pub(crate) fn declare(app: &skwir_core::App) {
    app.settings.declare(SettingSpec::state(
        ASKED_KEY,
        skwir_core::words!(
            keep_tabs_asked_setting = "Whether Skwir asked, as you first quit with several tabs open, to open them again next time",
            note = "What a kept setting holds: whether the question was asked once, whatever \
                    was answered."
        ),
        toml::Value::Boolean(false),
    ));
}

/// What the question says, of `tabs` tabs and what it interrupts.
pub(crate) fn question(tabs: usize) -> Words {
    skwir_core::words!(
        keep_tabs_question = "{ $count ->
            [one] Keep your tab for next time?
           *[other] Keep your { $count } tabs for next time?
        }",
        count = tabs,
        note = "Asked once, the first time the user quits with several tabs open: whether \
                Skwir opens them again when it next starts."
    )
}

/// What it says under the question.
pub(crate) fn detail() -> Words {
    skwir_core::words!(
        keep_tabs_detail = "Skwir will open the windows and tabs you leave open each time it starts. You can change this in Settings › General › Startup.",
        note = "Under the question asked once as the user first quits with several tabs \
                open; Settings › General › Startup is the place of the setting, its page and \
                section as Settings names them."
    )
}

/// The answer that keeps them, then leaves.
pub(crate) fn keep(leaving: Leaving) -> Words {
    match leaving {
        Leaving::Quit => skwir_core::words!(
            keep_tabs_keep_and_quit = "Keep and quit",
            note = "A button of the question asked once as the user first quits with several \
                    tabs open: open them again from now on, and quit."
        ),
        Leaving::Close => skwir_core::words!(
            keep_tabs_keep_and_close = "Keep and close",
            note = "A button of the question asked once as the user first closes their last \
                    window with several tabs open: open them again from now on, and close it."
        ),
    }
}

/// The answer that leaves as before.
pub(crate) fn leave(leaving: Leaving) -> Words {
    match leaving {
        Leaving::Quit => skwir_core::words!(
            keep_tabs_quit = "Quit",
            note = "A button of the question asked once as the user first quits with several \
                    tabs open: quit, the tabs not kept."
        ),
        Leaving::Close => skwir_core::words!(
            keep_tabs_close = "Close",
            note = "A button of the question asked once as the user first closes their last \
                    window with several tabs open: close it, the tabs not kept."
        ),
    }
}

/// What Enter answers, in the panel's footer.
pub(crate) fn keys(leaving: Leaving) -> Words {
    match leaving {
        Leaving::Quit => skwir_core::words!(
            keep_tabs_quit_keys = "Enter to keep and quit",
            note = "The keys of the question asked once as the user first quits with several \
                    tabs open."
        ),
        Leaving::Close => skwir_core::words!(
            keep_tabs_close_keys = "Enter to keep and close",
            note = "The keys of the question asked once as the user first closes their last \
                    window with several tabs open."
        ),
    }
}

/// What leaving asks while `files` are being edited in another application.
pub(crate) fn editing_question(files: &[std::path::PathBuf]) -> Words {
    use skwir_core::words::{List, Name};
    skwir_core::words!(
        leaving_editing_question = "Still being edited: { $files }",
        files = List::and(files.iter().map(|file| Name::of(file))),
        note = "Asked as the user quits, or closes the last window, while encrypted files are open in another application. files: their names, quoted, as a list."
    )
}

/// What it says under the question.
pub(crate) fn editing_detail() -> Words {
    skwir_core::words!(
        leaving_editing_detail = "Skwir encrypts what you save there only while it runs. Save your changes and close the application first: anything saved there afterwards is lost.",
        note = "Under the question asked as the user leaves while encrypted files are open in another application. there, the application: the one the files are open in."
    )
}

/// The answer that ends the edits, then leaves.
pub(crate) fn end_edits(leaving: Leaving) -> Words {
    match leaving {
        Leaving::Quit => skwir_core::words!(
            leaving_editing_quit = "Finish editing and quit",
            note = "A button of the question asked as the user quits while encrypted files are open in another application: encrypt them a last time, then quit."
        ),
        Leaving::Close => skwir_core::words!(
            leaving_editing_close = "Finish editing and close",
            note = "A button of the question asked as the user closes the last window while encrypted files are open in another application: encrypt them a last time, then close it."
        ),
    }
}

/// What Enter answers, in the panel's footer.
pub(crate) fn editing_keys() -> Words {
    skwir_core::words!(
        leaving_editing_keys = "Enter to finish editing",
        note = "The keys of the question asked as the user leaves while encrypted files are open in another application."
    )
}

/// Whether the question is to be asked, of what the settings say and the
/// tabs that would be kept: `tabs` when so.
pub(crate) fn to_ask(app: &skwir_core::App) -> Option<usize> {
    let settings = &app.settings;
    if settings.stored::<String>(STARTUP).is_some() || settings.get::<bool>(ASKED_KEY) == Some(true)
    {
        return None;
    }
    let tabs: usize = app
        .saved_windows()
        .windows
        .iter()
        .map(|window| window.tabs.len())
        .sum();
    (tabs >= 2).then_some(tabs)
}

impl Shell {
    /// Ask whether the tabs are kept, where it is to be asked (above):
    /// whether it was. What is open gives way to it, as to Quit's
    /// question.
    pub(crate) fn ask_keep_tabs(
        &mut self,
        leaving: Leaving,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.elsewhere || self.chooser.is_some() || self.viewer.is_some() {
            // An agent's or a script's Quit or Close goes through whatever
            // is open (`ends_whatever_is_open`): the question shown goes
            // unanswered, to be asked another time.
            if self.asks_keep_tabs() {
                self.confirm_dismiss(window, cx);
            }
            return false;
        }
        if let Some(Confirmed::KeepTabs(asked)) = self.confirm.as_ref().map(|c| &c.then) {
            // Asked already. Quit again on it is Enter's answer, as on
            // Quit's own question; Quit while a close asks makes it Quit's.
            match (*asked, leaving) {
                (Leaving::Quit, Leaving::Quit) => self.confirm_accept(window, cx),
                (Leaving::Close, Leaving::Quit) => {
                    if let Some(c) = self.confirm.as_mut() {
                        c.then = Confirmed::KeepTabs(Leaving::Quit);
                    }
                    cx.notify();
                }
                (_, Leaving::Close) => {}
            }
            return true;
        }
        let Some(tabs) = to_ask(&self.app) else {
            return false;
        };
        self.give_way_to_quit(window, cx);
        self.open_confirm(question(tabs), Confirmed::KeepTabs(leaving), window, cx);
        if let Some(confirm) = self.confirm.as_mut() {
            confirm.detail = Some(detail());
        }
        true
    }

    /// Whether the question is shown.
    fn asks_keep_tabs(&self) -> bool {
        self.confirm
            .as_ref()
            .is_some_and(|c| matches!(c.then, Confirmed::KeepTabs(_)))
    }

    /// Its answer: the tabs kept (`keep`) or not, never asked again, and
    /// what it interrupted carried on.
    pub(crate) fn keep_tabs_answered(
        &mut self,
        keep: bool,
        leaving: Leaving,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let settings = &self.app.settings;
        settings.set(ASKED_KEY, toml::Value::Boolean(true));
        if keep {
            settings.set(STARTUP, toml::Value::String("last".into()));
        }
        if let Err(error) = settings.save() {
            tracing::warn!("what was answered of the tabs is not saved: {error:#}");
        }
        match leaving {
            Leaving::Quit => self.quit_asked(window, cx),
            Leaving::Close => {
                if !self.ask_end_edits(leaving, window, cx) {
                    self.close_window(window, cx);
                    window.remove_window();
                }
            }
        }
    }

    /// Ask before leaving ends the edits going on (above): whether it was,
    /// or is asked already, Quit's from then on where Quit asks.
    pub(crate) fn ask_end_edits(
        &mut self,
        leaving: Leaving,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let files = self.app.plugins.being_edited();
        if files.is_empty() {
            return false;
        }
        if let Some(Confirmed::EndEdits(asked)) = self.confirm.as_mut().map(|c| &mut c.then) {
            if leaving == Leaving::Quit {
                *asked = leaving;
            }
            cx.notify();
            return true;
        }
        self.give_way_to_quit(window, cx);
        self.open_confirm(
            editing_question(&files),
            Confirmed::EndEdits(leaving),
            window,
            cx,
        );
        if let Some(confirm) = self.confirm.as_mut() {
            confirm.detail = Some(editing_detail());
        }
        true
    }

    /// The edits are to end, and what the question interrupted goes on:
    /// each ends as a task, which the program finishes without the window.
    /// Where something else runs, Quit asks of it first, and they end once
    /// leaving is certain (`close_every_window`): Keep the window keeps
    /// them.
    pub(crate) fn end_edits_and_leave(
        &mut self,
        leaving: Leaving,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match leaving {
            Leaving::Quit if crate::finishing::under_way(&self.app) => {
                self.ask_of_what_runs(window, cx);
            }
            Leaving::Quit => self.close_every_window(window, cx),
            Leaving::Close => {
                self.app.plugins.end_edits(&self.app);
                self.close_window(window, cx);
                window.remove_window();
            }
        }
    }

    /// Restart (`ui.restart`): the user's windows kept for the start after
    /// (`tabs::keep_for_restart`), the program ended as Stop and quit ends
    /// it, and started again from where it was started once it takes no
    /// launch over (`finishing::restart_at_end`). After an update, what
    /// finishes it (ADR-142). Refused while what runs would be stopped,
    /// while another program waits for a dialog's answer, and while a
    /// viewer's window is up (ADR-151), which the program stays for.
    pub(crate) fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let refused = if crate::finishing::under_way(&self.app) {
            Some(skwir_core::words!(
                restart_under_way =
                    "Skwir cannot restart while operations run: restart once they end",
                note = "Why Restart did nothing: a restart would stop what is being copied, moved or deleted."
            ))
        } else if !self.app.plugins.being_edited().is_empty() {
            Some(skwir_core::words!(
                restart_editing = "Skwir cannot restart while an encrypted file is being edited: finish editing it first",
                note = "Why Restart did nothing: an encrypted file is open in another application, whose saves Skwir encrypts."
            ))
        } else if crate::finishing::answers_a_dialog(&self.app) {
            Some(skwir_core::words!(
                restart_dialog = "Skwir cannot restart while another program waits for its Open or Save dialog: answer it first",
                note = "Why Restart did nothing: a window of Skwir's answers another program's Open or Save dialog."
            ))
        } else if crate::finishing::views_files(&self.app) {
            // Quit leaves a viewer's window up and ends the program as it
            // closes: the restart would come long after, unasked.
            Some(skwir_core::words!(
                restart_viewer =
                    "Skwir cannot restart while a viewer's window is open: close it first",
                note = "Why Restart did nothing: a window shows files opened with skwir view, which a terminal may be waiting on."
            ))
        } else {
            None
        };
        if let Some(refused) = refused {
            self.set_status(refused, true, cx);
            return;
        }
        let Some(program) = skwir_platform::process::started_program() else {
            self.set_status(
                skwir_core::words!(
                    restart_no_program = "Skwir cannot tell where its program is: quit and start it yourself",
                    note = "Why Restart did nothing: the system did not say which file Skwir was started from."
                ),
                true,
                cx,
            );
            return;
        };
        if let Err(error) = skwir_core::tabs::keep_for_restart(&self.app) {
            self.set_status(
                skwir_core::words!(
                    restart_not_kept = "Skwir cannot keep its windows for a restart: { $error }",
                    error = format!("{error:#}"),
                    note = "Why Restart did nothing: its windows and tabs could not be written for the start after. error: the system's reason."
                ),
                true,
                cx,
            );
            return;
        }
        crate::finishing::restart_at_end(cx, program);
        self.stop_and_quit(window, cx);
    }

    /// Close the window as its close button does, the last of the user's
    /// own asking first whether its tabs are kept, and whether the edits
    /// going on end (above): whether it goes now. It stays while a question
    /// is asked, and goes with its answer.
    pub(crate) fn close_asking(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let last = self.chooser.is_none()
            && self.viewer.is_none()
            && crate::finishing::own_window_count(cx) <= 1;
        if last
            && (self.ask_keep_tabs(Leaving::Close, window, cx)
                || self.ask_end_edits(Leaving::Close, window, cx))
        {
            return false;
        }
        self.close_window(window, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use skwir_core::App;
    use skwir_core::location::Location;

    use super::*;

    /// An app showing `tabs` tabs of a folder of the test's own.
    fn showing(tabs: usize) -> (tempfile::TempDir, Arc<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::settings::declare(&app);
        crate::session::declare(&app);
        let here = Location::from_path(tmp.path());
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &here).unwrap();
        for _ in 1..tabs {
            app.new_tab(Some(pane), Some(here.clone()), true).unwrap();
        }
        (tmp, app)
    }

    #[test]
    fn asked_once_with_tabs_to_lose_where_the_startup_was_never_chosen() {
        let (_tmp, app) = showing(3);
        assert_eq!(to_ask(&app), Some(3), "three tabs, never asked");
        // Answered either way: never again.
        app.settings.set(ASKED_KEY, toml::Value::Boolean(true));
        assert_eq!(to_ask(&app), None);
        // A startup the user chose, whichever: never asked.
        let (_tmp, app) = showing(2);
        app.settings
            .set(STARTUP, toml::Value::String("folder".into()));
        assert_eq!(to_ask(&app), None, "a chosen folder, chosen");
        // One tab: nothing to lose.
        let (_tmp, app) = showing(1);
        assert_eq!(to_ask(&app), None);
    }

    #[test]
    fn its_words_count_the_tabs() {
        assert_eq!(question(4).say(), "Keep your 4 tabs for next time?");
        assert_eq!(keep(Leaving::Quit).say(), "Keep and quit");
        assert_eq!(leave(Leaving::Close).say(), "Close");
    }

    #[test]
    fn the_question_names_the_files_being_edited() {
        let files = ["/a/diary.txt.age", "/b/l'été.gpg"].map(std::path::PathBuf::from);
        assert_eq!(
            editing_question(&files).english(),
            "Still being edited: “diary.txt.age” and “l'été.gpg”"
        );
    }
}
