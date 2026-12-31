//! Context menu from the registry's `context` menu contributions, filtered by
//! `when` tokens evaluated against the selection.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::sizes::sized;
use crate::theme::Chosen;

use gpui::{
    AnyElement, Context, FocusHandle, MouseButton, Pixels, Point, ScrollHandle, Window, div,
    prelude::*, px,
};
use skwir_core::command::Invocation;
use skwir_core::op::PlanId;
use skwir_core::registry::{Check, ChoiceLook, MenuItem, MenuSource};
use skwir_core::tag_labels;
use skwir_core::words;
use skwir_core::words::Words;
use skwir_platform::mime::SelectionTypes;

use crate::elements::popover::PopoverAnchor;
use crate::modal::FocusReturn;
use crate::shell::Shell;
use crate::theme::Theme;

/// What the selection looks like, and where it is, for `when` evaluation
/// and key contexts.
#[derive(Clone, Copy, Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent flags, one per token of the `when` vocabulary"
)]
pub struct SelectionCtx {
    pub count: usize,
    pub all_dirs: bool,
    pub all_files: bool,
    /// Every selected entry is a package (ADR-158): a folder the system
    /// shows as one file, counted among the files.
    pub all_packages: bool,
    /// Some selected entry holds entries on disk, a package's included
    /// (`Entry::is_folder_on_disk`): what a count of the selection walks.
    pub holds_folders: bool,
    /// How many of those selected are folders, and how many files (what
    /// a dialog's answer gives, ADR-144, 11).
    pub dirs: usize,
    pub files: usize,
    /// Total size of the selected files, once every one's is known: a
    /// part is never shown as the total, so until then none
    /// (`Shell::sync_selection_hydration` asks for them).
    pub bytes: Option<u64>,
    /// The pane shows a folder, not a search, the shelf or another virtual
    /// location.
    pub folder: bool,
    /// The pane shows a search (`LocationProvider::searches`), whose pills
    /// take the trail's place.
    pub search: bool,
    /// Every selected entry is a place, no file (`EntryId::is_place`: a
    /// tag's in a tag location).
    pub all_places: bool,
    /// The location shown lists files kept elsewhere, which taking out
    /// leaves where they are (`Verbs::remove`): Delete runs `take_out`.
    pub refs: bool,
    /// The location shown takes files dropped or pasted (`Verbs::drop`).
    pub drops: bool,
    /// The location shown makes new places (`Verbs::create`).
    pub creates: bool,
    /// The location shown lists the trash's files, which it restores
    /// (`Verbs::restore`): Move to Trash does not apply there.
    pub restores: bool,
    /// The location shown says what opening an entry does
    /// (`Verbs::open`): what it lists is nothing to copy or rename.
    pub opens: bool,
    /// The pane is the window's Folders pane (ADR-154), no tab's.
    pub folders: bool,
}

/// What `when` can say about the selection, for menu items and key bindings
/// alike: one vocabulary, one table. `empty` is nothing selected; `folder`
/// is the pane showing a folder, which an item about the folder shown (New
/// Folder, Bookmark This Folder) needs beside `empty`; `search` is the pane
/// showing a search; `package`, every entry selected a package (ADR-158),
/// which `file` holds of too.
pub const SELECTION_TOKENS: [&str; 15] = [
    "empty",
    "selection",
    "single",
    "dir",
    "file",
    "package",
    "folder",
    "search",
    "place",
    "refs",
    "drops",
    "creates",
    "restores",
    "opens",
    "folders",
];

impl SelectionCtx {
    /// Whether one selection token holds; unknown tokens do not.
    pub fn holds(self, token: &str) -> bool {
        match token {
            "empty" => self.count == 0,
            "selection" => self.count > 0,
            "single" => self.count == 1,
            "dir" => self.count > 0 && self.all_dirs,
            "file" => self.count > 0 && self.all_files,
            "package" => self.count > 0 && self.all_packages,
            "folder" => self.folder,
            "search" => self.search,
            "place" => self.count > 0 && self.all_places,
            "refs" => self.refs,
            "drops" => self.drops,
            "creates" => self.creates,
            "restores" => self.restores,
            "opens" => self.opens,
            "folders" => self.folders,
            _ => false,
        }
    }

    /// Flags added to the pane key context: the tokens that hold.
    pub fn flags(self) -> Vec<&'static str> {
        SELECTION_TOKENS
            .into_iter()
            .filter(|token| self.holds(token))
            .collect()
    }
}

/// Space-separated tokens, all of which must hold; a token of
/// alternatives (`selection|folder`) holds when one of them does, and one
/// after `!` when it does not (`!refs`). `None` always holds. `kind:` and
/// `has:` ask `types` (`skwir_core::registry::MenuItem` has the
/// vocabulary).
pub fn when_holds(when: Option<&str>, ctx: SelectionCtx, types: &SelectionTypes) -> bool {
    when.is_none_or(|when| {
        when.split_whitespace()
            .all(|t| t.split('|').any(|alt| token_holds(alt, ctx, types)))
    })
}

fn token_holds(token: &str, ctx: SelectionCtx, types: &SelectionTypes) -> bool {
    if let Some(not) = token.strip_prefix('!') {
        return !token_holds(not, ctx, types);
    }
    types.token(token).unwrap_or_else(|| ctx.holds(token))
}

/// Whether `when` says anything about the selection's types (`kind:`,
/// `has:`, `runs`), which are worth working out only then.
pub fn asks_types(when: Option<&str>) -> bool {
    when.is_some_and(|when| {
        when.contains("kind:")
            || when.contains("has:")
            || when
                .split(|c: char| c.is_whitespace() || c == '|' || c == '!')
                .any(|token| token == "runs")
    })
}

pub struct MenuState {
    pub position: Point<Pixels>,
    pub items: Vec<MenuItem>,
    /// The menu owns the keyboard while it is open: otherwise keys reach the
    /// pane behind it and act on a selection the user can no longer see.
    pub focus: FocusHandle,
    /// Row under the keyboard cursor; the pointer moves it too.
    pub highlighted: Option<usize>,
    /// The submenu shown beside its row (`Row::Parent`), and the row of it
    /// the keyboard is on: `None` while the keyboard is in the menu's own
    /// rows, the submenu open beside them.
    pub open: Option<String>,
    pub sub_highlighted: Option<usize>,
    /// Where the open submenu's row stands, and where the submenu is
    /// drawn: both measured in prepaint (`PopoverAnchor`). A press there is
    /// no press outside the menu.
    sub_row: PopoverAnchor,
    sub_area: PopoverAnchor,
    sub_scroll: ScrollHandle,
    /// The pointer resting on a row: the submenu it opens, or the one it
    /// closes, once it has rested `REST` (`MenuState::rest_on`).
    rest: Option<gpui::Task<()>>,
    /// The value the pointer is on, in a choice drawn as stars, which light
    /// up to it, or as tags, the row under it saying what pressing it does
    /// (`said_of`).
    lit: Option<usize>,
    /// The value the keys are on in the choice's row they are on, moved
    /// by Left and Right and chosen by Enter or Space; none: the value
    /// chosen (`said_value`). On a row of tags it is the first as soon as
    /// the keys reach the row, and none while the pointer is there.
    cursor: Option<usize>,
    /// What had the keyboard before: a preview's menu gives it back to the
    /// preview, not to the pane.
    back: FocusReturn,
    /// Opened from the keyboard: no pointer says where, so the menu hangs
    /// from the cursor's row of this pane, or from the pane.
    pub keyboard: Option<KeyboardAnchor>,
    /// What is said beside an item in place of its binding's keys, by its
    /// index, where it is done another way: the drop menu's keys held
    /// while dropping.
    pub keys: Vec<Option<String>>,
    /// The rows of a menu taller than the window scroll (it is never
    /// taller: `PopoverAnchor::popup_at`), and the keyboard's row is
    /// brought into view (`MenuState::reveal`).
    scroll: ScrollHandle,
    /// Held for what opened it from outside the shell (a row of the
    /// Settings dialog's Exclusions page, `open_settings_menu`), which learns
    /// that the menu closed, however it did, when this is let go.
    pub(crate) held: Option<std::rc::Rc<()>>,
    /// The pane a context menu was opened for (`open_context_menu`): what
    /// it runs acts there, whichever the window's active pane is by then
    /// (the Folders pane, ADR-154, is never it). `None` for the others (a
    /// tab's, a place's), whose items name what they act on.
    pub pane: Option<skwir_core::workspace::PaneId>,
    /// A text field's menu (`open_field_menu`): it closes back into the
    /// field however it closes, so a press outside it only closes it,
    /// and the field is never left for its own menu (`TextInput::on_left`).
    field: bool,
    /// How its rows are made again once a source it asked knows more
    /// (`Shell::refill_menus`): a menu of no source's has none.
    pub(crate) refill: Option<Refill>,
    /// The checks pressed since the menu opened, by what they are
    /// (`item_key`): each shows what was pressed, whatever its source
    /// answers meanwhile, until the plans it began have ended and its
    /// source has said what is so since.
    pressed: HashMap<String, Pressed>,
    /// A refill put another item under the keys (`refill_with`), which no
    /// frame has shown yet: Enter waits for the frame that shows it
    /// (`render`), so a key acts only on the item it was pressed on.
    unseen: std::rc::Rc<std::cell::Cell<bool>>,
}

/// A check pressed, and what carries it out: a source that read the files
/// before the press answers what was so then, and never turns it back.
#[derive(Debug, Default)]
struct Pressed {
    /// What each press ran whose plan is being made, or waits to be: a
    /// check may run another command from one press to the next
    /// (`MenuItem::same`).
    making: Vec<Invocation>,
    /// The plans made of them that have not ended.
    plans: Vec<PlanId>,
    /// Those told finished whose run may not have told yet what it
    /// changed (`Executor::runs_plan`).
    ended: Vec<PlanId>,
}

impl Pressed {
    /// Where the press that ran `command` is among those being made, the
    /// pane it acts on said besides (`Shell::with_pane`).
    fn ran(&self, command: &Invocation) -> Option<usize> {
        self.making.iter().position(|made| {
            made.name == command.name
                && made.args.as_object().is_none_or(|args| {
                    args.iter()
                        .all(|(name, value)| command.args.get(name) == Some(value))
                })
        })
    }

    /// Whether nothing it began goes on, and what it changed was told.
    fn is_over(&self) -> bool {
        self.making.is_empty() && self.plans.is_empty() && self.ended.is_empty()
    }
}

/// What a menu's sources were asked (`MenuSource`), to ask them again once
/// one learned more on a worker (its `revision` moved, a Mac asked which
/// applications open a type): the menu's own items, and each source with
/// what it was asked, the revision it answered at and its answer. Its rows
/// then change in place (`MenuState::refill_with`).
#[derive(Clone, Default)]
pub(crate) struct Refill {
    own: Vec<MenuItem>,
    asked: Vec<Asked>,
}

/// A source a menu asked: with what, at which of its revisions, and what
/// it answered then.
#[derive(Clone)]
struct Asked {
    source: MenuSource,
    command: Invocation,
    seen: u64,
    answer: Answer,
    /// What an item of its answer began has ended (`Refill::ended`): asked
    /// again whatever its revision.
    ended: bool,
    /// Held while the menu is open, for a source that keeps something for
    /// it (`MenuSource::held_by`).
    _open: Option<std::sync::Arc<skwir_core::registry::MenuOpen>>,
}

/// What a source answered: its items, and whether it still reads what they
/// say (`registry::menu_answer_so_far`).
#[derive(Clone, Default, serde::Deserialize)]
pub(crate) struct Answer {
    pub(crate) items: Vec<MenuItem>,
    #[serde(default)]
    more: bool,
}

impl Asked {
    /// Its revision now.
    fn now(&self) -> u64 {
        self.source
            .revision
            .load(std::sync::atomic::Ordering::Acquire)
    }
}

impl Refill {
    /// Each source of `asked` asked with what it is given there (`ask`),
    /// its revision read first (what it learns while answering moves it
    /// again): `own` with their answers in place of what they replace
    /// (`merge`), and how to ask them again.
    fn asking(
        own: Vec<MenuItem>,
        asked: Vec<(MenuSource, Invocation)>,
        ask: impl Fn(&Invocation) -> Answer,
    ) -> (Vec<MenuItem>, Refill) {
        let asked = asked
            .into_iter()
            .map(|(source, command)| {
                let open = source.open.as_ref().map(|open| open.hold().into());
                let seen = source.revision.load(std::sync::atomic::Ordering::Acquire);
                let answer = ask(&command);
                Asked {
                    source,
                    command,
                    seen,
                    answer,
                    ended: false,
                    _open: open,
                }
            })
            .collect();
        let refill = Refill { own, asked };
        (refill.items(), refill)
    }

    /// Whether a source asked learned more since.
    pub(crate) fn moved(&self) -> bool {
        self.asked
            .iter()
            .any(|asked| asked.ended || asked.now() != asked.seen)
    }

    /// What the item `key` began has ended, done or not: its source says
    /// what is so now.
    fn ended(&mut self, key: &str) {
        for asked in &mut self.asked {
            asked.ended |= asked.answer.items.iter().any(|item| item_key(item) == key);
        }
    }

    /// Whether a source that answered the item `key` still reads what it
    /// says: its answer may be what was so before.
    fn reads(&self, key: &str) -> bool {
        self.asked
            .iter()
            .any(|asked| asked.answer.more && asked.answer.items.iter().any(|i| item_key(i) == key))
    }

    /// Whether any source was asked: a menu of none never fills in.
    fn asks(&self) -> bool {
        !self.asked.is_empty()
    }

    /// The sources that learned more since they answered asked again
    /// (`ask`), as they were, each other keeping its last answer, never
    /// asked: the menu's items made again of its own and the answers
    /// (`merge`), and what the rows answered anew run (`item_key`), whose
    /// state is their source's (`keep_state`).
    pub(crate) fn again(
        &mut self,
        ask: impl Fn(&Invocation) -> Answer,
    ) -> (Vec<MenuItem>, HashSet<String>) {
        let mut fresh = HashSet::new();
        for asked in &mut self.asked {
            let now = asked.now();
            if asked.ended || now != asked.seen {
                asked.ended = false;
                asked.seen = now;
                asked.answer = ask(&asked.command);
                fresh.extend(asked.answer.items.iter().map(item_key));
            }
        }
        (self.items(), fresh)
    }

    /// Its own items with each source's last answer in place of what it
    /// replaces.
    fn items(&self) -> Vec<MenuItem> {
        merge(
            self.own.clone(),
            self.asked
                .iter()
                .map(|asked| (asked.source.clone(), asked.answer.items.clone()))
                .collect(),
        )
    }
}

/// `items` made again (`Refill::again`) keeping what the user did to the
/// rows of `was` while the menu was open (a tag ticked, a rating chosen:
/// their checks), but on the rows answered anew (`fresh`), which say what
/// their source now knows.
pub(crate) fn keep_state(items: &mut [MenuItem], was: &[MenuItem], fresh: &HashSet<String>) {
    let checked: HashMap<String, Option<Check>> = was
        .iter()
        .map(|item| (item_key(item), item.checked))
        .filter(|(key, _)| !fresh.contains(key))
        .collect();
    for item in items {
        if let Some(&check) = checked.get(&item_key(item)) {
            item.checked = check;
        }
    }
}

/// Where a menu opened with the Menu key or Shift+F10 is drawn: under the
/// cursor's row of the pane or the sidebar it was opened in, when that
/// row is on screen, else at the top of the area. Both are measured in
/// the frame's prepaint (`elements::popover`).
pub struct KeyboardAnchor {
    pub host: MenuHost,
    pub row: PopoverAnchor,
    pub area: PopoverAnchor,
}

/// What a menu opened from the keyboard was opened in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuHost {
    Pane(skwir_core::workspace::PaneId),
    Sidebar,
    /// Its row is the cursor's cell, its area the panel.
    Terminal,
    /// A row of the Settings dialog (the Exclusions page's): its row and area
    /// are the dialog's own anchors, which it draws (`SettingsMenu`).
    Settings,
    /// A block of a pane's preview (a diagram's menu): its row is the
    /// block, its area the preview's content.
    Preview(skwir_core::workspace::PaneId, usize),
}

impl MenuHost {
    /// The menu stands above its anchor: the terminal is at the window's
    /// foot, with no room under it.
    fn above(self) -> bool {
        self == MenuHost::Terminal
    }
}

impl KeyboardAnchor {
    /// Anchors for a menu opened in `host`, measured when next drawn.
    pub fn new(host: MenuHost) -> Self {
        KeyboardAnchor {
            host,
            row: PopoverAnchor::default(),
            area: PopoverAnchor::default(),
        }
    }
}

impl MenuState {
    /// Take the keyboard for a menu of `items` at `position`, at `focus`
    /// (a field's menu's, which the field made), else a place of its own.
    pub(crate) fn open(
        position: Point<Pixels>,
        items: Vec<MenuItem>,
        focus: Option<gpui::FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        let back = FocusReturn::capture(window, cx);
        let field = focus.is_some();
        let focus = focus.unwrap_or_else(|| cx.focus_handle());
        window.focus(&focus, cx);
        // GPUI focuses the focusable element under a mouse-down after our
        // handler ran (the pane, here) unless the event is marked handled;
        // without this the menu opens unfocused and keys reach the pane.
        window.prevent_default();
        MenuState {
            position,
            items,
            focus,
            highlighted: None,
            open: None,
            sub_highlighted: None,
            sub_row: PopoverAnchor::default(),
            sub_area: PopoverAnchor::default(),
            sub_scroll: ScrollHandle::new(),
            rest: None,
            lit: None,
            cursor: None,
            back,
            keyboard: None,
            keys: Vec::new(),
            scroll: ScrollHandle::new(),
            held: None,
            pane: None,
            field,
            refill: None,
            pressed: HashMap::new(),
            unseen: std::rc::Rc::default(),
        }
    }

    /// Its rows made again (`items`, what a source learned since; `fresh`,
    /// what the rows it answered anew run): what the user did to the
    /// others while it was open stays (`keep_state`, a tag ticked). The
    /// keyboard's row stays on its item, found by what it runs, else where
    /// it was (a source's answer in place of what it replaced, "Open" to
    /// "Open With Preview"; Enter then waits for the frame that shows it),
    /// and so do the value its keys ring and the star the pointer lights.
    /// The submenu open stays open while it holds rows, and the one the
    /// pointer rests on still opens once it rested (`rest_on`).
    pub(crate) fn refill_with(
        &mut self,
        mut items: Vec<MenuItem>,
        refill: Refill,
        fresh: &HashSet<String>,
    ) {
        let fresh = self.answered(&items, &refill, fresh);
        keep_state(&mut items, &self.items, &fresh);
        let rows = self.rows();
        let was = self
            .highlighted
            .and_then(|i| rows.get(i).map(|row| (i, row_key(&self.items, row))));
        let sub_was = self.sub_highlighted.and_then(|i| {
            self.sub_rows()
                .get(i)
                .map(|row| (i, row_key(&self.items, row)))
        });
        // A value of a choice by what it runs: its index moves with the
        // rows that come before it.
        let value = |at: Option<usize>| at.and_then(|v| self.items.get(v)).map(item_key);
        let (cursor, lit) = (value(self.cursor), value(self.lit));
        self.items = items;
        self.refill = Some(refill);
        self.keys.clear();
        self.cursor = cursor.and_then(|key| index_of(&self.items, &key));
        self.lit = lit.and_then(|key| index_of(&self.items, &key));
        let rows = self.rows();
        let mut swapped = false;
        self.highlighted = was.map(|(i, key)| {
            let (at, found) = kept_row(&self.items, &rows, i, key.as_ref());
            if !found {
                // Another row where it was: the keys start again on the
                // value chosen there.
                self.cursor = None;
                swapped = true;
            }
            at
        });
        if let Some(name) = self.open.clone() {
            let sub = sub_rows_of(&self.items, &name);
            if sub.is_empty() {
                swapped |= self.sub_highlighted.is_some();
                self.close_sub();
            } else {
                self.sub_highlighted = sub_was.map(|(i, key)| {
                    let (at, found) = kept_row(&self.items, &sub, i, key.as_ref());
                    swapped |= !found;
                    at
                });
            }
        }
        if swapped {
            self.unseen.set(true);
        }
    }
}

impl MenuState {
    /// Of the rows of `items` answered anew (`fresh`), those that say what
    /// their source answered: not a check pressed while what it began goes
    /// on, nor while the source still reads what is so after it (`refill`).
    /// Whatever that is then, it is said: a press that changed nothing, or
    /// failed, is not left turned.
    fn answered(
        &mut self,
        items: &[MenuItem],
        refill: &Refill,
        fresh: &HashSet<String>,
    ) -> HashSet<String> {
        let mut fresh = fresh.clone();
        if self.pressed.is_empty() {
            return fresh;
        }
        for item in items {
            let key = item_key(item);
            let Some(pressed) = self.pressed.get(&key).filter(|_| fresh.contains(&key)) else {
                continue;
            };
            if !pressed.is_over() || refill.reads(&key) {
                fresh.remove(&key);
            }
        }
        self.pressed.retain(|key, _| !fresh.contains(key));
        fresh
    }

