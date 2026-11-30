//! A custom action as its record says it, read and checked.

use crate::others::Manager;
use skwir_core::registry::Icon;
use skwir_core::words;
use skwir_core::words::{Named, Words};
use skwir_platform::exec::Line;
use skwir_platform::mime;

/// What an action is shown for, and given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applies {
    Files,
    Folders,
    /// Files and folders.
    Both,
    /// The folder shown, from its background: `%f` is the folder.
    Here,
}

impl Applies {
    /// Each, as [`values::APPLIES`] names them.
    pub const ALL: [Applies; 4] = [
        Applies::Files,
        Applies::Folders,
        Applies::Both,
        Applies::Here,
    ];
}

/// How many chosen entries it is shown for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    Any,
    One,
    Several,
}

impl Count {
    /// Each, as [`values::COUNT`] names them.
    pub const ALL: [Count; 3] = [Count::Any, Count::One, Count::Several];
}

/// How it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    /// Started and left to itself: a program with a window of its own (an
    /// editor), which no one waits for.
    Background,
    /// In a terminal, closed with the program or kept open on the user's
    /// shell (`Action::keeps_terminal`).
    Terminal,
    /// To its end, what it wrote copied; shown in Activity meanwhile.
    Output,
    /// To its end, shown in Activity with Cancel meanwhile: a tool that
    /// works and ends (a conversion), said if it fails.
    Operation,
}

impl Runs {
    /// Each, as [`values::RUNS`] names them.
    pub const ALL: [Runs; 4] = [
        Runs::Background,
        Runs::Terminal,
        Runs::Output,
        Runs::Operation,
    ];

    /// Whether its programs are waited for to their end (shown in
    /// Activity meanwhile), not only started.
    pub fn waits(self) -> bool {
        matches!(self, Runs::Output | Runs::Operation)
    }
}

/// The menu's group it stands in (ADR-099): open it, copy and keep it,
/// change it, make or find from it, the tools it opens, describe it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Open,
    Keep,
    Change,
    Make,
    Tools,
    Describe,
}

impl Group {
    /// Every group, as [`values::GROUP`] names them.
    pub const ALL: [Group; 6] = [
        Group::Open,
        Group::Keep,
        Group::Change,
        Group::Make,
        Group::Tools,
        Group::Describe,
    ];

    /// The group stored as `value`.
    pub fn of(value: &str) -> Option<Group> {
        values::GROUP
            .iter()
            .position(|&group| group == value)
            .map(|at| Group::ALL[at])
    }

    /// Its order in a menu: one for every action of the group, so that the
    /// list's order is the menu's (the menu sorts stably), in the middle
    /// of its hundreds and below what changes destroy (280 to 299).
    pub fn order(self) -> i32 {
        match self {
            Group::Open => 60,
            Group::Keep => 160,
            Group::Change => 260,
            Group::Make => 360,
            Group::Tools => 460,
            Group::Describe => 560,
        }
    }
}

/// The value `of` is stored as, `all` and `names` in one order (`Runs::ALL`
/// and [`values::RUNS`]).
pub fn stored<T: PartialEq>(of: &T, all: &[T], names: &[&'static str]) -> &'static str {
    all.iter()
        .position(|v| v == of)
        .and_then(|at| names.get(at))
        .copied()
        .unwrap_or_default()
}

/// The values each choice of a record takes, as stored.
pub mod values {
    pub const APPLIES: [&str; 4] = ["files", "folders", "both", "here"];
    pub const COUNT: [&str; 3] = ["any", "one", "several"];
    pub const RUNS: [&str; 4] = ["background", "terminal", "output", "operation"];
    pub const GROUP: [&str; 6] = ["open", "keep", "change", "make", "tools", "describe"];
    /// What a terminal does once the program ends: closes, or stays open
    /// on the user's shell.
    pub const ENDS: [&str; 2] = ["close", "keep"];
}

/// What an action's runs are told beside their arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// Their arguments alone.
    Arguments,
    /// Nautilus's variables too, as Nautilus tells its scripts: many read
    /// the chosen paths there (`NAUTILUS_SCRIPT_SELECTED_FILE_PATHS`), not
    /// in their arguments.
    Nautilus,
}

/// One custom action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    pub id: String,
    pub label: String,
    /// The line as written, read into [`Action::line`].
    pub written: String,
    pub line: Line,
    pub applies: Applies,
    pub count: Count,
    /// Words that name types (`mime::names_types`), any of which will do.
    pub types: Vec<String>,
    pub runs: Runs,
    /// In a terminal: it stays open on the user's shell once the program
    /// ends, for what it wrote to be read; else it closes with it, as an
    /// application's terminal does (`Terminal=true`).
    pub keeps_terminal: bool,
    pub group: Group,
    pub submenu: Option<String>,
    /// The icon its row shows: none by default.
    pub icon: Option<Icon>,
    /// The icon its submenu shows, one of the user's: the same in every
    /// action naming it, the list keeps them so (`State::keep_submenu_icons`).
    pub submenu_icon: Option<Icon>,
    pub enabled: bool,
    /// The file manager that keeps it (ADR-152, 7), `None` for one of the
    /// user's: named beside it in the palette, and what its runs are told
    /// beside their arguments is what that one tells (`Action::told`).
    pub from: Option<Manager>,
}