    /// `command`, which a check pressed may have run, was made the plan
    /// `plan`, or none (nothing to do, an error).
    fn press_made(&mut self, command: &Invocation, plan: Option<PlanId>) {
        let of = self
            .pressed
            .iter_mut()
            .find_map(|(key, pressed)| Some((key.clone(), pressed.ran(command)?, pressed)));
        let Some((key, at, pressed)) = of else {
            return;
        };
        pressed.making.remove(at);
        pressed.plans.extend(plan);
        self.press_over(&key);
    }

    /// Plan `plan` is told finished, done or stopped: what follows plans
    /// may be told what it changed only after (`presses_told`).
    fn press_ended(&mut self, plan: PlanId) {
        for pressed in self.pressed.values_mut() {
            if let Some(at) = pressed.plans.iter().position(|p| *p == plan) {
                pressed.ended.push(pressed.plans.remove(at));
            }
        }
    }

    /// The presses whose plans finished, and `runs` no more: what follows
    /// plans was told, so their source, asked again, says what is so after
    /// them, or that it reads it.
    fn presses_told(&mut self, runs: impl Fn(PlanId) -> bool) {
        let mut over = Vec::new();
        for (key, pressed) in &mut self.pressed {
            let before = pressed.ended.len();
            pressed.ended.retain(|plan| runs(*plan));
            if pressed.ended.len() < before {
                over.push(key.clone());
            }
        }
        for key in over {
            self.press_over(&key);
        }
    }

    /// Have the source of the check `key` say what is so, once nothing
    /// pressed on it goes on.
    fn press_over(&mut self, key: &str) {
        if self.pressed.get(key).is_some_and(Pressed::is_over)
            && let Some(refill) = &mut self.refill
        {
            refill.ended(key);
        }
    }
}

/// Where the item that runs `key` is among `items`.
fn index_of(items: &[MenuItem], key: &str) -> Option<usize> {
    items.iter().position(|item| item_key(item) == key)
}

/// Where a row that was at `at`, `key`, is among `rows` of `items`: where
/// it went, found by what it is (true), else the row now at `at`, or the
/// last.
fn kept_row(items: &[MenuItem], rows: &[Row], at: usize, key: Option<&String>) -> (usize, bool) {
    match rows
        .iter()
        .position(|row| row_key(items, row).as_ref() == key)
    {
        Some(found) => (found, true),
        None => (at.min(rows.len().saturating_sub(1)), false),
    }
}

/// What a row is, whatever its place: the command its item runs, the
/// submenu it opens.
pub(crate) fn row_key(items: &[MenuItem], row: &Row) -> Option<String> {
    match row {
        Row::Item(i) | Row::Choice(i) => items.get(*i).map(item_key),
        Row::Parent(name) => Some(format!("›{name}")),
    }
}

/// What an item is, whatever its place and its words: what its owner says
/// it is (`MenuItem::same`), else the command it runs, with its arguments,
/// but the state a check sets (`on`), which changes with what it shows.
pub(crate) fn item_key(item: &MenuItem) -> String {
    if let Some(same) = &item.same {
        format!("={same}")
    } else if item.checked.is_some() {
        check_key(&item.command)
    } else {
        format!("{}{}", item.command.name, item.command.args)
    }
}

/// [`item_key`] of a check that runs `command`.
fn check_key(command: &Invocation) -> String {
    let mut args = command.args.clone();
    if let Some(args) = args.as_object_mut() {
        args.remove("on");
    }
    format!("{}{args}", command.name)
}

/// What the menu shows, top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// Index into `MenuState::items`.
    Item(usize),
    /// The row of a submenu, which opens beside it.
    Parent(String),
    /// A choice drawn as one row (`as_row`), by the index of its first
    /// value.
    Choice(usize),
}

/// Where a menu is drawn among deferred draws (popups, dialogs): over the
/// window's parts and the popups hung from them.
const MENU: usize = 2;
/// Where a text field's menu is drawn: above every other deferred draw,
/// since its field may stand in any of them (a dialog, the palette, the
/// address's card, which opens as it is typed in).
const FIELD_MENU: usize = usize::MAX;

/// How long the pointer rests on a row before the submenu it opens opens,
/// or the one it leaves closes: long enough to cross another row on the
/// way to a submenu, short enough not to wait for it.
pub(crate) const REST: std::time::Duration = std::time::Duration::from_millis(250);

impl MenuState {
    pub fn rows(&self) -> Vec<Row> {
        rows_of(&self.items)
    }

    fn drawn(&self) -> Vec<(Row, bool)> {
        drawn_of(&self.items, &self.rows())
    }

    /// The open submenu's rows.
    fn sub_rows(&self) -> Vec<Row> {
        self.open
            .as_deref()
            .map(|name| sub_rows_of(&self.items, name))
            .unwrap_or_default()
    }

    fn sub_drawn(&self) -> Vec<(Row, bool)> {
        drawn_of(&self.items, &self.sub_rows())
    }

    /// The keyboard reached `row`: the rows scroll the least that shows
    /// it, in the prepaint of the frame that draws it.
    fn reveal(&self, row: usize) {
        self.scroll.scroll_to_item(child_of(&self.drawn(), row));
    }

    fn reveal_sub(&self, row: usize) {
        self.sub_scroll
            .scroll_to_item(child_of(&self.sub_drawn(), row));
    }

    /// Show `name`'s submenu beside its row, the keyboard left where it is.
    fn open_sub(&mut self, name: String) {
        if self.open.as_ref() != Some(&name) {
            self.open = Some(name);
            self.sub_highlighted = None;
            self.sub_area = PopoverAnchor::default();
            self.sub_scroll = ScrollHandle::new();
        }
    }

    fn close_sub(&mut self) {
        self.open = None;
        self.sub_highlighted = None;
        self.sub_area = PopoverAnchor::default();
    }

    /// Whether a press at `at` lands on the open submenu, which is part of
    /// the menu though drawn beside it.
    fn in_sub(&self, at: Point<Pixels>) -> bool {
        self.open.is_some()
            && self
                .sub_area
                .bounds()
                .is_some_and(|area| area.contains(&at))
    }
}

/// The pointer rests on the menu's `row`: once it has rested `REST`, the
/// submenu that row opens opens, or, on another row, the one open closes.
/// A row of the submenu itself, reached in time, keeps it (`rest` dropped).
/// Asked by its name, the submenu opens as the menu is then: filled in
/// meanwhile (`MenuState::refill_with`), with the rows it has by then; none
/// left, not at all.
fn rest_on(shell: &mut Shell, row: &Row, window: &mut Window, cx: &mut Context<Shell>) {
    let Some(menu) = shell.menu.as_mut() else {
        return;
    };
    let opens = match row {
        Row::Parent(name) => Some(name.clone()),
        Row::Item(_) | Row::Choice(_) => None,
    };
    if menu.open == opens {
        menu.rest = None;
        return;
    }
    menu.rest = Some(cx.spawn_in(window, async move |this, cx| {
        cx.background_executor().timer(REST).await;
        let _ = this.update(cx, |this, cx| {
            if let Some(menu) = this.menu.as_mut() {
                menu.rest = None;
                match opens {
                    Some(name) if !sub_rows_of(&menu.items, &name).is_empty() => {
                        menu.open_sub(name);
                    }
                    Some(_) => {}
                    None => menu.close_sub(),
                }
                cx.notify();
            }
        });
    }));
}

/// `rows` drawn, each with whether a separator stands above it: between
/// order groups (the hundreds digit, per the convention on
/// `skwir_core::registry::MenuItem`), a submenu's row in the group of its
/// first item.
fn drawn_of(items: &[MenuItem], rows: &[Row]) -> Vec<(Row, bool)> {
    let mut previous: Option<i32> = None;
    rows.iter()
        .map(|row| {
            let order = match row {
                Row::Item(index) | Row::Choice(index) => Some(items[*index].order),
                Row::Parent(name) => first_of(items, name).map(|first| items[first].order),
            };
            let separated = previous
                .zip(order)
                .is_some_and(|(before, order)| before / 100 != order / 100);
            previous = order.or(previous);
            (row.clone(), separated)
        })
        .collect()
}

/// What the row of the submenu `id` says: the words its items give it,
/// said where it is drawn.
/// The first rows of each group of the context menu (ADR-099, by its
/// hundreds), two at most, in the menus of a folder: a file's chosen in
/// it first, then a folder's, then its background's, each in order. What
/// a choice standing for
/// a group says to name it
/// (`skwir_core::settings::FieldChoice::menu_group`). A submenu is said
/// once, by its title, and a choice's values by the choice's name. What
/// runs a command of `owner`'s is left out: the list asking is `owner`'s,
/// and its own records are no example.
pub fn group_examples(items: &[MenuItem], owner: &str) -> BTreeMap<i32, Vec<Words>> {
    // Each row once in its group's examples: a submenu or a choice by its
    // id, an item by its words as data (one message and its arguments),
    // never by what they say.
    #[derive(PartialEq, Eq, Hash)]
    enum Seen<'a> {
        Submenu(&'a str),
        Choice(&'a str),
        Item(&'a Words),
    }
    let background = SelectionCtx {
        folder: true,
        drops: true,
        creates: true,
        ..SelectionCtx::default()
    };
    let file = SelectionCtx {
        count: 1,
        all_files: true,
        files: 1,
        ..background
    };
    let folder = SelectionCtx {
        count: 1,
        all_dirs: true,
        dirs: 1,
        ..background
    };
    let types = SelectionTypes::default();
    let mut ours: Vec<&MenuItem> = items
        .iter()
        .filter(|item| item.menu == "context")
        .filter(|item| skwir_core::settings::owner_of(&item.command.name) != owner)
        .collect();
    ours.sort_by_key(|item| item.order);
    let types = &types;
    let shown = [file, folder, background].into_iter().flat_map(|ctx| {
        ours.iter()
            .filter(move |item| when_holds(item.when.as_deref(), ctx, types))
    });
    let mut examples: BTreeMap<i32, Vec<Words>> = BTreeMap::new();
    let mut said = HashSet::new();
    for item in shown {
        let (seen, title) = match (&item.submenu, &item.choice) {
            (Some(submenu), _) => (Seen::Submenu(&submenu.id), &submenu.title),
            (None, Some(choice)) => (Seen::Choice(&choice.id), &choice.name),
            (None, None) => (Seen::Item(&item.title), &item.title),
        };
        let group = examples.entry(item.order.div_euclid(100)).or_default();
        if group.len() < 2 && said.insert(seen) {
            group.push(title.clone());
        }
    }
    examples
}

pub fn submenu_title(items: &[MenuItem], id: &str) -> String {
    items
        .iter()
        .find_map(|item| item.submenu.as_ref().filter(|submenu| submenu.id == id))
        .map(|submenu| submenu.title.say())
        .unwrap_or_default()
}

/// The first item of the submenu `name`, by order.
fn first_of(items: &[MenuItem], name: &str) -> Option<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.submenu_id() == Some(name))
        .min_by_key(|(_, item)| item.order)
        .map(|(index, _)| index)
}

/// Which child of the menu's rows `row` is drawn as: the separators above
/// it are children too.
fn child_of(drawn: &[(Row, bool)], row: usize) -> usize {
    let separators = drawn
        .iter()
        .take(row + 1)
        .filter(|(_, separated)| *separated)
        .count();
    row + separators
}

/// The menu's own rows, by order: its items, and a row for each submenu,
/// which opens beside it (`render`'s `popup_beside`), where its first item
/// stands. A submenu holds no submenu.
pub fn rows_of(items: &[MenuItem]) -> Vec<Row> {
    let mut by_order: Vec<usize> = (0..items.len()).collect();
    by_order.sort_by_key(|&index| items[index].order);
    let mut rows = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let mut parents: Vec<&str> = Vec::new();
    for index in by_order {
        match items[index].submenu_id() {
            None => run.push(index),
            Some(name) if !parents.contains(&name) => {
                rows.extend(level_rows(items, run.drain(..)));
                parents.push(name);
                rows.push(Row::Parent(name.to_owned()));
            }
            Some(_) => {}
        }
    }
    rows.extend(level_rows(items, run.drain(..)));
    rows
}

/// The rows of the submenu `name`, in order.
fn sub_rows_of(items: &[MenuItem], name: &str) -> Vec<Row> {
    level_rows(
        items,
        items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.submenu_id() == Some(name))
            .map(|(index, _)| index),
    )
}

/// The rows of `indices`, items of one menu or one submenu: each an item,
/// but a choice drawn as one row (`as_row`) where its first value is.
fn level_rows(items: &[MenuItem], indices: impl Iterator<Item = usize>) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut seen: Vec<usize> = Vec::new();
    for index in indices {
        if !as_row(items, index) {
            rows.push(Row::Item(index));
            continue;
        }
        let first = values_of(items, index)[0];
        if !seen.contains(&first) {
            seen.push(first);
            rows.push(Row::Choice(first));
        }
    }
    rows
}

/// The values of the choice `items[value]` is one of, in order: the items
/// beside it, in its menu or submenu, of the same choice. Itself alone for
/// an item of none.
fn values_of(items: &[MenuItem], value: usize) -> Vec<usize> {
    let item = &items[value];
    let Some(choice) = &item.choice else {
        return vec![value];
    };
    items
        .iter()
        .enumerate()
        .filter(|(_, other)| {
            other.submenu_id() == item.submenu_id()
                && other.choice.as_ref().is_some_and(|c| c.id == choice.id)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Whether the choice `items[value]` is one of is drawn as one row
/// (`ChoiceLook`): colors, stars and tags always; icons when every value has
/// one, five at most. Otherwise its values are rows, each checked or not.
fn as_row(items: &[MenuItem], value: usize) -> bool {
    let Some(choice) = &items[value].choice else {
        return false;
    };
    match choice.look {
        ChoiceLook::Colors | ChoiceLook::Stars | ChoiceLook::Tags => true,
        ChoiceLook::Icons => {
            let values = values_of(items, value);
            values.len() <= 5
                && values
                    .iter()
                    .all(|&v| items[v].icon.as_deref().is_some_and(bundled))
        }
    }
}

/// A choice's values in the order its row shows them: of stars, from one
/// star to the most, none (the last value) drawn as no star.
fn shown_values(items: &[MenuItem], first: usize) -> Vec<usize> {
    let values = values_of(items, first);
    match items[first].choice.as_ref().map(|choice| choice.look) {
        Some(ChoiceLook::Stars) => values.iter().rev().skip(1).copied().collect(),
        _ => values,
    }
}

/// Whether `items[value]` is one of a row of tags, each on or off by itself
/// (`ChoiceLook::Tags`).
fn is_tag(items: &[MenuItem], value: usize) -> bool {
    items[value]
        .choice
        .as_ref()
        .is_some_and(|choice| choice.look == ChoiceLook::Tags)
}

/// The value a choice's row says while the keys are on it: the one
/// chosen, else the first shown (of stars, the first star, unchecked: none
/// is drawn as no star; of tags, the first, whichever are on).
fn said_value(items: &[MenuItem], first: usize) -> usize {
    if is_tag(items, first) {
        return first;
    }
    let shown = shown_values(items, first);
    shown
        .iter()
        .copied()
        .find(|&v| items[v].is_on())
        .or_else(|| shown.first().copied())
        .unwrap_or(first)
}

/// The index in the tags' palette of the color `name`
/// (`skwir_core::metadata::TAG_COLORS`).
fn palette_index(name: &str) -> Option<usize> {
    skwir_core::metadata::TAG_COLORS
        .iter()
        .position(|c| *c == name)
}

/// Whether `icon` names a bundled icon.
fn bundled(icon: &str) -> bool {
    crate::toolbar::asset(&format!("toolbar/{icon}.svg")).is_some()
}

/// What a submenu's row says after its name, as it is drawn: the value
/// chosen, when the submenu holds nothing but the values of one choice
/// drawn as rows (a server's Thumbnails: Automatic).
fn chosen_in(items: &[MenuItem], submenu: &str) -> Option<String> {
    let mut values = items
        .iter()
        .filter(|item| item.submenu_id() == Some(submenu));
    let first = values.next()?;
    let id = &first.choice.as_ref()?.id;
    let mut chosen = first.is_on().then_some(first);
    for item in values {
        if item.choice.as_ref().map(|c| &c.id) != Some(id) {
            return None;
        }
        if item.is_on() {
            chosen = Some(item);
        }
    }
    chosen.map(|item| item.title.say())
}

/// The order from which an item ends the menu, after every group, a
/// submenu's row standing at its first item's order among them
/// (`skwir_core::registry::MenuItem`'s convention, ADR-099).
const LAST: i32 = 900;

/// The command of the menu's Properties item.
const PROPERTIES: &str = "ui.properties";

/// The words of the menu's Properties item: what a click does to its
/// switch, whatever the menu is about. Read at each frame, so a press of
/// Alt+Enter while the menu is open shows at once.
fn properties_title(shell: &Shell) -> Words {
    if shell.properties_hide() {
        words!(
            menu_hide_properties = "Hide Properties",
            note =
                "The last item of a file's menu while the properties are shown over the preview."
        )
    } else {
        words!(
            menu_properties = "Properties",
            note = "The last item of a file's menu: what it is, its size, its dates and more."
        )
    }
}

/// The items, with each source's answer in place of what it replaces
/// (an empty answer replaces nothing), in order.
pub(crate) fn merge(
    mut items: Vec<MenuItem>,
    answers: Vec<(MenuSource, Vec<MenuItem>)>,
) -> Vec<MenuItem> {
    for (source, answer) in answers {
        if answer.is_empty() {
            continue;
        }
        items.retain(|m| !source.replaces.contains(&m.command));
        items.extend(answer);
    }
    items.sort_by_key(|m| m.order);
    joined(items)
}

/// `items`, those that join a submenu by its id alone
/// (`Submenu::joining`) said by the words an item naming it has, and
/// standing in the menu itself where none does (its owner turned off).
fn joined(mut items: Vec<MenuItem>) -> Vec<MenuItem> {
    let named: HashMap<String, Words> = items
        .iter()
        .filter_map(|item| item.submenu.as_ref())
        .filter(|submenu| !submenu.title.is_empty())
        .map(|submenu| (submenu.id.to_string(), submenu.title.clone()))
        .collect();
    for item in &mut items {
        if let Some(submenu) = item.submenu.as_mut().filter(|s| s.title.is_empty()) {
            match named.get(&*submenu.id) {
                Some(title) => submenu.title = title.clone(),
                None => item.submenu = None,
            }
        }
    }
    items
}

/// The submenus of the context menu, each once, by its first row's order:
/// what a list's field naming a submenu suggests beside its own
/// (`RecordField::submenus`). Those of `owner`, the list's, are left out:
/// its own records name them.
pub fn submenus(items: &[MenuItem], owner: &str) -> Vec<(String, Words)> {
    let mut ours: Vec<&MenuItem> = items.iter().filter(|item| item.menu == "context").collect();
    ours.sort_by_key(|item| item.order);
    let mut seen = HashSet::new();
    ours.into_iter()
        .filter_map(|item| item.submenu.as_ref())
        .filter(|submenu| !submenu.title.is_empty())
        .filter(|submenu| skwir_core::settings::owner_of(&submenu.id) != owner)
        .filter(|submenu| seen.insert(submenu.id.to_string()))
        .map(|submenu| (submenu.id.to_string(), submenu.title.clone()))
        .collect()
}

impl Shell {
    pub fn open_context_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A row and its pane both see the right-click, and the pane's handler
        // focuses the pane first: keep the one menu and give it focus back.
        if let Some(menu) = self.menu.as_ref().filter(|menu| menu.position == position) {
            window.focus(&menu.focus, cx);
            window.prevent_default();
            return;
        }
        let (items, refill) = self.context_items();
        let pane = self.pane;
        // What it runs acts on the pane it was opened for, whichever the
        // window's active pane is by then (the Folders pane is never it).
        // Other menus (a tab's, a place's) name what they act on.
        if let Some(menu) = self.open_menu(position, items, window, cx) {
            menu.pane = Some(pane);
            menu.refill = refill.asks().then_some(refill);
        }
    }

    /// Each of `asked`'s sources asked with what it is given there, its
    /// revision read first (what it learns while answering moves it
    /// again): `own` with their answers in place of what they replace
    /// (`merge`), and how to ask them again.
    pub(crate) fn ask_menu_sources(
        &self,
        own: Vec<MenuItem>,
        asked: Vec<(MenuSource, Invocation)>,
    ) -> (Vec<MenuItem>, Refill) {
        Refill::asking(own, asked, |command| self.source_answer(command))
    }

    /// The open menus whose sources learned more since they were asked
    /// (`MenuSource::revision`), those sources asked again and their rows
    /// made anew in place: the context menu, the preview's More. Done as
    /// the window syncs, a wake after the source's worker moved it.
    pub(crate) fn refill_menus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = &mut self.menu {
            menu.presses_told(|plan| self.app.executor.runs_plan(plan));
        }
        if let Some(mut refill) = self
            .menu
            .as_ref()
            .and_then(|menu| menu.refill.as_ref())
            .filter(|refill| refill.moved())
            .cloned()
        {
            let (items, fresh) = refill.again(|command| self.source_answer(command));
            let items = self.items_run_here(items);
            if let Some(menu) = self.menu.as_mut() {
                // Its own items stay whatever the sources answer: never
                // empty. Not asked again until a source moves again.
                if items.is_empty() {
                    menu.refill = Some(refill);
                } else {
                    menu.refill_with(items, refill, &fresh);
                    cx.notify();
                }
            }
        }
        if self.preview_more_moved() {
            self.refill_preview_more(window, cx);
            cx.notify();
        }
    }

    /// Open the menu of `items` at `position`, as every menu of the window
    /// opens: of what the window runs of them (`items_run_here`, ADR-144,
    /// 1), and not at all where that leaves nothing, so no menu opens
    /// empty. What its caller then sets on its rows (the one highlighted,
    /// the keys they name) is set on the rows it shows.
    pub(crate) fn open_menu(
        &mut self,
        position: Point<Pixels>,
        items: Vec<MenuItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<&mut MenuState> {
        self.open_menu_at(position, items, None, window, cx)
    }

    /// `open_menu`, the keyboard at `focus` while it is open (a field's
    /// menu's, which the field made: `open_field_menu`).
    fn open_menu_at(
        &mut self,
        position: Point<Pixels>,
        items: Vec<MenuItem>,
        focus: Option<gpui::FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<&mut MenuState> {
        let items = self.items_run_here(items);
        if items.is_empty() {
            return None;
        }
        self.menu = Some(MenuState::open(position, items, focus, window, cx));
        cx.notify();
        self.menu.as_mut()
    }

    /// A text field's menu (`input::AskMenu`): what it can do to its text
    /// now, each row saying its keys and running `ui.field_edit`, which
    /// hands the field its keys' action once the menu gave it the
    /// keyboard back. Opened by the keyboard, its first row is ready.
    pub fn open_field_menu(
        &mut self,
        ask: &crate::input::AskMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::input::Edit;
        let row = |edit: Edit| {
            let (order, title, icon) = match edit {
                Edit::Undo => (
                    0,
                    words!(
                        menu_field_undo = "Undo",
                        note = "An item of a text field's menu: take back the last change of its text."
                    ),
                    "revert",
                ),
                Edit::Redo => (
                    1,
                    words!(
                        menu_field_redo = "Redo",
                        note = "An item of a text field's menu: make again the change of its text just taken back."
                    ),
                    "redo",
                ),
                Edit::Cut => (
                    100,
                    words!(
                        menu_field_cut = "Cut",
                        note = "An item of a text field's menu: copy the text selected and take it out."
                    ),
                    "cut",
                ),
                Edit::Copy => (
                    101,
                    words!(
                        menu_field_copy = "Copy",
                        note = "An item of a text field's menu: copy the text selected."
                    ),
                    "copy",
                ),
                Edit::Paste => (
                    102,
                    words!(
                        menu_field_paste = "Paste",
                        note = "An item of a text field's menu: put the clipboard's text where the caret is."
                    ),
                    "paste",
                ),
                Edit::Delete => (
                    103,
                    words!(
                        menu_field_delete = "Delete",
                        note = "An item of a text field's menu: take out the text selected."
                    ),
                    "close",
                ),
                Edit::SelectAll => (
                    200,
                    words!(
                        menu_field_select_all = "Select all",
                        note = "An item of a text field's menu: select all its text."
                    ),
                    "check",
                ),
            };
            let args = serde_json::json!({ "edit": edit });
            MenuItem::new(
                "field",
                title,
                icon,
                order,
                skwir_core::command::Invocation::with_args("ui.field_edit", &args),
            )
        };
        let items: Vec<MenuItem> = ask.edits.iter().copied().map(row).collect();
        let keys: Vec<Option<String>> = ask
            .edits
            .iter()
            .map(|edit| Some(crate::keymap::display_keys(edit.keys())))
            .collect();
        let Some(menu) = self.open_menu_at(ask.at, items, Some(ask.focus.clone()), window, cx)
        else {
            return;
        };
        // Every row is run here (a window's own command), so the rows and
        // their keys stay in step.
        if menu.items.len() == keys.len() {
            menu.keys = keys;
        }
        if ask.keyboard {
            menu.highlighted = Some(0);
        }
    }

    /// The context menu's items for the selection: the registered items
    /// whose `when` holds, with what the sources that apply answer in place
    /// of the items they replace, in order; and how to ask them again.
    fn context_items(&self) -> (Vec<MenuItem>, Refill) {
        let ctx = self.selection_ctx();
        let registry = &self.app.registry;
        let statics: Vec<MenuItem> = registry
            .menus
            .all()
            .into_iter()
            .filter(|m| m.menu == "context")
            .collect();
        let sources: Vec<MenuSource> = registry
            .menu_sources
            .all()
            .into_iter()
            .filter(|s| s.menu == "context")
            .collect();
        let whens = statics.iter().map(|m| m.when.as_deref());
        let types = if whens
            .chain(sources.iter().map(|s| s.when.as_deref()))
            .any(asks_types)
        {
            self.selection_types()
        } else {
            SelectionTypes::default()
        };
        let mut items: Vec<MenuItem> = statics
            .into_iter()
            .filter(|m| when_holds(m.when.as_deref(), ctx, &types))
            .collect();
        items.extend(self.verb_items(ctx));
        items.push(self.properties_item());
        let asked = sources
            .into_iter()
            .filter(|source| when_holds(source.when.as_deref(), ctx, &types))
            .map(|source| {
                let command = source.command.clone().with("pane", self.pane);
                (source, command)
            })
            .collect();
        self.ask_menu_sources(items, asked)
    }

    /// What `source` answers for the active pane; nothing when it fails.
    fn source_items(&self, source: &MenuSource) -> Vec<MenuItem> {
        self.source_answer(&source.command.clone().with("pane", self.pane))
            .items
    }

    /// What a menu's source answers, asked with what its menu gives
    /// (`command`); nothing when it fails.
    pub(crate) fn source_answer(&self, command: &Invocation) -> Answer {
        match self.app.dispatch(command) {
            Ok(skwir_core::command::Outcome::Value(value)) => serde_json::from_value(value)
                .unwrap_or_else(|e| {
                    tracing::debug!(command = %command.name, "menu source answer: {e}");
                    Answer::default()
                }),
            Ok(_) => Answer::default(),
            Err(e) => {
                tracing::debug!(command = %command.name, "menu source: {e:#}");
                Answer::default()
            }
        }
    }

    /// The menu's last item, as other file managers have it: Properties of
    /// what it is about (the folder, on its background), or hiding them
    /// where they cover a preview. One command either way, so the item
    /// names its keys; its words are read again at each frame
    /// (`properties_title`).
    fn properties_item(&self) -> MenuItem {
        MenuItem::new(
            "context",
            properties_title(self),
            "info",
            LAST,
            skwir_core::command::Invocation::new(PROPERTIES),
        )
    }

    /// `ui.context_menu` (Menu key, Shift+F10): the menu a right-click on
    /// the selection opens, or on the background with nothing selected,
    /// from the keyboard, its first item ready for Enter.
    /// What the location shown says its gestures are (`Verbs`), as
    /// items in its words: taking the selection out (what Delete does
    /// there, beside Move to Trash, which keeps its meaning) and making a
    /// new place, on the background.
    fn verb_items(&self, ctx: SelectionCtx) -> Vec<MenuItem> {
        let verbs = &self.ui().place.verbs;
        let item = |title: Words, command: &str, order: i32, icon: &str| {
            MenuItem::new(
                "context",
                title,
                icon,
                order,
                skwir_core::command::Invocation::new(command),
            )
        };
        let mut items = Vec::new();
        // A place selected alone has items of its own (a tag's: Remove Tag
        // From Every File).
        if let Some(remove) = verbs
            .remove
            .as_ref()
            .filter(|_| ctx.count > 0 && !ctx.all_places)
        {
            items.push(item(remove.title.clone(), "take_out", 280, "minus"));
        }
        if let Some(create) = verbs.create.as_ref().filter(|_| ctx.count == 0) {
            items.push(item(
                create.title.clone(),
                "ui.create_here",
                300,
                "folder-plus",
            ));
        }
        // The trash's files go back where they came from.
        if let Some(restore) = verbs.restore.as_ref().filter(|_| ctx.count > 0) {
            items.push(MenuItem {
                command: restore.clone().with("pane", self.pane),
                ..item(
                    words!(
                        menu_restore = "Restore",
                        note = "An item of the menu of files in the trash: put them back where they were."
                    ),
                    "",
                    1,
                    "revert",
                )
            });
        }
        items
    }

    pub fn open_context_menu_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.cursor_index() {
            self.with_view(|v, _| v.scroll_to(ix));
        }
        self.menu = None;
        self.open_context_menu(Point::default(), window, cx);
        let pane = self.pane;
        if let Some(menu) = &mut self.menu {
            menu.highlighted = Some(0);
            menu.keyboard = Some(KeyboardAnchor::new(MenuHost::Pane(pane)));
        }
    }

    /// Where the keyboard's menu hangs from in `pane`: its cursor row
    /// (`cursor`) or the pane itself.
    pub fn menu_marker(
        &self,
        pane: skwir_core::workspace::PaneId,
        cursor: bool,
    ) -> Option<AnyElement> {
        self.host_marker(MenuHost::Pane(pane), cursor)
    }

    pub fn menu_area_marker(&self, pane: skwir_core::workspace::PaneId) -> Option<AnyElement> {
        self.host_area_marker(MenuHost::Pane(pane))
    }

    /// Where the keyboard's menu hangs from in `host`: the cursor's row
    /// there (`cursor`).
    pub fn host_marker(&self, host: MenuHost, cursor: bool) -> Option<AnyElement> {
        let anchor = self.menu.as_ref()?.keyboard.as_ref()?;
        (anchor.host == host && cursor).then(|| anchor.row.marker())
    }

    /// Where the keyboard's menu hangs from in `host` when its cursor's
    /// row is not drawn: the area itself.
    pub fn host_area_marker(&self, host: MenuHost) -> Option<AnyElement> {
        let anchor = self.menu.as_ref()?.keyboard.as_ref()?;
        (anchor.host == host).then(|| anchor.area.marker())
    }

    /// The block of `pane`'s preview a menu opened from the keyboard hangs
    /// from, with its row's anchor and the preview's (`MenuHost::Preview`).
    pub fn preview_menu_anchor(
        &self,
        pane: skwir_core::workspace::PaneId,
    ) -> Option<(usize, PopoverAnchor, PopoverAnchor)> {
        let anchor = self.menu.as_ref()?.keyboard.as_ref()?;
        match anchor.host {
            MenuHost::Preview(on, block) if on == pane => {
                Some((block, anchor.row.clone(), anchor.area.clone()))
            }
            _ => None,
        }
    }

    /// The anchor of the keyboard's menu's row in `host`, for an element
    /// that draws its rows itself (the terminal's grid) to mark in its
    /// prepaint.
    pub fn host_row_anchor(&self, host: MenuHost) -> Option<PopoverAnchor> {
        let anchor = self.menu.as_ref()?.keyboard.as_ref()?;
        (anchor.host == host).then(|| anchor.row.clone())
    }

    /// The menu of a tab of the strip.
    pub fn open_tab_menu(
        &mut self,
        tab: skwir_core::workspace::TabId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item = |title: Words, command, order, icon: &str| {
            MenuItem::new("tab", title, icon, order, command)
        };
        let tab_args = serde_json::json!({ "tab": tab });
        // A tab alone in its window is a window already.
        let alone = {
            let ws = self.app.workspace.read();
            ws.window_of_tab(tab)
                .and_then(|w| ws.window(w))
                .is_none_or(|w| w.tabs().len() < 2)
        };
        let mut items = vec![
            item(
                words!(menu_close_tab = "Close Tab"),
                skwir_core::command::Invocation::with_args("tab.close", &tab_args),
                290,
                "close",
            ),
            item(
                words!(menu_new_tab = "New Tab"),
                skwir_core::command::Invocation::new("tab.new"),
                300,
                "tab-new",
            ),
            item(
                words!(menu_reopen_tab = "Reopen Closed Tab"),
                skwir_core::command::Invocation::new("tab.reopen"),
                310,
                "revert",
            ),
        ];
        if !alone {
            items.push(item(
                words!(menu_tab_to_window = "Move to New Window"),
                skwir_core::command::Invocation::with_args(
                    "tab.move",
                    &serde_json::json!({ "tab": tab, "new_window": true }),
                ),
                250,
                "window-new",
            ));
        }
        self.open_menu(position, items, window, cx);
    }

    /// A sidebar place's menu, for the place of `group` named `key`: Open
    /// and Open in New Tab, the place's own items (`Place::menu`: edit a
    /// saved search, a tag's color), Rename… and Remove From Sidebar from
    /// `Place::rename` and `Place::forget` for every place that has them,
    /// then how the sidebar arranges it: a place its owner offers is
    /// renamed, moved and hidden here, one suggested hidden, one kept
    /// moved through its owner. Eject last.
    pub fn open_place_menu(
        &mut self,
        group: &str,
        key: &str,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(arranged) = self.sidebar_place_of(group, key) else {
            return;
        };
        let place = &arranged.place;
        let item = |title: Words, command, order, icon: &str| {
            MenuItem::new("place", title, icon, order, command)
        };
        // While its owner works on it (unlocking, unmounting), the menu
        // offers nothing that would start over or race with that work,
        // as its row does.
        let busy = place.busy.is_some();
        let mut items = Vec::new();
        if !busy {
            items.push(item(
                words!(
                    menu_place_open = "Open",
                    note = "An item of a sidebar place's menu: show it in the pane."
                ),
                crate::sidebar::open_invocation(place),
                0,
                "open",
            ));
            // In a window of one tab (a dialog's), a place asked in a tab
            // opens in place, as Open does: no row offers a tab there
            // (ADR-144, 2). Told by the window's shape, as its tab strip
            // is (`WindowTabs::holds_tabs`), not by the command: a place
            // opened by a command of its own (a volume mounted, a server)
            // asks it with `tab`, which a dialog runs as it runs Open.
            if self.holds_tabs {
                items.push(item(
                    words!(menu_place_open_tab = "Open in New Tab"),
                    crate::sidebar::open_in_tab(place),
                    2,
                    "tab-new",
                ));
            }
            if let Some(open) = crate::sidebar::open_in_window(place) {
                items.push(item(
                    words!(menu_place_open_window = "Open in New Window"),
                    open,
                    2,
                    "window-new",
                ));
            }
        }
        items.extend(place.menu.iter().cloned());
        // What the sources of places' menus answer for it (a tag's pill:
        // the tag's own menu).
        items.extend(self.sourced(
            "place",
            serde_json::json!({ "location": place.location.arg() }),
        ));
        // Renamed by its owner (a bookmark, a saved search, a tag on every
        // file) or here, for one offered: F2 does the same.
        if let Some(rename) = self.sidebar_rename(&arranged) {
            items.push(item(
                words!(
                    menu_place_rename = "Rename…",
                    note = "An item of a sidebar place's menu: give it another name."
                ),
                rename,
                200,
                "rename",
            ));
        }
        // A place the user kept is taken out by its owner (the bookmark
        // removed, the search forgotten, the tag unpinned), as the pane's
        // keep button does; one offered or suggested is hidden here.
        if let Some(forget) = place.forget.clone() {
            items.push(item(
                words!(menu_place_remove = "Remove From Sidebar"),
                forget,
                285,
                "minus",
            ));
        }
        if let Some(up) = self.sidebar_move(&arranged, -1) {
            items.push(item(
                words!(
                    menu_place_up = "Move Up",
                    note = "An item of a sidebar place's menu: move it above the one before it."
                ),
                up,
                240,
                "up",
            ));
        }
        if let Some(down) = self.sidebar_move(&arranged, 1) {
            items.push(item(
                words!(
                    menu_place_down = "Move Down",
                    note = "An item of a sidebar place's menu: move it below the one after it."
                ),
                down,
                241,
                "down",
            ));
        }
        if arranged.role.hides() {
            items.push(item(
                words!(menu_place_hide = "Hide From Sidebar"),
                skwir_core::command::Invocation::with_args(
                    "ui.sidebar_place",
                    &serde_json::json!({ "group": group, "key": key, "hidden": true }),
                ),
                285,
                "eye-off",
            ));
        }
        if let Some(eject) = place.eject.as_ref().filter(|_| !busy) {
            items.push(item(
                words!(
                    menu_place_eject = "Eject",
                    note = "An item of a device's menu in the sidebar: unmount it, ready to be unplugged."
                ),
                eject.clone(),
                299,
                "eject",
            ));
        }
        items.sort_by_key(|m| m.order);
        self.open_menu(position, items, window, cx);
    }

    /// A tag's menu where a file shows it (an entry's chip, Properties,
    /// the preview's header): the tag's own menu, as the sources of tags'
    /// menus answer it (the tags plugin's: the same as its pill's and its
    /// place's in a tag location). `files`: shown on the selected files,
    /// which the menu then also acts on.
    pub fn open_tag_menu(
        &mut self,
        tag: &str,
        files: bool,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut items = self.sourced("tag", serde_json::json!({ "tags": [tag], "files": files }));
        items.sort_by_key(|m| m.order);
        self.open_menu(position, items, window, cx);
    }

    /// What every source of the menu `menu` answers, each asked with
    /// `args` beside its own (`MenuSource`).
    fn sourced(&self, menu: &str, args: serde_json::Value) -> Vec<MenuItem> {
        self.app
            .registry
            .menu_sources
            .all()
            .into_iter()
            .filter(|source| source.menu == menu)
            .flat_map(|mut source| {
                if let (Some(own), Some(given)) =
                    (source.command.args.as_object_mut(), args.as_object())
                {
                    own.extend(given.clone());
                }
                self.source_items(&source)
            })
            .collect()
    }

    /// The list header's own menu: which detail columns it shows. Choosing
    /// columns belongs where they are, not three clicks away in Settings, so
    /// the header answers a right-click with this instead of the dialog.
    pub fn open_column_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut items: Vec<MenuItem> = crate::views::list::COLUMNS
            .iter()
            .filter(|column| self.column_offered(column.detail))
            .enumerate()
            .map(|(i, column)| MenuItem {
                menu: "columns".into(),
                title: column.label_words(),
                command: skwir_core::command::Invocation::with_args(
                    "ui.columns",
                    &serde_json::json!({ "key": column.setting }),
                ),
                when: None,
                order: i as i32,
                icon: self.columns[column.detail].then(|| "check".to_owned()),
                submenu: None,
                checked: None,
                choice: None,
                color: None,
                same: None,
            })
            .collect();
        items.push(MenuItem::new(
            "columns",
            words!(
                menu_reset_widths = "Reset widths",
                note =
                    "An item of the menu of the list's header: give every column its width back."
            ),
            "revert",
            200,
            skwir_core::command::Invocation::new("ui.columns_reset"),
        ));
        self.open_menu(position, items, window, cx);
    }

    /// A group's heading's menu (ADR-130, 12): Select these, and Show only
    /// these where a query term keeps the group's files, the filter as it
    /// is narrowed by it (the groups are of what the filter keeps).
    pub fn open_group_menu(
        &mut self,
        group: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.ui().list.rows.clone();
        let Some(span) = rows.spans().get(group) else {
            return;
        };
        let pane = self.pane;
        let folded = rows.folded(group);
        let fold = |title: Words, order, mode: &str| {
            MenuItem::new(
                "group",
                title,
                "",
                order,
                skwir_core::command::Invocation::with_args(
                    "group_fold",
                    &serde_json::json!({ "group": group, "mode": mode, "pane": pane }),
                ),
            )
        };
        let mut items = vec![
            if folded {
                fold(
                    words!(
                        menu_group_unfold = "Unfold",
                        note = "An item of the menu of a group's heading in a folder grouped by something: show its files again."
                    ),
                    400,
                    "unfold",
                )
            } else {
                fold(
                    words!(
                        menu_group_fold = "Fold",
                        note = "An item of the menu of a group's heading: hide its files under the heading."
                    ),
                    400,
                    "fold",
                )
            },
            fold(
                words!(
                    menu_group_fold_others = "Fold the others",
                    note = "An item of the menu of a group's heading: hide the files of every other group."
                ),
                410,
                "fold_others",
            ),
        ];
        if (0..rows.spans().len()).any(|n| rows.folded(n)) {
            items.push(fold(
                words!(
                    menu_group_unfold_all = "Unfold all",
                    note =
                        "An item of the menu of a group's heading: show the files of every group."
                ),
                420,
                "unfold_all",
            ));
        }
        // A folded group's entries are not shown: nothing to select.
        if !folded {
            items.push(MenuItem::new(
                "group",
                words!(
                    menu_group_select = "Select these",
                    note = "An item of the menu of a group's heading: select its files."
                ),
                "check",
                0,
                skwir_core::command::Invocation::with_args(
                    "ui.select_group",
                    &serde_json::json!({ "group": group, "pane": pane }),
                ),
            ));
        }
        // The term is kept besides what filters the pane by the reader of
        // its words (`query.filter`'s `also`), which knows their grammar:
        // the shell writes none.
        if let Some(term) = span.group.as_ref().and_then(|g| g.term.clone())
            && self.app.commands.get("query.filter").is_some()
        {
            items.push(MenuItem::new(
                "group",
                words!(
                    menu_group_only = "Show only these",
                    note = "An item of the menu of a group's heading: filter the folder down to its files."
                ),
                "filter",
                300,
                skwir_core::command::Invocation::with_args(
                    "query.filter",
                    &serde_json::json!({ "facet": "also", "value": term, "pane": pane }),
                ),
            ));
        }
        self.open_menu(position, items, window, cx);
    }

    /// The preview's own menu: what people right-click a text for. Copy has
    /// no toolbar button; it lives here and on Ctrl+C.
    pub fn open_preview_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::preview::PreviewContent;
        let item = |order, title: Words, icon: &str, name: &str, args: serde_json::Value| {
            MenuItem::new(
                "preview",
                title,
                icon,
                order,
                skwir_core::command::Invocation::with_args(name, &args),
            )
        };
        let none = serde_json::json!({});
        // What a document and a structured preview are both asked, one
        // command each (`ui.preview_copy`…), as their keys are.
        let mut items = match &self.preview.content {
            Some(
                PreviewContent::Inspection(_)
                | PreviewContent::Image {
                    document: Some(_), ..
                },
            ) => vec![
                item(
                    0,
                    words!(
                        menu_preview_copy = "Copy",
                        note = "An item of the preview's menu: copy the text selected."
                    ),
                    "copy",
                    "ui.preview_copy",
                    none.clone(),
                ),
                item(
                    1,
                    words!(menu_preview_select_all = "Select all"),
                    "check",
                    "ui.preview_select_all",
                    none.clone(),
                ),
                item(
                    2,
                    words!(
                        menu_preview_find = "Find…",
                        note = "An item of the preview's menu: find a text in what it shows."
                    ),
                    "search",
                    "ui.preview_find",
                    none.clone(),
                ),
                item(100, menu_copy_path(), "copy", "ui.preview_copy_path", none),
            ],
            Some(_) => vec![item(
                100,
                menu_copy_path(),
                "copy",
                "ui.preview_copy_path",
                none,
            )],
            None => return,
        };
        // What plugins add, run with what the preview shows: after the
        // shell's own, by its order group (Print in 3xx, made from it).
        for plugin in self.preview_items() {
            let command = &plugin.command;
            let args = serde_json::json!({ "command": command.name, "args": command.args });
            let icon = plugin.icon.as_deref().unwrap_or_default();
            items.push(MenuItem::new(
                "preview",
                plugin.title.clone(),
                icon,
                300,
                skwir_core::command::Invocation::with_args("ui.preview_invoke", &args),
            ));
        }
        self.open_menu(position, items, window, cx);
    }

    /// The terminal's menu: copy, paste and select all; on a link, its
    /// own items; clearing the history. `at` is where the pointer opened
    /// it, `None` from the keyboard (the Menu key: hung above the cursor,
    /// its first item ready for Enter).
    pub fn open_terminal_menu(
        &mut self,
        at: Option<Point<Pixels>>,
        link: Option<&skwir_core::terminal::Link>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use skwir_core::terminal::Target;
        if !self.terminal.open {
            return;
        }
        let item = |order, title: Words, icon: &str, name: &str, args: serde_json::Value| {
            MenuItem::new(
                "terminal",
                title,
                icon,
                order,
                skwir_core::command::Invocation::with_args(name, &args),
            )
        };
        let none = serde_json::json!({});
        let mut items = Vec::new();
        if let Some(link) = link {
            // What a program wrote as a link may say something else than
            // where it leads: the item says where (ADR-029).
            let follow = if link.written {
                words!(
                    menu_follow_link_to = "Follow link to { $target }",
                    target = crate::links::shortened(&link.target),
                    note = "An item of the terminal's menu on a link whose text says something else than where it leads; target: where it leads (an address, a path), as it is."
                )
            } else {
                words!(
                    menu_follow_link = "Follow link",
                    note = "An item of the terminal's menu on a link."
                )
            };
            match &link.target {
                Target::Uri(uri) => {
                    let url = serde_json::json!({ "url": uri });
                    items.push(item(0, follow.clone(), "external", "ui.open_url", url));
                    let what = words!(
                        menu_copied_link = "the link's address",
                        note = "What was copied, said after “Copied”: a link's web address."
                    );
                    let text = serde_json::json!({ "text": uri, "what": what.to_data() });
                    items.push(item(
                        110,
                        words!(menu_copy_link = "Copy link address"),
                        "link",
                        "ui.copy_text",
                        text,
                    ));
                }
                Target::Path { path, line, .. } => {
                    let reveal = |tab: bool| {
                        let mut args = serde_json::json!({
                            "path": skwir_core::os_path::PathArg::from(path.clone()),
                            "tab": tab,
                        });
                        if let Some(line) = line {
                            args["line"] = (*line).into();
                        }
                        args
                    };
                    items.push(item(
                        0,
                        follow.clone(),
                        "folder",
                        "ui.reveal",
                        reveal(false),
                    ));
                    items.push(item(
                        1,
                        words!(menu_follow_link_tab = "Follow link in a new tab"),
                        "tab-new",
                        "ui.reveal",
                        reveal(true),
                    ));
                    // A name the clipboard cannot hold as text has no item.
                    if let Some(text) = path.to_str() {
                        let what = words!(
                            menu_copied_path = "the path",
                            note = "What was copied, said after “Copied”: a file's path."
                        );
                        let text = serde_json::json!({ "text": text, "what": what.to_data() });
                        items.push(item(110, menu_copy_path(), "link", "ui.copy_text", text));
                    }
                }
            }
        }
        if self.terminal_selected() {
            items.push(item(
                100,
                words!(
                    menu_terminal_copy = "Copy",
                    note = "An item of the terminal's menu: copy the text selected."
                ),
                "copy",
                "ui.terminal_copy",
                none.clone(),
            ));
        }
        items.push(item(
            101,
            words!(
                menu_terminal_paste = "Paste",
                note = "An item of the terminal's menu: paste the clipboard's text."
            ),
            "paste",
            "ui.terminal_paste",
            none.clone(),
        ));
        items.push(item(
            102,
            words!(menu_terminal_select_all = "Select all"),
            "check",
            "ui.terminal_select_all",
            none.clone(),
        ));
        if self.terminal_history() > 0 {
            items.push(item(
                300,
                words!(
                    menu_terminal_clear = "Clear the history",
                    note = "An item of the terminal's menu: forget what scrolled out of sight."
                ),
                "close",
                "ui.terminal_clear",
                none,
            ));
        }
        items.sort_by_key(|item| item.order);
        let keyboard = at.is_none();
        if let Some(menu) = self.open_menu(at.unwrap_or_default(), items, window, cx)
            && keyboard
        {
            menu.highlighted = Some(0);
            menu.keyboard = Some(KeyboardAnchor::new(MenuHost::Terminal));
        }
    }

    /// A menu the Settings dialog asks for (a Exclusions page row's: its ⋯,
    /// a right click, the Menu key or Shift+F10), drawn above the dialog
    /// as every menu is (deferred) and walked by the menu's keys, which
    /// Settings lets through while it is open (`takes_now`). Its items run
    /// the dialog's own commands (`ui.settings_*`). Opened from the
    /// keyboard it hangs from the dialog's row, else where the pointer
    /// pressed; the keyboard goes back to what had it when it closes.
    pub fn open_settings_menu(
        &mut self,
        asked: &crate::settings::SettingsMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if asked.items.is_empty() {
            return;
        }
        self.menu = None;
        let at = asked.at;
        let Some(menu) = self.open_menu(at.unwrap_or_default(), asked.items.clone(), window, cx)
        else {
            return;
        };
        menu.held = Some(std::rc::Rc::clone(&asked.held));
        if at.is_none() {
            menu.highlighted = Some(0);
            menu.keyboard = Some(KeyboardAnchor {
                host: MenuHost::Settings,
                row: asked.row.clone(),
                area: asked.area.clone(),
            });
        }
    }

    /// The Settings dialog closed: a menu it opened goes with it.
    pub(crate) fn close_settings_menu(&mut self) {
        if self.menu.as_ref().is_some_and(|menu| menu.held.is_some()) {
            self.menu = None;
        }
    }

    pub fn close_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.take() {
            menu.back.restore(window, &self.ui().focus, cx);
            cx.notify();
        }
    }

    /// Run `name` as a menu opened for `pane` asks it: as that pane's,
    /// while the window presents it. Gone meanwhile (its tab closed by a
    /// script), nothing runs: what was asked of a pane is never carried
    /// out on another (AGENTS.md, "Pane ownership").
    fn run_for_menu(
        &mut self,
        pane: Option<skwir_core::workspace::PaneId>,
        name: &str,
        args: serde_json::Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match pane {
            Some(pane) => {
                let ran = self.with_pane(pane, |this| this.run(name, args, window, cx));
                if ran.is_none() {
                    tracing::debug!(name, "not run: the pane its menu was opened for is gone");
                }
            }
            None => self.run(name, args, window, cx),
        }
    }

    /// Run the row, or open its submenu beside it.
    fn menu_activate(&mut self, row: &Row, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        let pane = menu.pane;
        match row {
            Row::Parent(name) => {
                menu.rest = None;
                menu.open_sub(name.clone());
                cx.notify();
            }
            Row::Item(index) => {
                let Some(item) = menu.items.get(*index) else {
                    return;
                };
                let command = item.command.clone();
                match (item.checked, item.choice.is_some()) {
                    // A value in words: chosen, the menu kept open.
                    (Some(_), true) => self.choose(*index, window, cx),
                    // A check among a submenu's, a set ticked through (the
                    // tags in Tags): the menu kept open for the next.
                    (Some(_), false) if item.submenu.is_some() => {
                        self.toggle(*index, window, cx);
                    }
                    _ => {
                        self.close_context_menu(window, cx);
                        self.run_for_menu(pane, &command.name, command.args, window, cx);
                    }
                }
            }
            // Enter or Space: the value the keys are on.
            Row::Choice(first) => {
                let shown = shown_values(&menu.items, *first);
                let on = menu.cursor.filter(|v| shown.contains(v));
                // The pointer on a row of tags, but on none of them: none
                // is shown as what Enter gives. The keys go to the first,
                // and the next press gives it.
                if on.is_none() && is_tag(&menu.items, *first) {
                    menu.cursor = Some(*first);
                    cx.notify();
                    return;
                }
                let v = on.unwrap_or_else(|| said_value(&menu.items, *first));
                self.choose(v, window, cx);
            }
        }
    }

    /// Turn the check `index` over, and every other that is the same (a
    /// tag's, in the row and in the submenu), the menu kept open. A command
    /// that takes the state it sets (`on`) is told the one the check now
    /// shows (a dash, or one not known, turns on): what is done is what is
    /// shown, whatever the files then hold, and a second press undoes the
    /// first.
    fn toggle(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        let item = &menu.items[index];
        let on = !item.is_on();
        let (key, command, pane) = (item_key(item), item.command.clone(), menu.pane);
        for item in &mut menu.items {
            if item.checked.is_some() && item_key(item) == key {
                item.checked = Some(if on { Check::On } else { Check::Off });
            }
        }
        let mut args = command.args;
        if let Some(set) = args.get_mut("on").filter(|set| set.is_boolean()) {
            *set = on.into();
        }
        let asked = Invocation {
            name: command.name.clone(),
            args: args.clone(),
        };
        if crate::shell::planning::plans(&self.app, &command.name) {
            let pressed = menu.pressed.entry(key).or_default();
            pressed.making.push(asked.clone());
        }
        cx.notify();
        self.run_for_menu(pane, &command.name, args, window, cx);
        // Neither being made nor waiting: it was not run.
        if !self.plans.making() {
            self.menu_press_made(&asked, None);
        }
    }

    /// What `command` made, for the open menu whose check ran it.
    pub(crate) fn menu_press_made(&mut self, command: &Invocation, plan: Option<PlanId>) {
        if let Some(menu) = &mut self.menu {
            menu.press_made(command, plan);
        }
    }

    /// The end of a plan, for the open menu whose check began it.
    pub(crate) fn menu_press_ended(&mut self, plan: PlanId) {
        if let Some(menu) = &mut self.menu {
            menu.press_ended(plan);
        }
    }

    /// Choose `value` of the choice it is one of: its command runs, and
    /// the menu stays open, saying the value now chosen, for another
    /// choice. Of stars, pressing the value chosen chooses none; of tags,
    /// pressing one turns it over (`toggle`).
    fn choose(&mut self, value: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        if is_tag(&menu.items, value) {
            self.toggle(value, window, cx);
            return;
        }
        let values = values_of(&menu.items, value);
        let stars = menu.items[value]
            .choice
            .as_ref()
            .is_some_and(|choice| choice.look == ChoiceLook::Stars);
        let pick = match values.last() {
            Some(&none) if stars && menu.items[value].is_on() => none,
            _ => value,
        };
        for &v in &values {
            menu.items[v].checked = Some(if v == pick { Check::On } else { Check::Off });
        }
        menu.cursor = None;
        let command = menu.items[pick].command.clone();
        cx.notify();
        self.run(&command.name, command.args, window, cx);
    }

    /// Left or Right on a choice's row: the keys move to the value before
    /// or after, in the order the row shows them (stars count up to the
    /// right), choosing nothing yet: Enter or Space chooses. Whether there
    /// was one there.
    fn move_cursor(&mut self, first: usize, right: bool) -> bool {
        let Some(menu) = self.menu.as_mut() else {
            return false;
        };
        let shown = shown_values(&menu.items, first);
        let at = menu
            .cursor
            .filter(|v| shown.contains(v))
            .unwrap_or_else(|| said_value(&menu.items, first));
        let Some(pos) = shown.iter().position(|&v| v == at) else {
            return false;
        };
        let next = if right {
            shown.get(pos + 1)
        } else {
            pos.checked_sub(1).and_then(|p| shown.get(p))
        };
        match next {
            Some(&v) => {
                menu.cursor = Some(v);
                true
            }
            None => false,
        }
    }

    /// `ui.menu_*`: keyboard control of the open context menu. In the
    /// submenu once Right, Enter or Space opened it from its row: Left or
    /// Escape go back to that row, the submenu closed.
    pub fn menu_command(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        // Enter on a row a refill gave another item, which no frame has
        // shown yet: pressed on the item before, it runs neither.
        if name == "menu_activate" && menu.unseen.get() {
            return;
        }
        // The keys take over from the pointer resting somewhere.
        menu.rest = None;
        let pointed = menu.lit.take();
        if menu.cursor.is_none() {
            // From the dot the pointer was on.
            menu.cursor = pointed.filter(|&v| is_tag(&menu.items, v));
        }
        if let Some(at) = menu.sub_highlighted {
            let rows = menu.sub_rows();
            let last = rows.len().saturating_sub(1);
            let current = rows.get(at).cloned();
            match name {
                // On a choice's row, Left and Right move along its values;
                // Left from the first goes back, as from any other row.
                "menu_collapse" | "menu_expand" if matches!(current, Some(Row::Choice(_))) => {
                    let right = name == "menu_expand";
                    if let Some(Row::Choice(first)) = current
                        && !self.move_cursor(first, right)
                        && !right
                        && let Some(menu) = self.menu.as_mut()
                    {
                        menu.close_sub();
                    }
                }
                "menu_close" | "menu_collapse" => menu.close_sub(),
                "menu_down" => {
                    menu.cursor = None;
                    menu.sub_highlighted = Some((at + 1).min(last));
                }
                "menu_up" => {
                    menu.cursor = None;
                    menu.sub_highlighted = Some(at.saturating_sub(1));
                }
                "menu_first" => {
                    menu.cursor = None;
                    menu.sub_highlighted = Some(0);
                }
                "menu_last" => {
                    menu.cursor = None;
                    menu.sub_highlighted = Some(last);
                }
                "menu_activate" => {
                    if let Some(row) = current {
                        self.menu_activate(&row, window, cx);
                    }
                }
                _ => {}
            }
            if let Some(menu) = &self.menu
                && let Some(row) = menu.sub_highlighted
            {
                menu.reveal_sub(row);
            }
            cx.notify();
            return;
        }
        let rows = menu.rows();
        let last = rows.len().saturating_sub(1);
        let current = menu.highlighted.and_then(|i| rows.get(i).cloned());
        match name {
            // A submenu the pointer opened closes first.
            "menu_close" if menu.open.is_some() => menu.close_sub(),
            "menu_close" => self.close_context_menu(window, cx),
            "menu_down" => {
                menu.close_sub();
                menu.cursor = None;
                menu.highlighted = Some(menu.highlighted.map_or(0, |i| (i + 1).min(last)));
            }
            "menu_up" => {
                menu.close_sub();
                menu.cursor = None;
                menu.highlighted = Some(menu.highlighted.map_or(last, |i| i.saturating_sub(1)));
            }
            "menu_first" => {
                menu.close_sub();
                menu.cursor = None;
                menu.highlighted = Some(0);
            }
            "menu_last" => {
                menu.close_sub();
                menu.cursor = None;
                menu.highlighted = Some(last);
            }
            "menu_collapse" | "menu_expand" if matches!(current, Some(Row::Choice(_))) => {
                if let Some(Row::Choice(first)) = current {
                    self.move_cursor(first, name == "menu_expand");
                }
            }
            "menu_expand" | "menu_activate" if matches!(current, Some(Row::Parent(_))) => {
                if let Some(Row::Parent(name)) = current {
                    menu.open_sub(name);
                    menu.sub_highlighted = Some(0);
                }
            }
            "menu_collapse" => menu.close_sub(),
            "menu_activate" => {
                if let Some(row) = current {
                    self.menu_activate(&row, window, cx);
                }
            }
            _ => {}
        }
        if let Some(menu) = &mut self.menu {
            // On a row of tags the keys are on one from the start: which is
            // said under it.
            if menu.cursor.is_none()
                && let Some(Row::Choice(first)) =
                    menu.highlighted.and_then(|i| menu.rows().get(i).cloned())
                && is_tag(&menu.items, first)
            {
                menu.cursor = Some(first);
            }
            if let Some(row) = menu.highlighted {
                menu.reveal(row);
            }
            if let Some(row) = menu.sub_highlighted {
                menu.reveal_sub(row);
            }
        }
        cx.notify();
    }
}