/// Why a record is no action.
pub enum Unread {
    /// What it says is wrong: said to whoever wrote it.
    Wrong(anyhow::Error),
    /// A value only a newer Skwir knows (a choice): left out, unsaid.
    Newer,
}

/// The command `written` of an action that `applies` and `runs` so, as
/// the list's check and the line under its field read it alike.
pub fn command_line(written: &str, applies: Applies, runs: Runs) -> anyhow::Result<Line> {
    let line = Line::typed(written)?;
    if applies != Applies::Here && !line.names_files() {
        anyhow::bail!(words!(
            custom_actions_names_no_files =
                "the command names no files: add %F for all of them, or %f to run it once for each",
            note = "An error in a custom action's command, which is for files or folders. %F and %f are field codes: keep them as written."
        ));
    }
    if runs == Runs::Terminal && line.names_files() && !line.takes_many() {
        anyhow::bail!(words!(
            custom_actions_terminal_once =
                "in a terminal, an action is given its files at once: use %F or %U",
            note = "An error in a custom action that runs in a terminal and names its files one by one (%f). %F and %U are field codes: keep them as written."
        ));
    }
    Ok(line)
}

impl Action {
    /// The action a record says.
    pub fn read(record: &toml::Table) -> Result<Action, Unread> {
        let text = |key: &str| {
            record
                .get(key)
                .and_then(toml::Value::as_str)
                .map(str::trim)
                .unwrap_or_default()
        };
        let label = text("label");
        let id = text("id");
        if id.is_empty() {
            return Err(Unread::Wrong(anyhow::anyhow!(words!(
                custom_actions_needs_id = "every action needs an id: give it one with id = \"…\"",
                note = "An error in the settings file's list of custom actions: a record written without an id (id = \"…\" is written as is)."
            ))));
        }
        let named = || Named(Words::name_alone(label.to_owned()));
        let wrong = |error: anyhow::Error| {
            Unread::Wrong(anyhow::anyhow!(words!(
                custom_actions_wrong = "{ $action }: { $error }",
                action = named(),
                error = error,
                note = "An error in a custom action: action is its name, error what is wrong."
            )))
        };
        if label.is_empty() {
            return Err(Unread::Wrong(anyhow::anyhow!(words!(
                custom_actions_needs_label = "every action needs a name",
                note = "An error in the list of custom actions: one has no name."
            ))));
        }
        let choice = |key: &str, values: &[&'static str], default: &'static str| {
            let value = text(key);
            let value = if value.is_empty() { default } else { value };
            values.iter().position(|v| *v == value).ok_or(Unread::Newer)
        };
        let applies = Applies::ALL[choice("applies", &values::APPLIES, "both")?];
        let count = Count::ALL[choice("count", &values::COUNT, "any")?];
        let runs = Runs::ALL[choice("runs", &values::RUNS, "background")?];
        let group = Group::ALL[choice("group", &values::GROUP, "open")?];
        let keeps_terminal = choice("ends", &values::ENDS, "close")? == 1;
        let written = text("line");
        let line = command_line(written, applies, runs).map_err(wrong)?;
        let mut types = Vec::new();
        // The commas an input method types count as commas (Chinese's
        // full-width one and its enumeration comma).
        for word in text("types")
            .split([',', '\u{ff0c}', '\u{3001}'])
            .map(str::trim)
            .filter(|w| !w.is_empty())
        {
            if !mime::names_types(word) {
                return Err(wrong(anyhow::anyhow!(words!(
                    custom_actions_not_a_type = "{ $word } names no type: write a kind (image), a type (image/png, image/*) or an extension (.png)",
                    word = skwir_core::words::Name(word.to_owned()),
                    note = "An error in a custom action's types. word: what was written; image, image/png, image/* and .png are examples to keep as written."
                ))));
            }
            types.push(word.to_owned());
        }
        let submenu = Some(text("submenu"))
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        Ok(Action {
            id: id.to_owned(),
            label: label.to_owned(),
            written: written.to_owned(),
            line,
            applies,
            count,
            types,
            runs,
            keeps_terminal,
            group,
            submenu,
            icon: Icon::read(text("icon")),
            submenu_icon: Icon::read(text("submenu_icon")),
            enabled: record
                .get("enabled")
                .and_then(toml::Value::as_bool)
                .unwrap_or(true),
            from: None,
        })
    }

    /// Its name, quoted as a name is where it is said.
    pub fn named(&self) -> Named {
        Named(Words::name_alone(self.label.clone()))
    }

    /// What its runs are told beside their arguments: what the file
    /// manager that keeps it tells.
    pub fn told(&self) -> Told {
        match self.from {
            Some(Manager::Nautilus) => Told::Nautilus,
            Some(
                Manager::Dolphin | Manager::Nemo | Manager::Thunar | Manager::FileManagerActions,
            )
            | None => Told::Arguments,
        }
    }

    /// The submenu of the user's naming it is in, as they wrote it: what
    /// the palette says beside its name. One of the menu's own (Open With,
    /// kept by its id) is none: the action alone says it there.
    pub fn said_in(&self) -> Option<&str> {
        self.submenu
            .as_deref()
            .and_then(skwir_core::settings::submenu_named)
    }
}

/// The actions of a list, each record read; those wrong or newer left out,
/// and of two with one id the second (what names it would run the first).
pub fn read_all(value: Option<&toml::Value>) -> Vec<Action> {
    let mut ids = std::collections::HashSet::new();
    value
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
        .filter_map(|record| Action::read(record).ok())
        .filter(|action| ids.insert(action.id.clone()))
        .collect()
}

/// The list's own check (`SettingSpec::validate_with`): every action reads,
/// and no two say the same in one menu (their name and submenu) nor in
/// the palette (their name and the submenu of the user's naming they are
/// in, `Action::said_in`: one in a menu's own submenu, as Open With, reads
/// there as one in none). Two of one id are core's: refused where the
/// list is changed, noted in a file, the later given its own by the dialog
/// (`SettingSpec::repeated_ids`).
pub fn check(value: &toml::Value) -> anyhow::Result<()> {
    let mut in_menus = std::collections::HashSet::new();
    let mut in_palette = std::collections::HashSet::new();
    for record in value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
    {
        match Action::read(record) {
            Ok(action) => {
                let label = action.label.to_lowercase();
                anyhow::ensure!(
                    in_menus.insert((action.submenu.clone(), label.clone())),
                    words!(
                        custom_actions_twice =
                            "two actions are called { $action } in one menu: name one otherwise",
                        action = action.named(),
                        note = "An error in the list of custom actions: two with the same name in the same submenu."
                    )
                );
                anyhow::ensure!(
                    in_palette.insert((action.said_in().map(str::to_owned), label)),
                    words!(
                        custom_actions_twice_in_palette = "two actions are called { $action } and neither is in a submenu of yours: the palette would say them alike, so name one otherwise",
                        action = action.named(),
                        note = "An error in the list of custom actions: two with the same name, one in a submenu the menu has of its own (as Open With) and the other in another such or in none, which the palette and F1's list of actions name alike (“Run …”)."
                    )
                );
            }
            Err(Unread::Wrong(error)) => return Err(error),
            Err(Unread::Newer) => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(pairs: &[(&str, &str)]) -> toml::Table {
        let mut table = toml::Table::new();
        table.insert("id".into(), "a1".into());
        table.insert("label".into(), "Open in Code".into());
        table.insert("line".into(), "code %F".into());
        for (key, value) in pairs {
            table.insert((*key).into(), (*value).into());
        }
        table
    }

    fn read(pairs: &[(&str, &str)]) -> Result<Action, String> {
        Action::read(&record(pairs)).map_err(|e| match e {
            Unread::Wrong(e) => e.to_string(),
            Unread::Newer => "newer".into(),
        })
    }

    #[test]
    fn a_record_reads_with_its_defaults() {
        let action = read(&[]).unwrap();
        assert_eq!(
            (action.applies, action.count, action.runs, action.group),
            (Applies::Both, Count::Any, Runs::Background, Group::Open)
        );
        assert!(action.enabled && action.types.is_empty() && action.submenu.is_none());
        let action = read(&[
            ("types", " image , .gpx\u{ff0c}application/pdf "),
            ("submenu", "Tools"),
        ])
        .unwrap();
        assert_eq!(action.types, ["image", ".gpx", "application/pdf"]);
        assert_eq!(action.submenu.as_deref(), Some("Tools"));
    }

    #[test]
    fn what_cannot_run_as_written_is_refused() {
        for (pairs, says) in [
            (&[("line", "code")][..], "names no files"),
            (
                &[("line", "convert %F | lpr")][..],
                "means something to a shell",
            ),
            (&[("runs", "terminal"), ("line", "less %f")][..], "at once"),
            (&[("types", "image dir")][..], "names no type"),
            (&[("types", "kind:image")][..], "names no type"),
            (&[("types", ".tar.gz")][..], "names no type"),
            (&[("label", "")][..], "needs a name"),
            (&[("id", "")][..], "needs an id"),
        ] {
            let error = read(pairs).unwrap_err();
            assert!(
                error.contains(says),
                "{pairs:?} said {error:?}, not {says:?}"
            );
        }
        assert!(
            read(&[("applies", "here"), ("line", "git gui")]).is_ok(),
            "the folder needs no code"
        );
        assert_eq!(read(&[("runs", "teleport")]).unwrap_err(), "newer");
    }

    /// Two of one id (one copied by hand) are core's to note and the
    /// dialog's to take apart; read, the first is kept.
    #[test]
    fn two_actions_of_one_id_keep_the_first() {
        let list = toml::Value::Array(vec![
            toml::Value::Table(record(&[])),
            toml::Value::Table(record(&[("label", "Open in Code too")])),
        ]);
        assert!(check(&list).is_ok());
        let read = read_all(Some(&list));
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].label, "Open in Code");
    }

    #[test]
    fn two_actions_said_alike_in_one_menu_are_refused() {
        let list = |records: Vec<toml::Table>| {
            toml::Value::Array(records.into_iter().map(toml::Value::Table).collect())
        };
        let mut other = record(&[("label", "open in code")]);
        other.insert("id".into(), "b2".into());
        assert!(check(&list(vec![record(&[]), other.clone()])).is_err());
        other.insert("submenu".into(), "Editors".into());
        assert!(check(&list(vec![record(&[]), other])).is_ok());
        // One of a newer Skwir is left out, not refused.
        assert!(check(&list(vec![record(&[("runs", "teleport")])])).is_ok());
    }

    /// One in a submenu the menu has of its own (Open With) and one in
    /// none, or in another of the menu's: two menus, one line of the
    /// palette ("Run “Open in Code”"), refused saying so. One in a submenu
    /// of the user's reads apart there ("… from “Editors”").
    #[test]
    fn two_actions_the_palette_says_alike_are_refused() {
        let list = |records: Vec<toml::Table>| {
            toml::Value::Array(records.into_iter().map(toml::Value::Table).collect())
        };
        let in_submenu = |submenu: &str| {
            let mut other = record(&[("label", "open in code"), ("submenu", submenu)]);
            other.insert("id".into(), "b2".into());
            other
        };
        for (first, second) in [
            (record(&[]), in_submenu("@open_with")),
            (
                record(&[("submenu", "@compress")]),
                in_submenu("@open_with"),
            ),
        ] {
            let error = check(&list(vec![first, second])).unwrap_err().to_string();
            assert!(
                error.contains("neither is in a submenu of yours")
                    && error.contains("the palette would say them alike"),
                "{error}"
            );
        }
        assert!(check(&list(vec![record(&[]), in_submenu("Editors")])).is_ok());
        assert!(
            check(&list(vec![
                record(&[("submenu", "Editors")]),
                in_submenu("@open_with")
            ]))
            .is_ok()
        );
    }
}