/// The item that copies a file's path, in the preview's and the terminal's
/// menus.
fn menu_copy_path() -> Words {
    words!(
        menu_copy_path = "Copy path",
        note = "An item of a menu: copy where the file is, as text."
    )
}

pub fn render(shell: &Shell, window: &mut Window, cx: &mut Context<Shell>) -> Option<AnyElement> {
    let menu = shell.menu.as_ref()?;
    // This frame shows the rows as they are, once it is shown: then Enter
    // acts on them again. gpui draws a window that changed before it hands
    // it a key (`Window::dispatch_key_event`), a frame shown only at the
    // next one, which runs what waits for it (`on_next_frame`) just before
    // it shows it; Enter on the item a refill gave the row, before then,
    // would act on what no one saw.
    if menu.unseen.get() {
        let unseen = std::rc::Rc::clone(&menu.unseen);
        window.on_next_frame(move |_, _| unseen.set(false));
    }
    let theme = cx.global::<Theme>().clone();
    // A menu to assistive technology, its highlighted row said as focused
    // while the menu keeps the keyboard.
    let panel = div()
        .id("context-menu")
        .role(gpui::Role::Menu)
        .aria_label(
            words!(
                menu_name = "Context menu",
                note = "What a screen reader calls a menu opened on a file, a place or a tab."
            )
            .say(),
        )
        .min_w(sized(220.))
        .p_1()
        .flex()
        .flex_col()
        .min_h_0()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface)
        .shadow_md()
        .occlude()
        .track_focus(&menu.focus)
        .key_context(crate::keymap::MENU)
        // A press on the submenu beside it is no press outside the menu.
        .on_mouse_down_out(
            cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                let Some(menu) = this.menu.as_ref() else {
                    return;
                };
                if menu.in_sub(event.position) {
                    return;
                }
                // A field's menu gives the keyboard back to the field, and
                // the press does nothing else: what it lands on would take
                // the keyboard in this frame, and the field would never be
                // told it was left (`TextInput::on_left`).
                let field = menu.field;
                this.close_context_menu(window, cx);
                if field {
                    cx.stop_propagation();
                    window.prevent_default();
                }
            }),
        );
    // The rows scroll inside the panel's padding, so the first and the
    // last brought into view keep it.
    let mut rows = div()
        .id("context-menu-rows")
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&menu.scroll);
    let mut above: Option<Row> = None;
    for (i, (row, separated)) in menu.drawn().into_iter().enumerate() {
        if separated {
            rows = rows.child(separator(&theme));
        }
        let at = Spot {
            row: i,
            sub: false,
            highlighted: menu.highlighted == Some(i),
        };
        let says = above
            .replace(row.clone())
            .filter(|_| says_above(&row, separated))
            .and_then(|above| said_of(menu, &above, i - 1));
        rows = rows.child(row_element(shell, menu, row, at, says, &theme, cx));
    }
    let panel = panel.child(rows).into_any_element();
    let priority = if menu.field { FIELD_MENU } else { MENU };
    let panel = if let Some(anchor) = &menu.keyboard {
        let anchors = [anchor.row.clone(), anchor.area.clone()];
        if anchor.host.above() {
            PopoverAnchor::popup_first_above(&anchors, priority, panel)
        } else {
            PopoverAnchor::popup_first(&anchors, priority, panel)
        }
    } else {
        PopoverAnchor::popup_at(menu.position, priority, panel)
    };
    let Some(name) = menu.open.clone() else {
        return Some(panel);
    };
    let sub = sub_panel(shell, menu, &name, &theme, cx);
    // Above the menu's own panel, beside the row that opens it.
    Some(
        div()
            .absolute()
            .size_0()
            .child(panel)
            .child(menu.sub_row.popup_beside(3, SUB_INSET, sub))
            .into_any_element(),
    )
}

/// How far a submenu's first row stands from its panel's edge: the
/// panel's padding and border. Its row stands level with the row that
/// opened it, and its panel meets the menu's.
pub(crate) const SUB_INSET: Pixels = px(5.);

/// The open submenu `name`'s panel: a menu of its own to assistive
/// technology, named by its row; the keyboard stays with the menu
/// (`menu_command`), its row said as focused.
fn sub_panel(
    shell: &Shell,
    menu: &MenuState,
    name: &str,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let mut rows = div()
        .id("context-submenu-rows")
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&menu.sub_scroll);
    for (i, (row, separated)) in menu.sub_drawn().into_iter().enumerate() {
        if separated {
            rows = rows.child(separator(theme));
        }
        let at = Spot {
            row: i,
            sub: true,
            highlighted: menu.sub_highlighted == Some(i),
        };
        rows = rows.child(row_element(shell, menu, row, at, None, theme, cx));
    }
    div()
        .id("context-submenu")
        .role(gpui::Role::Menu)
        // Named as its row says it: `name` is the submenu's id (ADR-139, 8).
        .aria_label(submenu_title(&menu.items, name))
        .relative()
        .min_w(sized(180.))
        .p_1()
        .flex()
        .flex_col()
        .min_h_0()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.surface)
        .shadow_md()
        .occlude()
        // The pointer reaching it keeps it open (`rest_on`).
        .on_mouse_move(cx.listener(|this, _, _, _| {
            if let Some(menu) = this.menu.as_mut() {
                menu.rest = None;
            }
        }))
        .child(rows)
        .child(menu.sub_area.marker())
        .into_any_element()
}

/// A line between groups of rows.
fn separator(theme: &Theme) -> gpui::Div {
    div().flex_none().my_1().h(px(1.)).bg(theme.border)
}

/// Where a row is drawn: its index among the menu's rows or the open
/// submenu's, and whether the keyboard or the pointer is on it.
#[derive(Clone, Copy)]
struct Spot {
    row: usize,
    sub: bool,
    highlighted: bool,
}

/// Whether `row`, under a row of tags, says what pressing the one pointed
/// at does (`said_of`): a submenu's, in its group (`separated`: not).
/// Where none does, the dots have a tooltip.
fn says_above(row: &Row, separated: bool) -> bool {
    !separated && matches!(row, Row::Parent(_))
}

/// What pressing the tag of `row`, the menu's row `at`, that the pointer or
/// the keys are on does, as the row under it says it; nothing while neither
/// is on one.
fn said_of(menu: &MenuState, row: &Row, at: usize) -> Option<String> {
    let Row::Choice(first) = row else {
        return None;
    };
    let keys_on = menu.cursor.filter(|_| menu.highlighted == Some(at));
    let v = menu.lit.or(keys_on)?;
    (is_tag(&menu.items, *first) && values_of(&menu.items, *first).contains(&v))
        .then(|| press_said(&menu.items[v]))
}

/// What pressing a tag of a row does.
fn press_said(item: &MenuItem) -> String {
    let tag = skwir_core::words::Named(item.title.clone());
    if item.is_on() {
        words!(
            menu_tag_remove = "Remove Tag { $tag }",
            tag = tag,
            note = "What pressing a tag's dot in the files' menu does, said while it is pointed at: every selected file has the tag."
        )
    } else {
        words!(
            menu_tag_add = "Add Tag { $tag }",
            tag = tag,
            note = "What pressing a tag's dot in the files' menu does, said while it is pointed at."
        )
    }
    .say()
}

/// One row of the menu or of its open submenu: an item, or a submenu's
/// row, which opens it beside itself. `says`: what is said in its title's
/// place for now, in the room the title has (`said_of`), so the menu keeps
/// its size; to assistive technology the row stays what it is.
fn row_element(
    shell: &Shell,
    menu: &MenuState,
    row: Row,
    at: Spot,
    says: Option<String>,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    // Drawn in the selection's ink while the row is lit (`Chosen`).
    let muted = theme.text_muted;
    let (title, icon, keys) = match &row {
        Row::Item(index) => {
            let item = &menu.items[*index];
            let keys = menu
                .keys
                .get(*index)
                .cloned()
                .flatten()
                .or_else(|| shell.keys_here(&item.command.name, &item.command.args));
            let title = if &*item.command.name == PROPERTIES {
                properties_title(shell).say()
            } else {
                item.title.say()
            };
            // A check or a value: its state in the icon's place.
            let icon = match item.checked {
                Some(Check::On) => Some("check".to_owned()),
                Some(Check::Partly) => Some("minus".to_owned()),
                Some(Check::Unknown) => Some("more".to_owned()),
                Some(Check::Off) => None,
                None => item.icon.clone(),
            };
            (title, icon, keys)
        }
        // A submenu's row: its own icon, else that of its first item
        // that has one drawn.
        Row::Parent(name) => {
            let mut own: Vec<&MenuItem> = menu
                .items
                .iter()
                .filter(|item| item.submenu_id() == Some(name))
                .collect();
            own.sort_by_key(|item| item.order);
            let drawn = |icon: &String| shell.named_icons.contains_key(icon);
            let icon = own
                .iter()
                .find_map(|item| item.submenu.as_ref()?.icon.clone().filter(drawn))
                .or_else(|| own.iter().find_map(|item| item.icon.clone().filter(drawn)));
            (submenu_title(&menu.items, name), icon, None)
        }
        Row::Choice(first) => return choice_element(shell, menu, *first, at, theme, cx),
    };
    // A tag's item: its title drawn as the tag's chip, as views draw it.
    let chip = match &row {
        Row::Item(index) => {
            let item = &menu.items[*index];
            item.color
                .as_deref()
                .filter(|_| item.choice.is_none())
                .and_then(palette_index)
        }
        _ => None,
    };
    let open = matches!(&row, Row::Parent(name) if menu.open.as_ref() == Some(name));
    let is_parent = matches!(row, Row::Parent(_));
    let chosen = match &row {
        Row::Parent(name) => chosen_in(&menu.items, name),
        _ => None,
    };
    let state = match &row {
        Row::Item(index) => menu.items[*index]
            .checked
            .map(|check| (check, menu.items[*index].choice.is_some())),
        _ => None,
    };
    // The row the submenu opens from stays highlighted while it is open.
    let lit = at.highlighted || open;
    // A check or a value's mark is Skwir's own; an item's, as it names it.
    let icon = icon.and_then(|name| match shell.named_icons.get(&name) {
        Some(named) => Some(named.clone()),
        None => bundled(&name).then_some(crate::icons::Named::Own(name)),
    });
    let Spot { row: i, sub, .. } = at;
    // What a click on it acts on: what it is as drawn (`on_click`).
    let drawn = row_key(&menu.items, &row);
    div()
        .id((if sub { "submenu" } else { "menu" }, i))
        .role(match state {
            Some((_, true)) => gpui::Role::MenuItemRadio,
            Some((_, false)) => gpui::Role::MenuItemCheckBox,
            None => gpui::Role::MenuItem,
        })
        .when(shell.a11y, |d| {
            d.aria_label(title.clone())
                .when_some(keys.clone(), StatefulInteractiveElement::aria_keyshortcuts)
                .when(is_parent, |d| d.aria_expanded(open))
                .when_some(state, |d, (check, _)| toggled(d, check))
        })
        // Said as focused while the menu keeps the keyboard: a row of the
        // menu while the keyboard is in its rows; one of the submenu,
        // which is beside the menu, not under it, once it is there.
        .when(
            at.highlighted && !sub && menu.sub_highlighted.is_none(),
            StatefulInteractiveElement::aria_active_descendant,
        )
        .when(at.highlighted && sub, |d| {
            d.aria_active_descendant_for(&menu.focus)
        })
        .relative()
        .h(sized(crate::toolbar::MENU_ROW))
        // One line, all it holds (a row of fixed height).
        .whitespace_nowrap()
        .flex_none()
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded_md()
        .cursor_pointer()
        .when(lit, |d| d.chosen(theme))
        .when(open, |d| d.child(menu.sub_row.marker()))
        .on_mouse_move(cx.listener({
            let row = row.clone();
            move |this, _, window, cx| {
                let Some(menu) = this.menu.as_mut() else {
                    return;
                };
                if sub {
                    if menu.sub_highlighted != Some(i) {
                        menu.sub_highlighted = Some(i);
                        cx.notify();
                    }
                    return;
                }
                if menu.highlighted != Some(i) || menu.sub_highlighted.is_some() {
                    menu.highlighted = Some(i);
                    menu.sub_highlighted = None;
                    rest_on(this, &row, window, cx);
                    cx.notify();
                }
            }
        }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _, window, cx| {
            let Some(menu) = this.menu.as_ref() else {
                return;
            };
            // A click in the frame after a refill (`refill_with`) acts only
            // where its row is still the item this frame drew.
            if row_key(&menu.items, &row) != drawn {
                return;
            }
            if let Row::Item(index) = &row
                && let Some(command) = menu.items.get(*index).map(|item| item.command.clone())
            {
                this.note_pointer_use(&command.name, &command.args, cx);
            }
            this.menu_activate(&row, window, cx);
        }))
        // An icon column, empty where an item has none, keeps titles aligned.
        .child(div().size(px(16.)).flex_none().children(
            icon.map(|named| named.element(16., muted, crate::icons::Ink::beside(theme, lit))),
        ))
        .child(match chip {
            Some(color) => div()
                .flex_1()
                .flex()
                .child(crate::tags::chip_in_full(&title, color, theme)),
            None => match says {
                Some(says) => div()
                    .flex_1()
                    .relative()
                    .child(div().invisible().child(title))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .child(div().min_w_0().text_ellipsis_middle().child(says)),
                    ),
                None => div().flex_1().child(title),
            },
        })
        .children(keys.map(|keys| {
            div()
                .flex_none()
                .pad_start(crate::sides::step(6.))
                .text_small()
                .text_color(muted)
                .child(crate::sides::shortcut(keys))
        }))
        .children(chosen.map(|value| {
            div()
                .flex_none()
                .pad_start(crate::sides::step(6.))
                .text_color(muted)
                .child(value)
        }))
        .when(is_parent, |d| {
            d.child(
                crate::sides::symbol("chevron-right")
                    .size(px(13.))
                    .text_color(muted),
            )
        })
        .into_any_element()
}

/// A check's state to assistive technology. One not known is not said to be
/// off.
fn toggled(d: gpui::Stateful<gpui::Div>, check: Check) -> gpui::Stateful<gpui::Div> {
    d.when_some(
        match check {
            Check::On => Some(gpui::Toggled::True),
            Check::Off => Some(gpui::Toggled::False),
            Check::Partly => Some(gpui::Toggled::Mixed),
            Check::Unknown => None,
        },
        StatefulInteractiveElement::aria_toggled,
    )
    .when(check == Check::Unknown, |d| {
        d.aria_description(
            words!(
                menu_check_unknown = "Not known yet",
                note = "What a screen reader says of a tag in the files' menu while the files' tags are not all read: whether they have it."
            )
            .say(),
        )
    })
}

/// One value of a choice drawn as a row, pressed to choose it. `said`:
/// the keyboard is on its row and it is the value chosen, said as focused
/// (beside the menu when the row is in its submenu: `Some(true)`).
fn choice_value(
    shell: &Shell,
    menu: &MenuState,
    v: usize,
    id: &'static str,
    said: Option<bool>,
    cx: &mut Context<Shell>,
) -> gpui::Stateful<gpui::Div> {
    let item = &menu.items[v];
    let title: gpui::SharedString = item.title.say().into();
    let tag = is_tag(&menu.items, v);
    // A tag's says what pressing it does, where no row does (`says_above`).
    let tip = if tag {
        (!said_under(menu, v)).then(|| press_said(item).into())
    } else {
        Some(title.clone())
    };
    // What a click on it chooses: the value drawn (`on_click`).
    let drawn = item_key(item);
    div()
        .id((id, v))
        .role(if tag {
            gpui::Role::MenuItemCheckBox
        } else {
            gpui::Role::MenuItemRadio
        })
        .when(shell.a11y, |d| {
            let state = match item.checked {
                Some(check) if tag => check,
                _ if item.is_on() => Check::On,
                _ => Check::Off,
            };
            toggled(d.aria_label(title.clone()), state)
        })
        .when(
            said == Some(false),
            StatefulInteractiveElement::aria_active_descendant,
        )
        .when(said == Some(true), |d| {
            d.aria_active_descendant_for(&menu.focus)
        })
        .flex_none()
        .cursor_pointer()
        .when_some(tip, |d, tip: gpui::SharedString| {
            d.tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _, window, cx| {
            // A click in the frame after a refill chooses only where its
            // value is still the one this frame drew.
            let Some(command) = this
                .menu
                .as_ref()
                .and_then(|menu| menu.items.get(v))
                .filter(|item| item_key(item) == drawn)
                .map(|item| item.command.clone())
            else {
                return;
            };
            this.note_pointer_use(&command.name, &command.args, cx);
            this.choose(v, window, cx);
        }))
}

/// Whether the row under the one `items[v]` is in says what pressing it
/// does (`says_above`).
fn said_under(menu: &MenuState, v: usize) -> bool {
    let Some(first) = values_of(&menu.items, v).first().copied() else {
        return false;
    };
    menu.drawn()
        .windows(2)
        .any(|two| two[0].0 == Row::Choice(first) && says_above(&two[1].0, two[1].1))
}

/// The tags of a row (`ChoiceLook::Tags`), each a dot in its color with the
/// letters that tell it from the others (`marks`), or, where the files
/// selected all have it, a check, where some do, a dash; an outline of its
/// color where it is not known. So each is told by more than its color, and
/// the row under it says the whole. A dot is as wide as its letters whatever
/// it shows, so none moves as one is pressed.
fn tag_dots(
    menu: &MenuState,
    values: &[usize],
    ring: impl Fn(usize) -> bool,
    dot: impl Fn(usize, &mut Context<Shell>) -> gpui::Stateful<gpui::Div>,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let first = values.first().copied().unwrap_or_default();
    let names: Vec<String> = values
        .iter()
        .map(|&v| {
            let tag = menu.items[v].title.as_tag();
            tag.map_or_else(String::new, |tag| tag_labels::drawn(tag).name)
        })
        .collect();
    div()
        .id(("tags", first))
        .flex()
        .items_center()
        .gap(sized(5.))
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            if !*hovered && let Some(menu) = this.menu.as_mut() {
                menu.lit = None;
                cx.notify();
            }
        }))
        .children(values.iter().zip(marks(&names)).map(|(&v, letters)| {
            let item = &menu.items[v];
            let color = item.color.as_deref().and_then(palette_index).unwrap_or(0);
            let known = item.checked != Some(Check::Unknown);
            let ink = if known {
                theme.on_tag(color)
            } else {
                theme.text
            };
            let mark = match item.checked {
                Some(Check::On) => Some("toolbar/check.svg"),
                Some(Check::Partly) => Some("toolbar/minus.svg"),
                _ => None,
            };
            dot(v, cx)
                .relative()
                .h(sized(18.))
                .min_w(sized(18.))
                .px(sized(3.))
                .flex()
                .items_center()
                .justify_center()
                .whitespace_nowrap()
                .rounded_full()
                .map(|d| {
                    if known {
                        d.bg(theme.tag(color))
                    } else {
                        d.border_1().border_dashed().border_color(theme.tag(color))
                    }
                })
                .when(ring(v), |d| d.border_2().border_color(theme.text))
                .when(!ring(v) && menu.lit == Some(v), |d| {
                    d.border_2().border_color(theme.text_muted)
                })
                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                    if let Some(menu) = this.menu.as_mut()
                        && (menu.lit != Some(v) || menu.cursor.is_some())
                    {
                        menu.lit = Some(v);
                        menu.cursor = None;
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .text_small()
                        .text_color(ink)
                        .when(mark.is_some(), gpui::Styled::invisible)
                        .child(letters),
                )
                .when_some(mark, |d, mark| {
                    d.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(gpui::svg().path(mark).size(sized(12.)).text_color(ink)),
                    )
                })
        }))
        .into_any_element()
}

/// What tells each of `names`, a row's tags as they are drawn, in the room
/// of a dot: its first letter, and, where others there begin with it, the
/// first of its other letters that tells it from them ("Ge" and "Ga" of
/// Green and Gray, "Ve" and "Vi" of Verde and Viola). Two that no pair
/// tells keep the same.
fn marks(names: &[String]) -> Vec<String> {
    use unicode_segmentation::UnicodeSegmentation;
    let letters: Vec<Vec<String>> = names
        .iter()
        .map(|name| {
            name.graphemes(true)
                .filter(|letter| letter.chars().any(char::is_alphanumeric))
                .map(str::to_lowercase)
                .collect()
        })
        .collect();
    let mut marks: Vec<String> = Vec::with_capacity(names.len());
    // Ten at most.
    for (i, own) in letters.iter().enumerate() {
        let Some(first) = own.first() else {
            marks.push(String::new());
            continue;
        };
        let alike: Vec<&Vec<String>> = letters
            .iter()
            .enumerate()
            .filter(|(j, other)| *j != i && other.first() == Some(first))
            .map(|(_, other)| other)
            .collect();
        let initial = first.to_uppercase();
        let mark = |letter: &String| format!("{initial}{letter}");
        let free = |letter: &&String| !marks.contains(&mark(letter));
        let second = if alike.is_empty() {
            None
        } else {
            own.iter()
                .enumerate()
                .skip(1)
                .filter(|(at, letter)| alike.iter().all(|other| other.get(*at) != Some(*letter)))
                .map(|(_, letter)| letter)
                .find(free)
                .or_else(|| own.iter().skip(1).find(free))
        };
        let mark = second.map_or(initial.clone(), mark);
        marks.push(mark);
    }
    marks
}

/// A choice drawn as one row (`as_row`): its name, then its values, each
/// pressed to choose it (`Shell::choose`). To assistive technology a
/// group of radio items, the one chosen said as focused while the
/// keyboard is on the row.
fn choice_element(
    shell: &Shell,
    menu: &MenuState,
    first: usize,
    at: Spot,
    theme: &Theme,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let values = values_of(&menu.items, first);
    let Some(choice) = menu.items[first].choice.clone() else {
        return div().into_any_element();
    };
    let Spot { row: i, sub, .. } = at;
    let said = said_value(&menu.items, first);
    // Where the keys are on the row: a ring, said as focused.
    let tags = choice.look == ChoiceLook::Tags;
    let keys_on = menu
        .cursor
        .or(menu.lit.filter(|_| tags))
        .filter(|v| values.contains(v))
        .unwrap_or(said);
    let claims = at.highlighted && (sub || menu.sub_highlighted.is_none());
    let said_here = |v: usize| claims && v == keys_on;
    let ring = |v: usize| {
        at.highlighted
            && if tags {
                menu.cursor == Some(v)
            } else {
                v == keys_on
            }
    };
    let value = |v: usize, id: &'static str, cx: &mut Context<Shell>| {
        choice_value(shell, menu, v, id, said_here(v).then_some(sub), cx)
    };
    let shown = match choice.look {
        ChoiceLook::Icons => div()
            .flex()
            .gap(sized(2.))
            .p(sized(2.))
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg)
            .children(values.iter().map(|&v| {
                let on = menu.items[v].is_on();
                let icon = menu.items[v].icon.clone().unwrap_or_default();
                value(v, "choice", cx)
                    .h(sized(20.))
                    .min_w(sized(26.))
                    .px(sized(5.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_sm()
                    .border_1()
                    .border_color(if ring(v) {
                        theme.accent
                    } else {
                        gpui::transparent_black()
                    })
                    .when(on, |d| d.bg(theme.term))
                    .when(!on, |d| d.hover(|s| s.bg(theme.hover)))
                    .child(crate::sides::symbol(&icon).size(px(15.)).text_color(if on {
                        theme.accent_text
                    } else {
                        theme.text_muted
                    }))
            }))
            .into_any_element(),
        ChoiceLook::Colors => div()
            .flex()
            .items_center()
            .gap(sized(5.))
            .children(values.iter().map(|&v| {
                let item = &menu.items[v];
                let on = item.is_on();
                let color = item.color.as_deref().and_then(palette_index);
                // A color found otherwise (from a tag's name) is a dashed
                // ring. The one chosen holds a check; the keys' ring is in
                // the text's color, which every swatch shows.
                value(v, "swatch", cx)
                    .size(px(18.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .map(|d| match color {
                        Some(index) => d.bg(theme.tag(index)),
                        None => d.border_1().border_dashed().border_color(theme.text_muted),
                    })
                    .when(ring(v), |d| d.border_2().border_color(theme.text))
                    .when(!ring(v), |d| {
                        d.hover(|s| s.border_2().border_color(theme.text_muted))
                    })
                    .when(on, |d| {
                        d.child(
                            gpui::svg()
                                .path("toolbar/check.svg")
                                .size(px(11.))
                                .text_color(color.map_or(theme.text, |index| theme.on_tag(index))),
                        )
                    })
            }))
            .into_any_element(),
        ChoiceLook::Tags => tag_dots(
            menu,
            &values,
            ring,
            |v, cx| value(v, "tag-dot", cx),
            theme,
            cx,
        ),
        ChoiceLook::Stars => {
            // Drawn from one star to the most: the values from the first
            // but none (the last), backwards.
            let stars: Vec<usize> = values.iter().rev().skip(1).copied().collect();
            let lit_to = menu
                .lit
                .filter(|v| values.contains(v))
                .or(Some(said).filter(|&v| menu.items[v].is_on()))
                .and_then(|v| stars.iter().position(|&s| s == v));
            div()
                .id(("stars", first))
                .flex()
                .items_center()
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    if !*hovered && let Some(menu) = this.menu.as_mut() {
                        menu.lit = None;
                        cx.notify();
                    }
                }))
                .children(stars.iter().enumerate().map(|(rank, &v)| {
                    let full = lit_to.is_some_and(|to| rank <= to);
                    value(v, "star", cx)
                        .p(px(1.))
                        .rounded_sm()
                        .border_1()
                        .border_color(if ring(v) {
                            theme.accent
                        } else {
                            gpui::transparent_black()
                        })
                        .on_mouse_move(cx.listener(move |this, _, _, cx| {
                            if let Some(menu) = this.menu.as_mut()
                                && menu.lit != Some(v)
                            {
                                menu.lit = Some(v);
                                cx.notify();
                            }
                        }))
                        .child(
                            gpui::svg()
                                .path(if full {
                                    "toolbar/star-filled.svg"
                                } else {
                                    "toolbar/star.svg"
                                })
                                .size(px(15.))
                                .text_color(if full { theme.rating } else { theme.text_muted }),
                        )
                }))
                .into_any_element()
        }
    };
    div()
        .id((if sub { "subchoice" } else { "choice-row" }, i))
        .role(if tags {
            gpui::Role::Group
        } else {
            gpui::Role::RadioGroup
        })
        .when(shell.a11y, |d| d.aria_label(choice.name.say()))
        .relative()
        .h(sized(crate::toolbar::MENU_ROW + 4.))
        // One line, all it holds (a row of fixed height).
        .whitespace_nowrap()
        .flex_none()
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .rounded_md()
        // Of tags, the dot is what is pressed, not the row.
        .when(at.highlighted && !tags, |d| d.bg(theme.hover))
        .on_mouse_move(cx.listener({
            let row = Row::Choice(first);
            move |this, _, window, cx| {
                let Some(menu) = this.menu.as_mut() else {
                    return;
                };
                if sub {
                    if menu.sub_highlighted != Some(i) {
                        menu.sub_highlighted = Some(i);
                        cx.notify();
                    }
                    return;
                }
                if menu.highlighted != Some(i) || menu.sub_highlighted.is_some() {
                    menu.highlighted = Some(i);
                    menu.sub_highlighted = None;
                    if tags {
                        menu.cursor = None;
                    }
                    rest_on(this, &row, window, cx);
                    cx.notify();
                }
            }
        }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().size(px(16.)).flex_none())
        // The row under the tags has their name.
        .when(!tags, |d| {
            d.child(
                div()
                    .flex_1()
                    .pad_end(crate::sides::step(4.))
                    .child(choice.name.say()),
            )
        })
        .child(shown)
        .into_any_element()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashSet;

    use skwir_core::words::Words;

    use skwir_core::command::Invocation;
    use skwir_core::registry::{MenuItem, MenuSource};

    use super::{Row, SelectionCtx, SelectionTypes, rows_of};

    /// `when` without types: nothing is known of the selection's.
    fn when_holds(when: Option<&str>, ctx: SelectionCtx) -> bool {
        super::when_holds(when, ctx, &SelectionTypes::default())
    }

    #[cfg(target_os = "linux")]
    fn types(entries: &[(&str, bool)]) -> SelectionTypes {
        let typed: Vec<skwir_core::Typed> = entries
            .iter()
            .map(|(name, dir)| {
                if *dir {
                    skwir_core::Typed::Inode("inode/directory")
                } else {
                    skwir_core::Typed::Name((*name).into())
                }
            })
            .collect();
        SelectionTypes::of(&typed)
    }

    #[test]
    fn a_row_keeps_its_place_as_the_menu_fills_in() {
        let at = |title: &str, name: &str, order| MenuItem {
            command: Invocation::new(name),
            order,
            ..item(title, None)
        };
        let before = vec![at("Open", "open", 0), at("Copy", "copy", 120)];
        let mut after = vec![
            at("Open With Viewer", "open_with", 0),
            at("Copy", "copy", 120),
        ];
        after.push(MenuItem {
            command: Invocation::new("open_with_other"),
            order: 1,
            ..item("Other", Some("Open With"))
        });
        after.sort_by_key(|item| item.order);
        let (rows_before, rows_after) = (rows_of(&before), rows_of(&after));
        let key = |items: &[MenuItem], rows: &[Row], i: usize| super::row_key(items, &rows[i]);
        assert_eq!(
            super::kept_row(
                &after,
                &rows_after,
                1,
                key(&before, &rows_before, 1).as_ref()
            ),
            (2, true),
            "Copy, found below the submenu's new row"
        );
        assert_eq!(
            super::kept_row(
                &after,
                &rows_after,
                0,
                key(&before, &rows_before, 0).as_ref()
            ),
            (0, false),
            "Open, now the default application's, where it was"
        );
    }

    #[test]
    fn a_source_answering_takes_the_place_of_what_it_replaces() {
        let at = |title: &str, name: &str, order| MenuItem {
            command: Invocation::new(name),
            order,
            ..item(title, None)
        };
        let statics = vec![
            at("Open", "open", 0),
            at("Open With…", "choose", 1),
            at("Copy", "copy", 120),
        ];
        let source = MenuSource::new(
            "context",
            None,
            Invocation::new("source"),
            vec![Invocation::new("open"), Invocation::new("choose")],
        );
        let titles = |items: Vec<MenuItem>| -> Vec<String> {
            items.into_iter().map(|m| m.title.english()).collect()
        };
        let answer = vec![
            at("Open With Viewer", "open_with", 0),
            at("Other…", "choose", 1),
        ];
        assert_eq!(
            titles(super::merge(
                statics.clone(),
                vec![(source.clone(), answer)]
            )),
            ["Open With Viewer", "Other…", "Copy"]
        );
        assert_eq!(
            titles(super::merge(statics, vec![(source, Vec::new())])),
            ["Open", "Open With…", "Copy"],
            "no answer: the registered items stay"
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn types_say_what_every_or_some_selected_entry_is() {
        let holds = |when: &str, entries: &[(&str, bool)]| {
            let ctx = ctx(entries.len(), false, false);
            super::when_holds(Some(when), ctx, &types(entries))
        };
        let photos = [("a.jpg", false), ("b.PNG", false)];
        assert!(holds("kind:image", &photos));
        assert!(holds("kind:pictures", &photos), "a kind's synonym");
        assert!(holds("has:image/*", &photos));
        assert!(holds("has:image/png", &photos));
        assert!(!holds("kind:image/png", &photos));
        assert!(!holds("kind:video", &photos));
        // A list: every entry one of its types.
        assert!(holds("kind:image/jpeg,image/png", &photos));
        assert!(holds("kind:application/pdf,image/jpeg,image/png", &photos));
        let with_pdf = [("a.jpg", false), ("report.pdf", false)];
        assert!(holds("kind:application/pdf,image/jpeg", &with_pdf));
        assert!(!holds("kind:application/pdf,image/png", &with_pdf));
        assert!(holds("has:video,application/pdf", &with_pdf));
        let with_track = [("a.jpg", false), ("walk.GPX", false)];
        assert!(!holds("kind:image", &with_track));
        assert!(holds("has:image has:.gpx", &with_track));
        assert!(holds("has:image has:.fit|has:.gpx", &with_track));
        assert!(!holds("has:image has:.fit", &with_track));
        // Code is text through its parents; a folder is of no file type.
        assert!(holds(
            "kind:text",
            &[("main.rs", false), ("notes.txt", false)]
        ));
        assert!(holds("has:text/plain", &[("main.rs", false)]));
        assert!(holds("kind:folder", &[("src", true)]));
        assert!(!holds("has:image", &[("x.png", true)]));
        assert!(!holds("has:.png", &[("x.png", true)]));
        // A type by any of its names: a disc image's old one, whichever
        // the database calls canonical.
        let disc = [("disc.iso", false)];
        assert!(holds("kind:application/x-cd-image", &disc));
        assert!(holds("kind:application/x-iso9660-image", &disc));
        // A name that says nothing is of no kind.
        let unknown = [("a.jpg", false), ("blob.zzq9", false)];
        assert!(!holds("kind:image", &unknown));
        assert!(holds("has:image", &unknown));
        // Nothing selected: nothing holds.
        assert!(!holds("kind:image", &[]));
        assert!(!holds("has:image", &[]));
        assert!(!holds("kind:bogus", &photos));
    }
    /// An item joining a submenu by its id alone is said by the words an
    /// item naming it has, and stands in the menu itself where none does;
    /// the menu's submenus are listed once each, but the asking list's.
    #[test]
    fn a_submenu_joined_takes_the_menu_s_words_or_stands_alone() {
        use skwir_core::registry::Submenu;
        let at = |title: &str, order: i32, command: &str| {
            MenuItem::new(
                "context",
                Words::as_written(title.to_owned()),
                "",
                order,
                Invocation::new(command),
            )
        };
        let open_with = Submenu::new("open_with", Words::as_written("Open With".to_owned()));
        let items = vec![
            at("Editor", 5, "open_with").submenu(open_with.clone()),
            at("Mine", 60, "custom_actions.run").submenu(Submenu::joining("open_with")),
            at("Gone", 61, "custom_actions.run").submenu(Submenu::joining("nowhere")),
            at("Other", 8, "open_with.choose").submenu(open_with),
            at("Yours", 70, "custom_actions.run").submenu(Submenu::new(
                "custom_actions.0001",
                Words::as_written("Media".to_owned()),
            )),
        ];
        let merged = super::merge(items.clone(), Vec::new());
        let of = |title: &str| {
            merged
                .iter()
                .find(|item| item.title.say() == title)
                .and_then(|item| item.submenu.as_ref())
                .map(|submenu| (submenu.id.to_string(), submenu.title.say()))
        };
        assert_eq!(of("Mine"), Some(("open_with".into(), "Open With".into())));
        assert_eq!(of("Gone"), None, "in the menu itself");
        let listed: Vec<String> = super::submenus(&items, "custom_actions")
            .into_iter()
            .map(|(id, title)| format!("{id} {}", title.say()))
            .collect();
        assert_eq!(listed, ["open_with Open With"]);
    }

    /// A group of the menu is named by its first rows in a folder's menus
    /// (a file's, a folder's, its background's): a submenu once, by its
    /// title, a choice by its name; neither what those menus leave out nor
    /// the asking list's own items.
    #[test]
    fn a_group_is_named_by_its_first_rows_for_a_file() {
        use skwir_core::registry::Submenu;
        let at = |title: &str, order: i32, command: &str| {
            MenuItem::new(
                "context",
                Words::as_written(title.to_owned()),
                "",
                order,
                Invocation::new(command),
            )
        };
        let with = |title: &str| Submenu::new("open_with", Words::as_written(title.to_owned()));
        let items = vec![
            at("Open in New Tab", 5, "ui.open_tab").when("dir"),
            at("Open", 0, "ui.open"),
            at("Editor", 10, "open_with.run").submenu(with("Open With")),
            at("Viewer", 11, "open_with.run").submenu(with("Open With")),
            at("Open Terminal Here", 20, "shell.terminal"),
            at("Mine", 60, "custom_actions.run"),
            at("Copy", 100, "ui.copy"),
            at("Restore", 110, "trash.restore").when("restores"),
            at("New Folder", 300, "mkdir").when("empty folder"),
            at("Extract Here", 310, "archives.extract").when("kind:application/zip"),
            at("Compress", 320, "archives.compress").when("selection"),
            at("Usage view", 430, "usage.show").when("empty folder"),
            MenuItem {
                choice: Some(skwir_core::registry::Choice {
                    id: "tags.rating".into(),
                    name: Words::as_written("Rating".to_owned()),
                    look: skwir_core::registry::ChoiceLook::default(),
                }),
                ..at("5 stars", 510, "tags.rate")
            },
            MenuItem {
                choice: Some(skwir_core::registry::Choice {
                    id: "tags.rating".into(),
                    name: Words::as_written("Rating".to_owned()),
                    look: skwir_core::registry::ChoiceLook::default(),
                }),
                ..at("4 stars", 511, "tags.rate")
            },
            at("Tags", 520, "tags.edit").when("selection"),
            MenuItem {
                menu: "main".into(),
                ..at("Elsewhere", 0, "ui.other")
            },
        ];
        let said = |group: i32| -> Vec<String> {
            super::group_examples(&items, "custom_actions")
                .get(&group)
                .map(|titles| titles.iter().map(Words::say).collect())
                .unwrap_or_default()
        };
        assert_eq!(said(0), ["Open", "Open With"]);
        assert_eq!(said(1), ["Copy"]);
        assert_eq!(said(3), ["Compress", "New Folder"]);
        assert_eq!(said(4), ["Usage view"]);
        assert_eq!(said(5), ["Rating", "Tags"]);
        assert!(said(2).is_empty());
    }

    fn item(title: &str, submenu: Option<&str>) -> MenuItem {
        MenuItem {
            menu: "context".into(),
            title: Words::as_written(title.to_owned()),
            command: Invocation::new("noop"),
            when: None,
            order: 0,
            icon: None,
            submenu: submenu.map(|name| {
                skwir_core::registry::Submenu::new(
                    name.to_owned(),
                    Words::as_written(name.to_owned()),
                )
            }),
            checked: None,
            choice: None,
            color: None,
            same: None,
        }
    }

    #[test]
    fn a_submenus_items_wait_beside_its_row() {
        let items = [
            item("Open", None),
            item("Compress…", Some("More")),
            item("Rename", None),
            item("Run Command…", Some("More")),
            MenuItem {
                order: super::LAST,
                ..item("Properties", None)
            },
        ];
        assert_eq!(
            rows_of(&items),
            [
                Row::Item(0),
                Row::Parent("More".into()),
                Row::Item(2),
                Row::Item(4)
            ],
            "a submenu's row stands where its first item is"
        );
        assert_eq!(
            super::sub_rows_of(&items, "More"),
            [Row::Item(1), Row::Item(3)]
        );
        assert!(super::sub_rows_of(&items, "Notes").is_empty());
    }

    #[test]
    fn a_choice_is_one_row_where_its_values_allow_it() {
        use skwir_core::registry::ChoiceLook::{Icons, Stars};
        let value = |title: &str, icon: Option<&str>, look, chosen, submenu| {
            MenuItem {
                icon: icon.map(str::to_owned),
                ..item(title, submenu)
            }
            .value_of("setting", Words::as_written("Setting"), look, chosen)
        };
        let items = [
            item("Open", None),
            value("5 stars", Some("star"), Stars, false, None),
            value("No rating", Some("minus"), Stars, true, None),
            item("Copy", None),
        ];
        assert_eq!(
            rows_of(&items),
            [Row::Item(0), Row::Choice(1), Row::Item(3)],
            "stars: one row, where its first value is"
        );
        let items = [
            value("Right", Some("check"), Icons, true, None),
            value("Bottom", Some("minus"), Icons, false, None),
        ];
        assert_eq!(rows_of(&items), [Row::Choice(0)], "icons, all bundled");
        let items = [
            value("Automatic", None, Icons, true, Some("Thumbnails")),
            value("Never", None, Icons, false, Some("Thumbnails")),
        ];
        assert_eq!(
            super::sub_rows_of(&items, "Thumbnails"),
            [Row::Item(0), Row::Item(1)],
            "values in words are rows"
        );
        assert_eq!(
            super::chosen_in(&items, "Thumbnails").as_deref(),
            Some("Automatic"),
            "a submenu of them says the one chosen on its row"
        );
        let mixed = [items[0].clone(), item("Forget", Some("Thumbnails"))];
        assert_eq!(super::chosen_in(&mixed, "Thumbnails"), None);
    }

    #[test]
    fn the_keyboards_row_is_found_among_the_separators() {
        let at = |title: &str, order, submenu| MenuItem {
            order,
            ..item(title, submenu)
        };
        let items = [
            at("Open", 0, None),
            at("Copy", 120, None),
            at("Paste", 130, None),
            at("Move to Trash", 300, None),
            at("Compress…", 400, Some("More")),
            at("Same Kind", 470, Some("Find Similar")),
            at("Properties", super::LAST, None),
        ];
        let drawn = super::drawn_of(&items, &rows_of(&items));
        let separated: Vec<bool> = drawn.iter().map(|(_, separated)| *separated).collect();
        assert_eq!(
            separated,
            [false, true, false, true, true, false, true],
            "between the hundreds, above the submenus' rows (one line for \
             them all), before the menu's end"
        );
        // Open, a line, Copy, Paste, a line, Move to Trash, a line, More,
        // Find Similar, a line, Properties.
        let children: Vec<usize> = (0..drawn.len())
            .map(|row| super::child_of(&drawn, row))
            .collect();
        assert_eq!(children, [0, 2, 3, 5, 7, 8, 10]);
        // A submenu's own rows: lines between its hundreds only.
        let rows = super::sub_rows_of(&items, "More");
        assert_eq!(super::drawn_of(&items, &rows), [(Row::Item(4), false)]);
    }

    fn ctx(count: usize, all_dirs: bool, all_files: bool) -> SelectionCtx {
        SelectionCtx {
            count,
            all_dirs,
            all_files,
            ..SelectionCtx::default()
        }
    }

    #[test]
    fn when_evaluation() {
        assert!(when_holds(None, ctx(0, true, true)));
        assert!(when_holds(Some("empty"), ctx(0, true, true)));
        assert!(!when_holds(Some("empty"), ctx(1, true, true)));
        assert!(!when_holds(Some("selection"), ctx(0, true, true)));
        assert!(when_holds(Some("selection"), ctx(2, false, true)));
        assert!(!when_holds(Some("single"), ctx(2, false, true)));
        assert!(when_holds(Some("single file"), ctx(1, false, true)));
        assert!(!when_holds(Some("single dir"), ctx(1, false, true)));
        assert!(!when_holds(Some("bogus"), ctx(1, true, true)));
        let folder = SelectionCtx {
            folder: true,
            ..ctx(0, true, true)
        };
        assert!(when_holds(Some("empty folder"), folder));
        assert!(
            !when_holds(Some("empty folder"), ctx(0, true, true)),
            "a search"
        );
        let search = SelectionCtx {
            search: true,
            ..ctx(0, true, true)
        };
        assert!(when_holds(Some("empty search"), search));
        assert!(!when_holds(Some("search"), folder));
        // Alternatives: a selection anywhere, or the folder itself.
        assert!(when_holds(Some("selection|folder"), folder));
        assert!(when_holds(Some("selection|folder"), ctx(1, false, true)));
        assert!(!when_holds(Some("selection|folder"), ctx(0, true, true)));
        assert!(!when_holds(Some("single selection|folder"), folder));
        assert!(when_holds(Some("empty"), ctx(0, true, true)));
        assert!(!when_holds(Some("empty"), ctx(1, true, true)));
        // A token after `!` holds when it does not.
        let places = SelectionCtx {
            all_places: true,
            refs: true,
            ..ctx(2, true, false)
        };
        assert!(when_holds(Some("place"), places));
        assert!(!when_holds(Some("selection !place"), places));
        assert!(when_holds(Some("selection !place"), ctx(2, true, false)));
        assert!(when_holds(Some("selection refs"), places));
        assert!(!when_holds(Some("selection !refs"), places));
        assert!(
            !when_holds(
                Some("place"),
                SelectionCtx {
                    all_places: true,
                    ..ctx(0, true, true)
                }
            ),
            "nothing selected is no place"
        );
        // What its place opens in its own way (an application) is none to
        // copy or rename.
        let started = SelectionCtx {
            opens: true,
            ..places
        };
        assert!(!when_holds(Some("selection !opens"), started));
        assert!(when_holds(Some("selection !opens"), places));
        // A package is a file the menus tell apart (ADR-158).
        let package = SelectionCtx {
            all_packages: true,
            ..ctx(1, false, true)
        };
        assert!(when_holds(Some("package single"), package));
        assert!(when_holds(Some("file"), package));
        assert!(!when_holds(Some("package"), ctx(1, false, true)));
        assert!(
            !when_holds(
                Some("package"),
                SelectionCtx {
                    all_packages: true,
                    ..ctx(0, true, true)
                }
            ),
            "nothing selected is no package"
        );
    }

    #[test]
    fn flags_follow_selection() {
        assert_eq!(ctx(0, true, true).flags(), ["empty"]);
        assert_eq!(ctx(1, true, false).flags(), ["selection", "single", "dir"]);
        assert_eq!(ctx(3, false, true).flags(), ["selection", "file"]);
    }

    /// `f` with an app of gpui's and no window, for what holds a focus
    /// handle or a task: on Linux, where gpui runs headless anywhere. It
    /// quits from a task its loop runs: asked before, as the app starts,
    /// the loop forgets it (calloop clears its stop as it starts running).
    #[cfg(target_os = "linux")]
    fn headless(f: impl FnOnce(&mut gpui::App) + 'static) {
        gpui_platform::headless().run(move |cx| {
            f(cx);
            cx.spawn(async move |cx| cx.update(|cx| cx.quit())).detach();
        });
    }

    /// A menu of `items` as it opened, the keyboard on none of its rows.
    #[cfg(target_os = "linux")]
    fn menu_of(items: Vec<MenuItem>, cx: &mut gpui::App) -> super::MenuState {
        super::MenuState {
            position: gpui::Point::default(),
            items,
            focus: cx.focus_handle(),
            highlighted: None,
            open: None,
            sub_highlighted: None,
            sub_row: crate::elements::popover::PopoverAnchor::default(),
            sub_area: crate::elements::popover::PopoverAnchor::default(),
            sub_scroll: gpui::ScrollHandle::new(),
            rest: None,
            lit: None,
            cursor: None,
            back: crate::modal::FocusReturn::none(),
            keyboard: None,
            keys: Vec::new(),
            scroll: gpui::ScrollHandle::new(),
            held: None,
            pane: None,
            field: false,
            refill: None,
            pressed: std::collections::HashMap::new(),
            unseen: std::rc::Rc::default(),
        }
    }

    fn running(title: &str, name: &str, order: i32) -> MenuItem {
        MenuItem {
            command: Invocation::new(name),
            order,
            ..item(title, None)
        }
    }

    /// The pointer resting on "Open With ›" waits for its submenu: the
    /// applications coming in meanwhile leave it waiting (R3-4).
    #[test]
    #[cfg(target_os = "linux")]
    fn a_submenu_waited_for_stays_waited_for_as_the_menu_fills_in() {
        headless(|cx| {
            let other = MenuItem {
                command: Invocation::new("choose"),
                order: 8,
                ..item("Other Application…", Some("open-with"))
            };
            let mut menu = menu_of(vec![running("Open", "open", 0), other.clone()], cx);
            menu.highlighted = Some(1);
            menu.rest = Some(cx.foreground_executor().spawn(async {}));
            let editor = MenuItem {
                command: Invocation::new("open_with_editor"),
                order: 5,
                ..item("Editor", Some("open-with"))
            };
            menu.refill_with(
                vec![running("Open With Viewer", "open_with", 0), editor, other],
                super::Refill::default(),
                &HashSet::new(),
            );
            assert!(menu.rest.is_some(), "the submenu still opens once rested");
        });
    }

    /// A tag ticked while the menu is open stays ticked when another
    /// source fills the menu in: its own source did not move (R3-5).
    #[test]
    #[cfg(target_os = "linux")]
    fn a_tick_stays_as_the_user_left_it_as_the_menu_fills_in() {
        headless(|cx| {
            let tag = MenuItem {
                command: Invocation::with_args(
                    "tags.toggle",
                    &serde_json::json!({ "tag": "draft", "on": true }),
                ),
                order: 500,
                checked: Some(skwir_core::registry::Check::Off),
                ..item("draft", Some("Tags"))
            };
            let mut menu = menu_of(vec![running("Open", "open", 0), tag.clone()], cx);
            // Pressed: turned over in place (`menu_activate`).
            menu.items[1].checked = Some(skwir_core::registry::Check::On);
            menu.refill_with(
                vec![running("Open With Viewer", "open_with", 0), tag.clone()],
                super::Refill::default(),
                &[super::item_key(&running(
                    "Open With Viewer",
                    "open_with",
                    0,
                ))]
                .into(),
            );
            let ticked = |menu: &super::MenuState| {
                menu.items
                    .iter()
                    .find(|item| &*item.command.name == "tags.toggle")
                    .and_then(|item| item.checked)
            };
            assert_eq!(ticked(&menu), Some(skwir_core::registry::Check::On));
            // The tags' own source answering anew says what it now knows.
            menu.refill_with(
                vec![running("Open With Viewer", "open_with", 0), tag.clone()],
                super::Refill::default(),
                &[super::item_key(&tag)].into(),
            );
            assert_eq!(ticked(&menu), Some(skwir_core::registry::Check::Off));
        });
    }

    /// The keys' ring on a value of a choice stays on that value when a
    /// row comes in before it (R3-4: a row's index moves, its item stays).
    #[test]
    #[cfg(target_os = "linux")]
    fn the_keys_ring_stays_on_its_value_as_the_menu_fills_in() {
        headless(|cx| {
            let star = |n: u8| MenuItem {
                command: Invocation::with_args("rate", &serde_json::json!({ "stars": n })),
                order: 510,
                choice: Some(skwir_core::registry::Choice {
                    id: "rating".into(),
                    name: Words::as_written("Rating".to_owned()),
                    look: skwir_core::registry::ChoiceLook::Stars,
                }),
                checked: Some(skwir_core::registry::Check::Off),
                ..item(&format!("{n}"), None)
            };
            let stars: Vec<MenuItem> = (0..=5).rev().map(star).collect();
            let mut items = vec![running("Open", "open", 0)];
            items.extend(stars.clone());
            let mut menu = menu_of(items, cx);
            // The keys on the rating's row, their ring on three stars.
            menu.highlighted = Some(1);
            menu.cursor = Some(3);
            let mut after = vec![
                running("Open With Viewer", "open_with", 0),
                running("Open in Terminal", "terminal", 10),
            ];
            after.extend(stars);
            menu.refill_with(after, super::Refill::default(), &HashSet::new());
            let ringed = menu
                .cursor
                .map(|v| menu.items[v].command.args["stars"].clone());
            assert_eq!(ringed, Some(serde_json::json!(3)));
            assert_eq!(menu.highlighted, Some(2), "the keys on the rating still");
            assert!(
                !menu.unseen.get(),
                "the keys' item is the same: Enter runs it"
            );
        });
    }

    /// Enter on a row that a refill gave another item ("Open" to "Open
    /// With Viewer") waits for a frame to show it (R3-4, and a click on it
    /// acts only where its row still runs what was drawn, `row_key`).
    #[test]
    #[cfg(target_os = "linux")]
    fn enter_waits_for_the_item_a_refill_put_under_the_keys() {
        headless(|cx| {
            let before = vec![running("Open", "open", 0), running("Copy", "copy", 120)];
            let after = vec![
                running("Open With Viewer", "open_with", 0),
                running("Copy", "copy", 120),
            ];
            let mut menu = menu_of(before.clone(), cx);
            menu.highlighted = Some(0);
            menu.refill_with(after.clone(), super::Refill::default(), &HashSet::new());
            assert_eq!(menu.highlighted, Some(0), "where it was");
            assert!(menu.unseen.get(), "Enter waits for the frame that shows it");
            let drawn = super::row_key(&before, &Row::Item(0));
            assert_ne!(super::row_key(&menu.items, &Row::Item(0)), drawn);
            // The keys on Copy: its item stays, Enter runs it.
            let mut menu = menu_of(before, cx);
            menu.highlighted = Some(1);
            menu.refill_with(after, super::Refill::default(), &HashSet::new());
            assert_eq!(menu.highlighted, Some(1));
            assert!(!menu.unseen.get());
        });
    }

    /// A refill asks again only the sources whose revision moved since
    /// they answered, each other keeping its last answer (R3-5).
    #[test]
    fn a_refill_asks_again_only_the_sources_that_moved() {
        use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
        let opens = std::sync::Arc::new(AtomicU64::new(0));
        let source = |name: &str, replaces: &str| {
            MenuSource::new(
                "context",
                None,
                Invocation::new(name),
                vec![Invocation::new(replaces)],
            )
        };
        let asked = vec![
            (
                source("open_with.menu", "open").moved_by(&opens),
                Invocation::new("open_with.menu"),
            ),
            (source("tags.menu", "tags"), Invocation::new("tags.menu")),
        ];
        let calls = AtomicUsize::new(0);
        let known = AtomicU64::new(0);
        let ask = |command: &Invocation| {
            calls.fetch_add(1, Ordering::Relaxed);
            let items = match &*command.name {
                "open_with.menu" if known.load(Ordering::Relaxed) > 0 => {
                    vec![running("Open With Viewer", "open_with", 0)]
                }
                "open_with.menu" => Vec::new(),
                _ => vec![running("draft", "tags.toggle", 500)],
            };
            super::Answer { items, more: false }
        };
        let own = vec![running("Open", "open", 0), running("Tags…", "tags", 500)];
        let (items, mut refill) = super::Refill::asking(own, asked, ask);
        let titles = |items: &[MenuItem]| -> Vec<String> {
            items.iter().map(|item| item.title.english()).collect()
        };
        assert_eq!(titles(&items), ["Open", "draft"]);
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert!(!refill.moved());
        // Open-with learned the default on a worker.
        known.store(1, Ordering::Relaxed);
        opens.fetch_add(1, Ordering::AcqRel);
        assert!(refill.moved());
        let (items, fresh) = refill.again(ask);
        assert_eq!(
            calls.load(Ordering::Relaxed),
            3,
            "the tags' source not asked"
        );
        assert_eq!(titles(&items), ["Open With Viewer", "draft"]);
        assert_eq!(
            fresh,
            [super::item_key(&running(
                "Open With Viewer",
                "open_with",
                0
            ))]
            .into()
        );
        assert!(!refill.moved(), "asked at its revision");
    }

    /// A window of skwir's, headless.
    #[cfg(target_os = "linux")]
    pub(crate) type ShellWindow = gpui::WindowHandle<crate::shell::Shell>;

    /// `f`, run once a window of skwir's is up, headless (gpui's Linux
    /// platform opens windows that lay out and take keys, drawing nothing):
    /// the shell as the program makes it (`Shell::new`), its pane listing a
    /// folder of two files, its keys bound as the program binds them, drawn
    /// once. `f` runs as the window's loop does, waiting where it awaits;
    /// one that has not ended within a minute fails.
    #[cfg(target_os = "linux")]
    pub(crate) fn with_shell(f: impl AsyncFnOnce(ShellWindow, &mut gpui::AsyncApp) + 'static) {
        with_shell_files(&["a note.txt", "b plan.txt"], f);
    }

    /// [`with_shell`], its pane listing a folder of the files `names`.
    #[cfg(target_os = "linux")]
    pub(crate) fn with_shell_files(
        names: &[&str],
        f: impl AsyncFnOnce(ShellWindow, &mut gpui::AsyncApp) + 'static,
    ) {
        use gpui::{AppContext as _, px};
        use skwir_core::location::Location;
        let base = std::env::home_dir()
            .expect("home")
            .join(".cache")
            .join("skwir-tests");
        std::fs::create_dir_all(&base).unwrap();
        let tmp = tempfile::Builder::new()
            .prefix("menu-")
            .tempdir_in(base)
            .unwrap();
        let files = tmp.path().join("files");
        std::fs::create_dir(&files).unwrap();
        for name in names {
            std::fs::write(files.join(name), name).unwrap();
        }
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(
            tmp.path().join("state"),
        ))
        .unwrap();
        crate::commands::declare_all(&app);
        for spec in crate::views::specs() {
            app.registry.views.add("ui", spec);
        }
        let pane = app.workspace.read().active_id();
        app.navigate(pane, &Location::from_path(&files)).unwrap();
        assert!(app.pump_until_complete(pane, std::time::Duration::from_secs(10)));
        let id = app.workspace.read().windows().first().expect("a window").id;
        gpui_platform::headless().run(move |cx| {
            let keymap = crate::keymap::install(&app, Vec::new(), cx);
            let work = std::rc::Rc::new(std::cell::RefCell::new(crate::work::Work::new(&app)));
            let start = crate::shell::Start {
                shape: None,
                split: false,
                first_frame: crate::shell::FirstFrame {
                    from: std::time::Instant::now(),
                    after: "start",
                },
                placed: crate::session::Placement {
                    width: 1000.,
                    height: 700.,
                    maximized: false,
                    at: None,
                },
            };
            let bounds =
                gpui::Bounds::new(gpui::point(px(0.), px(0.)), gpui::size(px(1000.), px(700.)));
            let shell = cx
                .open_window(
                    gpui::WindowOptions {
                        window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
                        ..Default::default()
                    },
                    |window, cx| {
                        cx.new(|cx| {
                            crate::shell::Shell::new(app, id, start, keymap, work, window, cx)
                        })
                    },
                )
                .expect("a headless window");
            cx.spawn(async |cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(60))
                    .await;
                panic!("the test did not end within a minute");
            })
            .detach();
            // It quits from a task its loop runs: asked before, as the app
            // starts, the loop forgets it (`headless`).
            cx.spawn(async move |cx| {
                f(shell, cx).await;
                drop(tmp);
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
    }

    /// `f` on the window's shell.
    #[cfg(target_os = "linux")]
    pub(crate) fn on_shell<R>(
        shell: ShellWindow,
        cx: &mut gpui::AsyncApp,
        f: impl FnOnce(
            &mut crate::shell::Shell,
            &mut gpui::Window,
            &mut gpui::Context<crate::shell::Shell>,
        ) -> R,
    ) -> R {
        cx.update(|cx| shell.update(cx, f).expect("the window is up"))
    }

    /// A frame of the window as gpui draws one: `render` built, laid out
    /// and painted (headless, nothing shown); a keyboard left on what the
    /// frame draws nowhere is lost, and the shell gives it to the pane.
    #[cfg(target_os = "linux")]
    pub(crate) fn draw(shell: ShellWindow, cx: &mut gpui::AsyncApp) {
        use gpui::AppContext as _;
        cx.update(|cx| {
            cx.update_window(shell.into(), |_, window, cx| window.draw(cx).clear(cx))
                .expect("the window is up");
        });
    }

    /// `key` pressed (gpui's notation), sent where the keyboard is in the
    /// frame last drawn, through the keys the program binds.
    #[cfg(target_os = "linux")]
    pub(crate) fn press(shell: ShellWindow, key: &'static str, cx: &mut gpui::AsyncApp) {
        use gpui::AppContext as _;
        cx.update(|cx| {
            cx.update_window(shell.into(), |_, window, cx| {
                window.dispatch_keystroke(gpui::Keystroke::parse(key).expect("a key"), cx);
            })
            .expect("the window is up");
        });
    }

    /// The pointer moved to `at`, and pressed and let go there if `click`,
    /// on what the frame last drawn has there.
    #[cfg(target_os = "linux")]
    pub(crate) fn pointer(
        shell: ShellWindow,
        at: gpui::Point<gpui::Pixels>,
        click: bool,
        cx: &mut gpui::AsyncApp,
    ) {
        use gpui::{AppContext as _, MouseButton, PlatformInput};
        cx.update(|cx| {
            cx.update_window(shell.into(), |_, window, cx| {
                let modifiers = gpui::Modifiers::default();
                window.dispatch_event(
                    PlatformInput::MouseMove(gpui::MouseMoveEvent {
                        position: at,
                        pressed_button: None,
                        modifiers,
                    }),
                    cx,
                );
                if click {
                    window.dispatch_event(
                        PlatformInput::MouseDown(gpui::MouseDownEvent {
                            button: MouseButton::Left,
                            position: at,
                            modifiers,
                            click_count: 1,
                            first_mouse: false,
                        }),
                        cx,
                    );
                    window.dispatch_event(
                        PlatformInput::MouseUp(gpui::MouseUpEvent {
                            button: MouseButton::Left,
                            position: at,
                            modifiers,
                            click_count: 1,
                        }),
                        cx,
                    );
                }
            })
            .expect("the window is up");
        });
    }

    /// A source of the context menu as one that reads on a worker is (the
    /// applications that open a file): what it answers (`answer`), moved by
    /// `revision` once it knows more; and what its items ran (`ran`).
    #[cfg(target_os = "linux")]
    #[derive(Clone, Default)]
    struct LateSource {
        answer: std::sync::Arc<parking_lot::Mutex<Vec<MenuItem>>>,
        revision: std::sync::Arc<std::sync::atomic::AtomicU64>,
        ran: std::sync::Arc<parking_lot::Mutex<Vec<String>>>,
    }

    #[cfg(target_os = "linux")]
    impl LateSource {
        /// Asked as `test.opens`, its items running `test.ran { what }`.
        fn register(&self, app: &skwir_core::App) {
            #[derive(serde::Deserialize, schemars::JsonSchema)]
            struct Asked {
                #[serde(default)]
                #[allow(dead_code)] // what the menu gives, never read
                pane: Option<serde_json::Value>,
            }
            #[derive(serde::Deserialize, schemars::JsonSchema)]
            struct Ran {
                what: String,
                /// The state a check sets.
                #[serde(default)]
                on: Option<bool>,
            }
            let answer = std::sync::Arc::clone(&self.answer);
            app.commands.register(
                "test",
                skwir_core::command::Topic::Files,
                "test.opens",
                Words::as_written("Opens".to_owned()),
                Words::as_written("What opens the files, as a test knows it".to_owned()),
                move |_: Asked, _| {
                    Ok(skwir_core::command::Outcome::Value(
                        serde_json::json!({ "items": *answer.lock() }),
                    ))
                },
            );
            let ran = std::sync::Arc::clone(&self.ran);
            app.commands.register(
                "test",
                skwir_core::command::Topic::Files,
                "test.ran",
                Words::as_written("Ran".to_owned()),
                Words::as_written("An item of a test's menu, run".to_owned()),
                move |args: Ran, _| {
                    ran.lock().push(match args.on {
                        Some(true) => format!("{} on", args.what),
                        Some(false) => format!("{} off", args.what),
                        None => args.what,
                    });
                    Ok(skwir_core::command::Outcome::Done)
                },
            );
            app.registry.menu_sources.add(
                "test",
                MenuSource::new("context", None, Invocation::new("test.opens"), Vec::new())
                    .moved_by(&self.revision),
            );
        }

        /// It now answers `items`, and says so.
        fn learns(&self, items: Vec<MenuItem>) {
            *self.answer.lock() = items;
            self.revision
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        }
    }

    /// An item of the context menu running `test.ran { what }`, at `order`
    /// (first of all, below 0), in `submenu` if any.
    #[cfg(target_os = "linux")]
    fn late(title: &str, what: &str, order: i32, submenu: Option<&str>) -> MenuItem {
        MenuItem {
            menu: "context".into(),
            command: Invocation::with_args("test.ran", &serde_json::json!({ "what": what })),
            order,
            ..item(title, submenu)
        }
    }

    /// Where the context menu opened at `MENU_AT` has its `row`th row (no
    /// line above it): its panel's border and padding, then the rows.
    #[cfg(target_os = "linux")]
    fn row_at(row: f32) -> gpui::Point<gpui::Pixels> {
        gpui::point(
            MENU_AT.x + gpui::px(60.),
            MENU_AT.y + super::SUB_INSET + gpui::px(crate::toolbar::MENU_ROW * (row + 0.5)),
        )
    }

    /// Where the test opens the context menu: high in the window, so the
    /// menu fits below it and stands where it was asked.
    #[cfg(target_os = "linux")]
    const MENU_AT: gpui::Point<gpui::Pixels> = gpui::point(gpui::px(300.), gpui::px(40.));

    /// The context menu opened at `MENU_AT`, `source` among its sources;
    /// the keys on its first row.
    #[cfg(target_os = "linux")]
    fn context_menu(shell: ShellWindow, source: &LateSource, cx: &mut gpui::AsyncApp) {
        let registered = source.clone();
        on_shell(shell, cx, move |shell, window, cx| {
            registered.register(&shell.app);
            shell.open_context_menu(MENU_AT, window, cx);
        });
        draw(shell, cx);
        press(shell, "down", cx);
        draw(shell, cx);
    }

    /// The title of the context menu's row the keys are on.
    #[cfg(target_os = "linux")]
    fn highlighted(shell: ShellWindow, cx: &mut gpui::AsyncApp) -> Option<String> {
        on_shell(shell, cx, |shell, _, _| {
            let menu = shell.menu.as_ref()?;
            let row = menu.rows().get(menu.highlighted?)?.clone();
            match row {
                Row::Item(i) | Row::Choice(i) => Some(menu.items[i].title.say()),
                Row::Parent(name) => Some(format!("›{name}")),
            }
        })
    }

    /// Enter on a row whose item a source changed, before a frame shows
    /// it, runs nothing: what it was pressed on is gone, and what came is
    /// not seen yet (`MenuState::unseen`, `menu_command`), though gpui
    /// draws it to hand the key over. Once shown, Enter runs it (`render`).
    #[test]
    #[cfg(target_os = "linux")]
    fn enter_runs_only_what_a_frame_showed_under_the_keys() {
        with_shell(async |shell, cx| {
            let source = LateSource::default();
            source.learns(vec![late("Open With Viewer", "viewer", -10, None)]);
            context_menu(shell, &source, cx);
            assert_eq!(highlighted(shell, cx).as_deref(), Some("Open With Viewer"));
            source.learns(vec![late("Open With Editor", "editor", -10, None)]);
            on_shell(shell, cx, crate::shell::Shell::sync);
            assert_eq!(highlighted(shell, cx).as_deref(), Some("Open With Editor"));
            // gpui draws the frame that shows it as it hands the key over:
            // a frame not shown yet.
            press(shell, "enter", cx);
            assert!(
                source.ran.lock().is_empty(),
                "pressed on what no frame showed: {:?}",
                source.ran.lock()
            );
            assert!(on_shell(shell, cx, |shell, _, _| shell.menu.is_some()));
            draw(shell, cx);
            press(shell, "enter", cx);
            assert!(source.ran.lock().is_empty(), "drawn, not shown yet");
            // The next frame shows it, running what waits for it first,
            // which headless gpui never asks for: what it runs, here.
            on_shell(shell, cx, |shell, _, _| {
                shell.menu.as_ref().unwrap().unseen.set(false);
            });
            press(shell, "enter", cx);
            assert_eq!(*source.ran.lock(), ["editor"]);
        });
    }

    /// A click on a row whose item a source changed since the frame it
    /// lands on was drawn runs nothing; on the frame that shows it, it runs
    /// what it shows.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_click_runs_only_what_its_frame_drew() {
        with_shell(async |shell, cx| {
            let source = LateSource::default();
            source.learns(vec![late("Open With Viewer", "viewer", -10, None)]);
            context_menu(shell, &source, cx);
            source.learns(vec![late("Open With Editor", "editor", -10, None)]);
            on_shell(shell, cx, crate::shell::Shell::sync);
            pointer(shell, row_at(0.), true, cx);
            assert!(
                source.ran.lock().is_empty(),
                "clicked on what it drew no more"
            );
            draw(shell, cx);
            pointer(shell, row_at(0.), true, cx);
            assert_eq!(*source.ran.lock(), ["editor"], "clicked on what it drew");
        });
    }

    /// The pointer resting on "Open With ›" while its applications come in:
    /// once it has rested, the submenu opens with every row it has then,
    /// and the keys reach the one that came (R3-4).
    #[test]
    #[cfg(target_os = "linux")]
    fn a_submenu_rested_on_opens_with_what_came_meanwhile() {
        with_shell(async |shell, cx| {
            let source = LateSource::default();
            let other = late("Other Application…", "other", -5, Some("test-open-with"));
            source.learns(vec![
                late("Open With Viewer", "viewer", -10, None),
                other.clone(),
            ]);
            context_menu(shell, &source, cx);
            assert_eq!(
                on_shell(shell, cx, |shell, _, _| shell.menu.as_ref().unwrap().rows()
                    [1]
                .clone()),
                Row::Parent("test-open-with".into())
            );
            pointer(shell, row_at(1.), false, cx);
            source.learns(vec![
                late("Open With Viewer", "viewer", -10, None),
                late("Editor", "editor", -7, Some("test-open-with")),
                other,
            ]);
            on_shell(shell, cx, crate::shell::Shell::sync);
            cx.background_executor().timer(super::REST * 3).await;
            draw(shell, cx);
            let (open, rows) = on_shell(shell, cx, |shell, _, _| {
                let menu = shell.menu.as_ref().unwrap();
                (menu.open.clone(), menu.sub_rows().len())
            });
            assert_eq!(
                open.as_deref(),
                Some("test-open-with"),
                "it opened once rested"
            );
            assert_eq!(rows, 2, "with the application that came");
            press(shell, "right", cx);
            draw(shell, cx);
            press(shell, "enter", cx);
            assert_eq!(*source.ran.lock(), ["editor"]);
        });
    }

    /// A tag's item in `state`, a dot of the menu's row or, `submenu`, a
    /// check of the Tags submenu.
    #[cfg(target_os = "linux")]
    fn tag(title: &str, state: super::Check, submenu: Option<&str>) -> MenuItem {
        let order = if submenu.is_some() { -10 } else { -20 };
        let item = MenuItem {
            command: Invocation::with_args(
                "test.ran",
                &serde_json::json!({ "what": title, "on": state != super::Check::On }),
            ),
            color: Some("red".into()),
            checked: Some(state),
            ..late(title, title, order, submenu)
        };
        match submenu {
            Some(_) => item,
            None => item.in_row("test.ready", Words::as_written("Tags")),
        }
    }

    /// The state of every item of the open menu named `title`.
    #[cfg(target_os = "linux")]
    fn states(
        shell: ShellWindow,
        title: &'static str,
        cx: &mut gpui::AsyncApp,
    ) -> Vec<super::Check> {
        on_shell(shell, cx, move |shell, _, _| {
            let menu = shell.menu.as_ref().expect("the menu stays open");
            menu.items
                .iter()
                .filter(|item| item.title.english() == title)
                .filter_map(|item| item.checked)
                .collect()
        })
    }

    /// What the row under the tags says in its title's place.
    #[cfg(target_os = "linux")]
    fn says(shell: ShellWindow, cx: &mut gpui::AsyncApp) -> Option<String> {
        on_shell(shell, cx, |shell, _, _| {
            let menu = shell.menu.as_ref()?;
            super::said_of(menu, &menu.rows()[0], 0)
                .map(|said| said.replace(['\u{2068}', '\u{2069}'], ""))
        })
    }

    #[cfg(target_os = "linux")]
    fn tags_and_their_submenu() -> Vec<MenuItem> {
        use super::Check;
        vec![
            tag("Red", Check::On, None),
            tag("Blue", Check::Partly, None),
            tag("Green", Check::Unknown, None),
            tag("Red", Check::On, Some("test-tags")),
            tag("Blue", Check::Partly, Some("test-tags")),
        ]
    }

    /// A dot has the first letter of its tag, a whole one, and where
    /// another of the row begins with it, a second that tells it from that
    /// one: in every language the colors are said in, no two are alike.
    #[test]
    fn dots_are_told_apart_by_their_letters() {
        let of = |names: &[&str]| {
            super::marks(&names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>())
        };
        assert_eq!(of(&["yellow", "#2026", "!?"]), ["Y", "2", ""]);
        assert_eq!(of(&["e\u{301}te\u{301}"]), ["E\u{301}"]);
        assert_eq!(of(&["\u{639}\u{627}"]), ["\u{639}"]);
        assert_eq!(of(&["Green", "Blue", "Gray"]), ["Ge", "B", "Ga"]);
        assert_eq!(of(&["Vermelho", "Verde"]), ["Vm", "Vd"]);
        // One is the other's beginning; two that nothing tells.
        assert_eq!(of(&["Work", "Workshop"]), ["Wo", "Ws"]);
        assert_eq!(of(&["a", "A"]), ["A", "A"]);
        for names in [
            ["Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Gray"],
            ["Rouge", "Orange", "Jaune", "Vert", "Bleu", "Violet", "Gris"],
            [
                "Rosso",
                "Arancione",
                "Giallo",
                "Verde",
                "Blu",
                "Viola",
                "Grigio",
            ],
            [
                "Vermelho", "Laranja", "Amarelo", "Verde", "Azul", "Roxo", "Cinza",
            ],
            [
                "Красный",
                "Оранжевый",
                "Жёлтый",
                "Зелёный",
                "Синий",
                "Фиолетовый",
                "Серый",
            ],
            ["红色", "橙色", "黄色", "绿色", "蓝色", "紫色", "灰色"],
        ] {
            let marks = of(&names);
            let apart: HashSet<&String> = marks.iter().collect();
            assert_eq!(apart.len(), names.len(), "{marks:?}");
            assert!(marks.iter().all(|mark| mark.chars().count() <= 2));
        }
    }

    /// The keys along a row of tags: on the first as they reach it, which
    /// is said under it; Left and Right move, Enter and Space turn one over
    /// and stay on it, the menu open. A tag's check in the submenu turns
    /// with its dot; the others stay as they are.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_row_of_tags_is_ticked_through_from_the_keyboard() {
        use super::Check;
        with_shell(async |shell, cx| {
            let source = LateSource::default();
            source.learns(tags_and_their_submenu());
            context_menu(shell, &source, cx);
            assert_eq!(says(shell, cx).as_deref(), Some("Remove Tag “Red”"));
            press(shell, "enter", cx);
            draw(shell, cx);
            assert_eq!(*source.ran.lock(), ["Red off"]);
            assert_eq!(states(shell, "Red", cx), [Check::Off, Check::Off]);
            assert_eq!(states(shell, "Blue", cx), [Check::Partly, Check::Partly]);
            assert_eq!(says(shell, cx).as_deref(), Some("Add Tag “Red”"));
            press(shell, "right", cx);
            draw(shell, cx);
            assert_eq!(says(shell, cx).as_deref(), Some("Add Tag “Blue”"));
            press(shell, "space", cx);
            press(shell, "space", cx);
            press(shell, "right", cx);
            press(shell, "enter", cx);
            assert_eq!(
                *source.ran.lock(),
                ["Red off", "Blue on", "Blue off", "Green on"]
            );
            assert_eq!(states(shell, "Blue", cx), [Check::Off, Check::Off]);
            // Past the last, it stays; down, the submenu says its own name.
            press(shell, "right", cx);
            assert_eq!(says(shell, cx).as_deref(), Some("Remove Tag “Green”"));
            press(shell, "down", cx);
            draw(shell, cx);
            assert_eq!(says(shell, cx), None);
            assert_eq!(highlighted(shell, cx).as_deref(), Some("›test-tags"));
        });
    }

    /// A menu of one tag, on, that a source answered, `making` presses of
    /// it being made, each of `command`.
    #[cfg(target_os = "linux")]
    fn pressed(
        item: &MenuItem,
        making: &[&Invocation],
        cx: &mut gpui::App,
    ) -> (super::MenuState, String) {
        let key = super::item_key(item);
        let mut menu = menu_of(vec![item.clone()], cx);
        menu.refill = Some(answered(item.clone(), false));
        let press = super::Pressed {
            making: making.iter().map(|made| (*made).clone()).collect(),
            ..super::Pressed::default()
        };
        menu.pressed.insert(key.clone(), press);
        (menu, key)
    }

    /// A source that answered `item`, and still reads (`more`) or not.
    #[cfg(target_os = "linux")]
    fn answered(item: MenuItem, more: bool) -> super::Refill {
        let source = super::MenuSource::new("context", None, Invocation::new("test"), Vec::new());
        let asked = vec![(source, Invocation::new("test"))];
        let answer = super::Answer {
            items: vec![item],
            more,
        };
        super::Refill::asking(Vec::new(), asked, |_| answer.clone()).1
    }

    /// What the row shows once its source, asked again, answered `item`.
    #[cfg(target_os = "linux")]
    fn answers(menu: &mut super::MenuState, item: &MenuItem, more: bool) -> super::Check {
        let fresh = HashSet::from([super::item_key(item)]);
        menu.refill_with(vec![item.clone()], answered(item.clone(), more), &fresh);
        menu.items[0].checked.unwrap()
    }

    /// A check pressed shows what was pressed while what it began goes on,
    /// whatever a source that read the files before answers, until what
    /// follows plans was told and the source has read what is so since:
    /// whether the plan's end is seen before they were told or after.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_check_pressed_is_not_turned_back_by_an_answer_read_before_it() {
        use super::Check;
        use skwir_core::op::PlanId;
        headless(|cx| {
            let red = |check| tag("Red", check, None);
            let command = red(Check::On).command;
            let (off, some, unknown) = (red(Check::Off), red(Check::Partly), red(Check::Unknown));
            let asks = |menu: &super::MenuState| menu.refill.as_ref().unwrap().moved();

            // Its end seen first: the source has not been told yet.
            let (mut menu, _) = pressed(&red(Check::On), &[&command], cx);
            assert_eq!(answers(&mut menu, &off, false), Check::On, "being made");
            menu.press_made(&command, Some(PlanId(7)));
            assert_eq!(answers(&mut menu, &off, false), Check::On, "running");
            menu.press_ended(PlanId(6));
            menu.presses_told(|_| false);
            assert_eq!(answers(&mut menu, &off, false), Check::On, "another's end");
            menu.press_ended(PlanId(7));
            menu.presses_told(|_| true);
            assert!(!asks(&menu), "nothing to ask yet");
            assert_eq!(answers(&mut menu, &off, false), Check::On, "not told");
            menu.presses_told(|_| false);
            assert!(asks(&menu), "told: asked again, moved or not");
            assert_eq!(answers(&mut menu, &some, true), Check::On, "half read");
            assert_eq!(answers(&mut menu, &unknown, true), Check::On, "being read");
            assert_eq!(answers(&mut menu, &some, false), Check::Partly);
            assert_eq!(answers(&mut menu, &off, false), Check::Off);

            // Told, and read again, before its end is seen: asked again
            // all the same, and what it then says is so.
            let (mut menu, _) = pressed(&red(Check::On), &[&command], cx);
            menu.press_made(&command, Some(PlanId(7)));
            assert_eq!(answers(&mut menu, &off, false), Check::On, "its end unseen");
            menu.press_ended(PlanId(7));
            menu.presses_told(|_| false);
            assert!(asks(&menu));
            assert_eq!(answers(&mut menu, &off, false), Check::Off);

            // One that did nothing leaves the source's word, whatever it is.
            let (mut menu, _) = pressed(&red(Check::On), &[&command], cx);
            menu.press_made(&command, None);
            assert!(asks(&menu));
            assert_eq!(answers(&mut menu, &unknown, false), Check::Unknown);

            // Of two presses, the first's end is not the second's.
            let (mut menu, _) = pressed(&red(Check::On), &[&command, &command], cx);
            menu.press_made(&command, Some(PlanId(1)));
            menu.press_ended(PlanId(1));
            menu.presses_told(|_| false);
            assert!(!asks(&menu));
            assert_eq!(answers(&mut menu, &off, false), Check::On);
        });
    }

    /// A check that runs another command once its source knows more (a tag
    /// as its files spell it) is the same check: what was pressed stands,
    /// each press ends as it was asked, and the keys stay on it.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_check_spelled_otherwise_while_pressed_is_the_same() {
        use super::Check;
        use skwir_core::op::PlanId;
        headless(|cx| {
            let red = |title: &str, check| tag(title, check, None).same_as("test red");
            let (before, after) = (red("Red", Check::On), red("RED", Check::Off));
            let (mut menu, _) = pressed(&before, &[&before.command, &after.command], cx);
            menu.cursor = Some(0);
            assert_eq!(answers(&mut menu, &after, false), Check::On);
            assert_eq!(menu.items[0].command, after.command, "as spelled now");
            assert_eq!(menu.cursor, Some(0));
            menu.press_made(&after.command, Some(PlanId(2)));
            menu.press_made(&before.command, Some(PlanId(1)));
            menu.press_ended(PlanId(1));
            menu.press_ended(PlanId(2));
            menu.presses_told(|_| false);
            assert_eq!(answers(&mut menu, &after, false), Check::Off, "both over");
            // A dot and a check of one tag turn as one, whatever each runs.
            let check = MenuItem {
                submenu: Some(skwir_core::registry::submenus::tags()),
                ..red("red", Check::Off)
            };
            assert_eq!(super::item_key(&after), super::item_key(&check));
        });
    }

    /// A source that holds something for its menus is told as the last one
    /// closes, not while one is asked again.
    #[test]
    fn a_source_is_told_as_its_last_menu_closes() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let closed = std::sync::Arc::new(AtomicUsize::new(0));
        let open = {
            let closed = std::sync::Arc::clone(&closed);
            skwir_core::registry::MenusOpen::new(move || {
                closed.fetch_add(1, Ordering::SeqCst);
            })
        };
        let source = super::MenuSource::new("context", None, Invocation::new("test"), Vec::new())
            .held_by(&open);
        let ask = |_: &Invocation| {
            assert!(open.any(), "held before it is asked");
            super::Answer::default()
        };
        let menu = || {
            let asked = vec![(source.clone(), Invocation::new("test"))];
            super::Refill::asking(Vec::new(), asked, ask).1
        };
        let one = menu();
        let two = menu();
        let mut again = one.clone();
        drop(one);
        again.again(ask);
        drop(two);
        assert_eq!(closed.load(Ordering::SeqCst), 0);
        drop(again);
        assert_eq!(closed.load(Ordering::SeqCst), 1);
        assert!(!open.any());
    }

    /// A check whose command could do nothing shows again what its source
    /// says, though the source learned nothing since.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_check_that_could_do_nothing_is_not_left_turned() {
        use super::Check;
        with_shell(async |shell, cx| {
            let source = LateSource::default();
            let mut red = tag("Red", Check::Off, None);
            red.command.name = "test.refused".into();
            source.learns(vec![red]);
            on_shell(shell, cx, |shell, _, _| {
                shell
                    .app
                    .commands
                    .register(
                        "test",
                        skwir_core::command::Topic::Files,
                        "test.refused",
                        Words::as_written("Refused".to_owned()),
                        Words::as_written("A plan a test never makes".to_owned()),
                        |_: serde_json::Value, _| anyhow::bail!("no"),
                    )
                    .plans();
            });
            context_menu(shell, &source, cx);
            press(shell, "enter", cx);
            assert_eq!(states(shell, "Red", cx), [Check::On], "as pressed");
            for _ in 0..200 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(10))
                    .await;
                on_shell(shell, cx, crate::shell::Shell::sync);
                if states(shell, "Red", cx) == [Check::Off] {
                    return;
                }
            }
            panic!("still shown as given");
        });
    }

    /// Enter with the pointer on the row of tags and on none of them gives
    /// none: it puts the keys on the first, which the next Enter gives.
    #[test]
    #[cfg(target_os = "linux")]
    fn enter_beside_the_dots_gives_no_tag_unseen() {
        with_shell(async |shell, cx| {
            let source = LateSource::default();
            source.learns(tags_and_their_submenu());
            context_menu(shell, &source, cx);
            on_shell(shell, cx, |shell, _, _| {
                let menu = shell.menu.as_mut().unwrap();
                menu.cursor = None;
                menu.lit = None;
            });
            assert_eq!(says(shell, cx), None);
            press(shell, "enter", cx);
            draw(shell, cx);
            assert!(source.ran.lock().is_empty());
            assert_eq!(says(shell, cx).as_deref(), Some("Remove Tag “Red”"));
            press(shell, "enter", cx);
            assert_eq!(*source.ran.lock(), ["Red off"]);
        });
    }

    /// The pointer on a dot: what pressing it does is said under the row,
    /// in the room the submenu's row has, whatever the tag's name; between
    /// the row and the menu's edge, nothing is.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_tag_pointed_at_says_what_pressing_it_does_and_the_menu_keeps_its_size() {
        use super::Check;
        const LONG: &str = "a tag of a name so long that no menu would hold it on one of its rows";
        with_shell(async |shell, cx| {
            let source = LateSource::default();
            let mut items = tags_and_their_submenu();
            items.insert(1, tag(LONG, Check::Off, None));
            source.learns(items);
            context_menu(shell, &source, cx);
            // The icons' column, then dots of 18 px, 5 px apart.
            let dot = |n: f32| {
                gpui::point(
                    MENU_AT.x + super::SUB_INSET + gpui::px(8. + 16. + 8. + 23. * n + 9.),
                    row_at(0.).y + gpui::px(2.),
                )
            };
            // The room the row has, which its submenu open measures.
            let room = |cx: &mut gpui::AsyncApp| {
                draw(shell, cx);
                on_shell(shell, cx, |shell, _, _| {
                    let menu = shell.menu.as_ref().unwrap();
                    menu.sub_row.bounds().expect("drawn")
                })
            };
            on_shell(shell, cx, |shell, _, _| {
                let menu = shell.menu.as_mut().unwrap();
                menu.open_sub("test-tags".into());
                menu.highlighted = None;
            });
            assert_eq!(says(shell, cx), None);
            let was = room(cx);
            pointer(shell, dot(1.), false, cx);
            assert_eq!(says(shell, cx), Some(format!("Add Tag “{LONG}”")));
            assert_eq!(room(cx), was, "the menu keeps its size");
            pointer(shell, dot(0.), true, cx);
            assert_eq!(*source.ran.lock(), ["Red off"]);
            assert_eq!(states(shell, "Red", cx), [Check::Off, Check::Off]);
            draw(shell, cx);
            assert_eq!(says(shell, cx).as_deref(), Some("Add Tag “Red”"));
            // Another row pointed at: the submenu's row is itself again.
            pointer(shell, row_at(1.5), false, cx);
            draw(shell, cx);
            assert_eq!(says(shell, cx), None);
        });
    }
}
