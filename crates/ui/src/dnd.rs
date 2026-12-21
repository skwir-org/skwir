//! Drag and drop: internal moves/copies between rows, cells, columns, and
//! sidebar places, and external paths dropped from other applications.
//!
//! What a drop in a folder does is what the keys held say (`held`): Shift
//! moves, Ctrl copies, Ctrl+Shift links. With none held it asks
//! (`core.drop_asks`, on by default: `Shell::ask_drop`), the row of what
//! it would do unasked ready for Enter, with what plugins offer for what
//! was dropped (the registry's `drop` menu: Extract Here); or, not
//! asking, does that (`drop_op`): our own files move within a filesystem
//! and are copied to another, so a drop onto a USB stick leaves the
//! folder it came from as it was, and paths from another application are
//! copied.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    Context, Div, ExternalPaths, Pixels, Point, PromiseKeeper, PromisedFiles, Render, RenderImage,
    Stateful, Window, div, img, point, prelude::*, px,
};
use skwir_core::EntryId;
use skwir_core::command::Invocation;
use skwir_core::fs;
use skwir_core::op::EntryRef;
use skwir_core::os_path::PathArg;
use skwir_core::registry::MenuItem;
use skwir_core::words;
use skwir_core::words::Words;
use skwir_core::workspace::PaneId;
use skwir_platform::mime::SelectionTypes;

use crate::shell::Shell;
use crate::theme::Theme;

/// What a drop does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropOp {
    Copy,
    Move,
    /// A link to each, made in the folder (`op::Link`).
    Link,
}

impl DropOp {
    /// Every drop, in the order the drop menu lists them.
    const ALL: [DropOp; 3] = [DropOp::Move, DropOp::Copy, DropOp::Link];

    fn command(self) -> &'static str {
        match self {
            DropOp::Copy => "copy",
            DropOp::Move => "move",
            DropOp::Link => "link",
        }
    }

    /// The keys held that make a drop this one without asking (`held`),
    /// as a binding spells them.
    fn keys(self) -> &'static str {
        #[cfg(target_os = "macos")]
        let keys = match self {
            DropOp::Move => "cmd",
            DropOp::Copy => "alt",
            DropOp::Link => "alt-cmd",
        };
        #[cfg(not(target_os = "macos"))]
        let keys = match self {
            DropOp::Move => "shift",
            DropOp::Copy => "ctrl",
            DropOp::Link => "ctrl-shift",
        };
        keys
    }

    fn title(self) -> Words {
        match self {
            DropOp::Move => words!(
                dnd_move_here = "Move Here",
                note = "An item of the menu a drop asks with: move the files dropped into this folder."
            ),
            DropOp::Copy => words!(
                dnd_copy_here = "Copy Here",
                note = "An item of the menu a drop asks with: copy the files dropped into this folder."
            ),
            DropOp::Link => words!(
                dnd_link_here = "Link Here",
                note = "An item of the menu a drop asks with: make a link to each file dropped in this folder."
            ),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            DropOp::Move => "move",
            DropOp::Copy => "copy",
            DropOp::Link => "link",
        }
    }
}

/// What a drop on what takes no files says.
fn cannot_drop_here() -> Words {
    words!(
        dnd_cannot_drop_here = "Files cannot be dropped here",
        note = "Said when files are dropped on a place or a pane that takes none."
    )
}

/// What a drop of items gone meanwhile says.
fn dropped_gone() -> Words {
    words!(
        dnd_dropped_gone = "The dropped items no longer exist",
        note = "Said when the files dropped were gone by the time the drop was carried out."
    )
}

/// What was dropped, as a drop's menu asks about it: the entries, and how
/// each is typed (`Entry::typed`: a folder whatever its name, a package as
/// one, a file by its name), for the `drop` items' `when`.
#[derive(Clone, Debug, Default)]
pub struct Dropped {
    pub entries: Vec<EntryRef>,
    pub types: Vec<skwir_core::Typed>,
}

impl Dropped {
    /// Paths from another application: who they are and how each is typed
    /// (a link as what it leads to), read from the disk, on a worker.
    /// Those gone are left out.
    fn of_paths(paths: &[PathBuf]) -> Self {
        let mut dropped = Dropped::default();
        for path in paths {
            let Some(entry) = EntryRef::from_path(path) else {
                continue;
            };
            dropped.types.push(skwir_core::fs::typed_path(path));
            dropped.entries.push(entry);
        }
        dropped
    }

    /// The arguments of the command a drop of it into `dest` runs
    /// (`move`, `copy`, `link`), the entries named: never the selection by
    /// the time it runs. `None` when nothing is named, since a command
    /// given no entries takes the selection.
    fn args(&self, dest: &Path, pane: Option<PaneId>) -> Option<serde_json::Value> {
        if self.entries.is_empty() {
            return None;
        }
        let mut args = serde_json::json!({ "entries": self.entries, "dest": PathArg::from(dest) });
        if let Some(pane) = pane {
            args["pane"] = serde_json::json!(pane);
        }
        Some(args)
    }

    /// What `when` reads of it: how many, whether all are folders or
    /// files, and their types. Nothing of where it is: a drop's menu is
    /// about what was dropped.
    fn when(&self) -> (crate::menu::SelectionCtx, SelectionTypes) {
        let ctx = crate::menu::SelectionCtx {
            count: self.entries.len(),
            all_dirs: self.types.iter().all(skwir_core::Typed::is_folder),
            all_files: !self.types.iter().any(skwir_core::Typed::is_folder),
            ..crate::menu::SelectionCtx::default()
        };
        (ctx, SelectionTypes::of(&self.types))
    }
}

/// What the keys held say a drop does, when they say, as each system's
/// file manager reads them: Ctrl copies, Shift moves, both link on Linux
/// and Windows; Finder's on a Mac, Option copies, Command moves, both make
/// a link (Finder's alias).
pub fn held(modifiers: gpui::Modifiers) -> Option<DropOp> {
    #[cfg(target_os = "macos")]
    let (copies, moves) = (modifiers.alt, modifiers.platform);
    #[cfg(not(target_os = "macos"))]
    let (copies, moves) = (modifiers.control, modifiers.shift);
    match (copies, moves) {
        (true, true) => Some(DropOp::Link),
        (true, false) => Some(DropOp::Copy),
        (false, true) => Some(DropOp::Move),
        (false, false) => None,
    }
}

/// The keys held decide; without them, `same_device` does (whether what is
/// dropped is on the destination's filesystem; `None` when not known,
/// which copies: nothing is taken from where it was by a guess).
pub fn drop_op(modifiers: gpui::Modifiers, same_device: Option<bool>) -> DropOp {
    held(modifiers).unwrap_or(if same_device == Some(true) {
        DropOp::Move
    } else {
        DropOp::Copy
    })
}

/// What a drag carries: only the pane it started in. Rows are made
/// draggable every frame, so the payload must cost nothing to build; the
/// selection it moves is read when the drag starts and when it drops.
#[derive(Clone, Copy, Debug)]
pub struct DragPayload {
    pub pane: PaneId,
}

/// The icon of the files a drag carries (`dragicon.rs`): drawn under the
/// pointer in the window, and handed to the compositor when the drag leaves
/// it, so crossing the window's edge changes nothing. Kept for the drag's
/// length: its view let go of it when the drag ended, however it ended
/// (`DragPreview::let_go`), and each icon that replaced it lets go of the
/// one before.
pub struct FilesIcon {
    icon: Arc<gpui::ExternalDragIcon>,
    image: Arc<RenderImage>,
}

/// The floating preview under the cursor: what is dragged, named, and for
/// files their icon above the name.
pub struct DragPreview {
    count: usize,
    label: String,
    position: Point<Pixels>,
    /// The files' icon and the point of it under the pointer.
    icon: Option<(Arc<RenderImage>, Point<Pixels>)>,
    /// What the files' icon draws, while an entry's icon is drawn for it:
    /// drawn again with each that arrives, in place of its glyph.
    look: Option<crate::dragicon::DragLook>,
    shell: Option<gpui::WeakEntity<Shell>>,
}

impl DragPreview {
    /// One thing dragged inside the window, under its name.
    pub fn named(label: String, position: Point<Pixels>) -> Self {
        DragPreview {
            count: 1,
            label,
            position,
            icon: None,
            look: None,
            shell: None,
        }
    }

    /// The entries' icons drawn since: the files' icon drawn again with
    /// them, in the window and for the compositor. Asked while drawing, so
    /// that the preview is drawn again when one arrives.
    fn take_icons(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(look), Some(shell)) = (self.look.as_mut(), self.shell.as_ref()) else {
            return;
        };
        if !look.take_icons(window, cx) {
            return;
        }
        let drawn = look.drawn();
        let name = dragged(self.count, &self.label, None);
        if let Ok(Some(icon)) = shell.update(cx, |shell, cx| {
            shell.show_files_icon(drawn, &name, window, cx)
        }) {
            self.icon = Some(icon);
        }
    }

    /// The drag ended, its view gone: dropped, cancelled, ended by the
    /// compositor, or with its window. What it drew goes with it, the
    /// atlas's tile too: a window that drew one is drawn afresh as a drag
    /// ends. Asked of the very icon this view shows, so a drag begun since
    /// keeps its own.
    fn let_go(&mut self, cx: &mut gpui::App) {
        let (Some(shell), Some((image, _))) = (self.shell.take(), self.icon.take()) else {
            return;
        };
        // A shell gone took its icon with it.
        let _ = shell.update(cx, |shell, cx| {
            if shell
                .files_icon
                .as_ref()
                .is_some_and(|kept| Arc::ptr_eq(&kept.image, &image))
                && let Some(last) = shell.files_icon.take()
            {
                tracing::trace!("the drag's picture let go of");
                cx.drop_image(last.image, None);
            }
        });
    }
}

/// What a drag of `count` things says, `label` the one taken's name: its
/// name, or how many; with a key held, what the drop will do (`held`).
/// The name is bare, as the views write names under a picture.
fn dragged(count: usize, label: &str, how: Option<DropOp>) -> String {
    let name = label.to_owned();
    match how {
        None if count == 1 => name,
        None => crate::format::items(count),
        Some(DropOp::Copy) => words!(
            dnd_copy_dragged = "{ $count ->
                [1] Copy { $name }
               *[other] Copy { $count } items
            }",
            count = count,
            name = name,
            note = "Under the files dragged while Ctrl is held: the drop copies them. name: the file's name, bare, as under a picture."
        )
        .say(),
        Some(DropOp::Move) => words!(
            dnd_move_dragged = "{ $count ->
                [1] Move { $name }
               *[other] Move { $count } items
            }",
            count = count,
            name = name,
            note = "Under the files dragged while Shift is held: the drop moves them. name: the file's name, bare, as under a picture."
        )
        .say(),
        Some(DropOp::Link) => words!(
            dnd_link_dragged = "{ $count ->
                [1] Link { $name }
               *[other] Link { $count } items
            }",
            count = count,
            name = name,
            note = "Under the files dragged while Ctrl and Shift are held: the drop makes a link to each. name: the file's name, bare, as under a picture."
        )
        .say(),
    }
}

impl Render for DragPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.take_icons(window, cx);
        let theme = cx.global::<Theme>().clone();
        // A key held says what the drop will do wherever it lands; without
        // one it depends on where, and the label does not guess.
        let text = dragged(self.count, &self.label, held(window.modifiers()));
        // The name under the icon as the grid writes names, and as the
        // compositor shows it once the drag leaves (`dragname.rs`). gpui
        // draws a drag's view on its own, outside the window's text style:
        // the name says its font itself (without a family gpui asks for
        // `.SystemUIFont`, a family Linux seldom has).
        let name = crate::dragname::Name::of(text, &theme, window, cx);
        let label = name.element(&theme);
        let Some((image, hotspot)) = &self.icon else {
            return div()
                .pl(self.position.x + px(12.))
                .pt(self.position.y + px(12.))
                .child(label);
        };
        // Where the compositor puts the same picture once the drag leaves:
        // the icon under the pointer as it was taken, the name centred
        // under it, wider than it or not.
        let size = image.size(0);
        let icon_width = px(size.width.0 as f32);
        let beyond = ((name.width(window) - icon_width) / 2.).max(px(0.));
        div().child(
            div()
                .absolute()
                .left(self.position.x - hotspot.x - beyond)
                .top(self.position.y - hotspot.y)
                .flex()
                .flex_col()
                .items_center()
                .gap(crate::sizes::sized(crate::dragname::GAP))
                .child(img(image.clone()).w(icon_width).h(px(size.height.0 as f32)))
                .child(label),
        )
    }
}

impl Shell {
    /// The paths of `pane`'s selection: what a drag from it carries.
    pub fn drag_paths(&self, pane: PaneId) -> Vec<PathBuf> {
        let ws = self.app.workspace.read();
        ws.pane(pane)
            .map(|pane| {
                pane.selection
                    .iter()
                    .filter_map(|id| pane.path_of(id))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The selection's paths, each with whether it opens as a folder, for a
    /// drag handed to the compositor.
    fn drag_files(&self, pane: PaneId) -> Vec<(PathBuf, bool)> {
        let ws = self.app.workspace.read();
        ws.pane(pane)
            .map(|pane| {
                pane.selection
                    .iter()
                    .filter_map(|id| {
                        let dir = pane.entry(id).is_some_and(skwir_core::Entry::is_dir);
                        Some((pane.path_of(id)?, dir))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Count and first name of `pane`'s selection, for the drag preview.
    fn drag_label(&self, pane: PaneId) -> (usize, String) {
        let ws = self.app.workspace.read();
        ws.pane(pane).map_or((0, String::new()), |pane| {
            let label = pane
                .selection
                .iter()
                .next()
                .and_then(|id| pane.entry(id))
                .map(|e| crate::views::entry::DrawnName::of(e.drawn_name()).to_string())
                .unwrap_or_default();
            (pane.selection.len(), label)
        })
    }

    /// `icon` as the files' icon: drawn under the pointer (the image and
    /// its point under it, returned), and, with `name` under it, handed to
    /// the compositor if the drag leaves the window (`dragname::picture`).
    /// The icon before it is drawn no more.
    fn show_files_icon(
        &mut self,
        icon: gpui::ExternalDragIcon,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Arc<RenderImage>, Point<Pixels>)> {
        if let Some(last) = self.files_icon.take() {
            cx.drop_image(last.image, Some(window));
        }
        let hotspot = point(px(icon.hotspot_x as f32), px(icon.hotspot_y as f32));
        let image = crate::thumbs::owned_render_image(icon.width, icon.height, icon.rgba.clone())?;
        let theme = cx.global::<Theme>().clone();
        let named = crate::dragname::Name::of(name.to_owned(), &theme, window, cx);
        let picture = crate::dragname::picture(&icon, &named, &theme, window, cx);
        self.files_icon = Some(FilesIcon {
            icon: Arc::new(picture),
            image: image.clone(),
        });
        Some((image, hotspot))
    }

    /// Whether `paths` are exactly this pane's current selection: a drag that
    /// left through the compositor and came back to us.
    fn is_own_drag(&self, paths: &[PathBuf]) -> bool {
        same_paths(&self.drag_paths(self.pane), paths)
    }

    /// Paths dropped onto `dest`, from another application or from our own
    /// compositor-level drag: our own selection as `drop_into` says, foreign
    /// paths as the keys held say, else asked (`ask_drop`, Copy ready) or
    /// copied.
    ///
    /// Only the own-drag check (a path comparison) runs here. Identifying the
    /// dropped entries stats every path, possibly on a sleeping disk, so a
    /// worker does, in their lane. What it found then runs as a drop from a
    /// pane does: the command with the entries named, its plan applied
    /// whole, a name taken there asked about (ADR-054).
    pub fn drop_paths_into(
        &mut self,
        paths: &[PathBuf],
        dest: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A dialog's window goes to what is dropped (ADR-144, 10).
        if self.dialog_takes_drop(paths, window, cx) {
            return;
        }
        if self.is_own_drag(paths) {
            self.drop_into(self.pane, dest, None, window, cx);
            return;
        }
        // A folder dropped on itself: no drop.
        if paths.iter().any(|p| p == dest) {
            return;
        }
        let paths: Vec<PathBuf> = paths
            .iter()
            .filter(|p| p.parent() != Some(dest))
            .cloned()
            .collect();
        if paths.is_empty() {
            return;
        }
        let dest = dest.to_path_buf();
        let modifiers = window.modifiers();
        let asks = held(modifiers).is_none() && self.drop_asks();
        let position = window.mouse_position();
        // Unasked, another application's files are copied.
        let how = drop_op(modifiers, None);
        // The drop belongs to the pane it landed on, whatever is active later.
        let pane = self.pane;
        self.off_thread(
            skwir_core::fs::reach::Reads::first(&paths),
            "drop-entries",
            move || Dropped::of_paths(&paths),
            move |shell, dropped, window, cx| {
                let Some(args) = dropped.args(&dest, Some(pane)) else {
                    shell.set_status(dropped_gone(), true, cx);
                    return;
                };
                if asks {
                    shell.ask_drop(position, &dropped, &dest, how, window, cx);
                } else {
                    shell.run(how.command(), args, window, cx);
                }
            },
            window,
            cx,
        );
    }

    /// Drop `from`'s selection into `dest`, as `how` or the keys held say,
    /// else asked (`ask_drop`) or as `drop_op` says. The pane the drag
    /// started in says what goes, whichever pane is active when it lands.
    /// Without a key the destination's filesystem says what an unasked
    /// drop does: asking it can block on a sleeping disk, so a worker does,
    /// and the keys and the pointer are read now, when the drop happens.
    pub fn drop_into(
        &mut self,
        from: PaneId,
        dest: &Path,
        how: Option<DropOp>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A dialog's window goes to what is dropped (ADR-144, 10).
        if self.chooser.is_some() {
            let paths = self.drag_paths(from);
            self.dialog_takes_drop(&paths, window, cx);
            return;
        }
        // A place dragged into a folder is copied there as its location
        // says (`Verbs::export`: a tag's, a folder of its files); files go
        // as files do.
        // Dropped back on the folder that holds them, or on a folder among
        // them (its own row): nothing to do.
        let home = {
            let ws = self.app.workspace.read();
            ws.pane(from).is_some_and(|p| {
                let location = skwir_core::Location::from_path(dest);
                !p.selection.is_empty()
                    && (p.selection.iter().all(|id| p.holder(id) == Some(&location))
                        || p.selection
                            .iter()
                            .any(|id| p.path_of(id).as_deref() == Some(dest)))
            })
        };
        if home {
            return;
        }
        let (places, files) = {
            let ws = self.app.workspace.read();
            ws.pane(from).map_or((Vec::new(), 0), |p| {
                let places: Vec<skwir_core::Location> = p
                    .selection
                    .iter()
                    .filter_map(|id| p.location_of(id))
                    .collect();
                (
                    places,
                    p.selection.iter().filter(|id| !id.is_place()).count(),
                )
            })
        };
        // What a place gives a folder is a plan reviewed already: a drop
        // with places in it is not asked about.
        let ask = places.is_empty() && self.drop_asks();
        for place in places {
            if let Some(export) = self.app.verbs(&place).export {
                let mut args = export.args.clone();
                if !args.is_object() {
                    args = serde_json::json!({});
                }
                args["dest"] = serde_json::json!(PathArg::from(dest));
                self.run(&export.name, args, window, cx);
            }
        }
        if files == 0 {
            return;
        }
        let modifiers = window.modifiers();
        // What was dropped, named now: the selection may change before a
        // worker answers or the user does, and a command handed no
        // entries acts on the selection of its moment (`App::targets`).
        let dropped = self.dropped_from(from);
        let Some(args) = dropped.args(dest, Some(from)) else {
            return;
        };
        // Said (Shift+F5, Shift+F6), or by the keys held.
        if let Some(how) = how.or_else(|| held(modifiers)) {
            return self.run(how.command(), args, window, cx);
        }
        let asked = ask.then(|| (dropped, window.mouse_position()));
        let devices: std::collections::HashSet<u64> = {
            let ws = self.app.workspace.read();
            ws.pane(from)
                .map(|p| p.selection.iter().map(|id| id.file.dev).collect())
                .unwrap_or_default()
        };
        let dest = dest.to_path_buf();
        let dest_dir = dest.clone();
        self.off_thread(
            fs::reach::Reads::path(&dest),
            "drop-device",
            move || fs::stat::id_of(&dest).map(|id| id.dev),
            move |shell, dev, window, cx| {
                let same = dev.map(|dev| devices.len() == 1 && devices.contains(&dev));
                let how = drop_op(modifiers, same);
                match asked {
                    Some((dropped, position)) => {
                        shell.ask_drop(position, &dropped, &dest_dir, how, window, cx);
                    }
                    None => shell.run(how.command(), args, window, cx),
                }
            },
            window,
            cx,
        );
    }

    /// Whether a drop with no key held asks what it does
    /// (`core.drop_asks`).
    fn drop_asks(&self) -> bool {
        self.app
            .settings
            .get(skwir_core::settings::DROP_ASKS)
            .unwrap_or(true)
    }

    /// What a drag from `from` drops: its selection, and what each entry
    /// is, read now.
    fn dropped_from(&self, from: PaneId) -> Dropped {
        let types = {
            let ws = self.app.workspace.read();
            ws.pane(from)
                .map(|p| {
                    p.selection
                        .iter()
                        .filter(|id| !id.is_place())
                        .filter_map(|id| p.entry(id))
                        .map(skwir_core::Entry::typed)
                        .collect()
                })
                .unwrap_or_default()
        };
        Dropped {
            entries: self.app.selected_refs(from),
            types,
        }
    }

    /// Ask what `dropped` in `dest` does: a menu at `position` of Move,
    /// Copy and Link Here, each beside the keys that do it unasked
    /// (Dolphin's, which teach them), what plugins offer for what was
    /// dropped (the registry's `drop` items whose `when` holds for it),
    /// then Cancel. The row of what the drop would do unasked (`usual`)
    /// is highlighted, so Enter does what it always did. Each row is a
    /// command with the entries and the folder named (`entries`, `dest`),
    /// so what runs is what was dropped.
    pub fn ask_drop(
        &mut self,
        position: Point<Pixels>,
        dropped: &Dropped,
        dest: &Path,
        usual: DropOp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entries = &dropped.entries;
        let Some(args) = dropped.args(dest, None) else {
            return;
        };
        let (ctx, types) = dropped.when();
        let mut offered: Vec<MenuItem> = self
            .app
            .registry
            .menus
            .all()
            .into_iter()
            .filter(|item| {
                item.menu == "drop" && crate::menu::when_holds(item.when.as_deref(), ctx, &types)
            })
            .map(|item| MenuItem {
                command: item
                    .command
                    .clone()
                    .with("entries", entries)
                    .with("dest", PathArg::from(dest)),
                ..item
            })
            .collect();
        offered.sort_by_key(|item| item.order);
        let mut items: Vec<MenuItem> = DropOp::ALL
            .iter()
            .zip(0..)
            .map(|(how, order)| {
                MenuItem::new(
                    "drop",
                    how.title(),
                    how.icon(),
                    order,
                    Invocation::with_args(how.command(), &args),
                )
            })
            .collect();
        items.extend(offered);
        items.push(MenuItem::new(
            "drop",
            words!(
                dnd_cancel = "Cancel",
                note = "The last item of the menu a drop asks with: drop nothing."
            ),
            "close",
            900,
            Invocation::new("ui.menu_close"),
        ));
        // Each row the window keeps (`open_menu`) beside the keys of what
        // it does, the usual one lit: told by its command, never by where
        // it stood before the rows were kept.
        let drop_of = |item: &MenuItem| {
            DropOp::ALL
                .iter()
                .copied()
                .find(|how| item.command == Invocation::with_args(how.command(), &args))
        };
        if let Some(menu) = self.open_menu(position, items, window, cx) {
            menu.keys = menu
                .items
                .iter()
                .map(|item| drop_of(item).map(|how| crate::keymap::display_keys(how.keys())))
                .collect();
            menu.highlighted = menu
                .items
                .iter()
                .position(|item| drop_of(item) == Some(usual));
        }
    }

    /// The selection offered to the folder the other pane shows, from the
    /// keyboard (Shift+F7): the menu a drop asks with (`ask_drop`), hung
    /// from the cursor's row, Copy lit. What plugins offer for what is
    /// sent is there too: Extract Here for an archive. Elsewhere than a
    /// folder (a tag's place), as a drop there does.
    pub fn ask_other_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(other) = self.other_pane() else {
            self.set_status(
                words!(
                    dnd_no_other_pane = "There is no other pane: split the window first",
                    note = "Said when the selection is offered to the other pane (Shift+F7) while the window shows one pane."
                ),
                false,
                cx,
            );
            return;
        };
        let Some(dest) = self.pane_folder(other) else {
            self.give_to_pane(self.pane, other, None, window, cx);
            return;
        };
        let dropped = self.dropped_from(self.pane);
        if dropped.entries.is_empty() {
            return;
        }
        if let Some(ix) = self.cursor_index() {
            self.with_view(|v, _| v.scroll_to(ix));
        }
        self.ask_drop(Point::default(), &dropped, &dest, DropOp::Copy, window, cx);
        let pane = self.pane;
        if let Some(menu) = &mut self.menu {
            menu.keyboard = Some(crate::menu::KeyboardAnchor::new(
                crate::menu::MenuHost::Pane(pane),
            ));
        }
    }

    /// `from`'s selection given to what pane `to` shows, as a drag onto
    /// it does and Shift+F5 and Shift+F6 do: into its folder, or to its
    /// location as its provider says a drop means there (`Verbs::drop`: a
    /// tag's gives its tag). `how` says copy or move; `None` lets the keys
    /// held decide, as a drag does.
    pub fn give_to_pane(
        &mut self,
        from: PaneId,
        to: PaneId,
        how: Option<DropOp>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(dest) = self.pane_folder(to) {
            self.drop_into(from, &dest, how, window, cx);
            return;
        }
        let taken = self
            .app
            .pane_location(to)
            .is_some_and(|place| self.drop_on_place(from, &place, how, window, cx));
        if !taken {
            self.set_status(cannot_drop_here(), true, cx);
        }
    }

    /// The folder `pane` shows, if it is one.
    pub fn pane_folder(&self, pane: PaneId) -> Option<PathBuf> {
        let ws = self.app.workspace.read();
        ws.pane(pane)
            .and_then(|p| p.location().and_then(skwir_core::Location::path))
    }

    /// Paths dropped onto the file area: into the current directory.
    pub fn drop_external(
        &mut self,
        paths: &[PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A dialog's window goes to what is dropped (ADR-144, 10).
        if self.dialog_takes_drop(paths, window, cx) {
            return;
        }
        let Some(dest) = self.pane_folder(self.pane) else {
            // A location that takes files (a tag's) says what a drop does.
            let shown = self.app.pane_location(self.pane);
            if !shown.is_some_and(|place| self.drop_paths_on_place(paths, &place, window, cx)) {
                self.set_status(cannot_drop_here(), true, cx);
            }
            return;
        };
        self.drop_paths_into(paths, &dest, window, cx);
    }

    /// Files another program will write where they are dropped (issue
    /// #28), dropped beside a pane's rows: into the folder it shows. A
    /// place that is no folder takes none: they exist nowhere yet.
    pub fn drop_promised_external(
        &mut self,
        promised: &PromisedFiles,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(dest) = self.pane_folder(self.pane) else {
            self.set_status(cannot_drop_here(), true, cx);
            return;
        };
        self.drop_promised_into(promised, &dest, window, cx);
    }

    /// Have the files another program offers written into `dest` (issue
    /// #28, ADR-161): KDE's Ark asked over the bus to extract them there,
    /// as Dolphin asks it, or the platform's protocol made to write them
    /// (X11's direct save, a Mac's file promises, Windows' virtual files),
    /// each under a name nothing there holds. Asked now, while the drop is
    /// dispatched: the source lets go of them once it ends. What the
    /// platform wrote is selected once listed; what Ark extracts arrives
    /// in its own time. Neither is a plan of Skwir's: another program
    /// writes the files, and Undo has nothing to take back. A dialog's
    /// window takes no file that exists nowhere.
    pub fn drop_promised_into(
        &mut self,
        promised: &PromisedFiles,
        dest: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.chooser.is_some() {
            self.set_status(cannot_drop_here(), true, cx);
            return;
        }
        let pane = self.pane;
        let dest = dest.to_path_buf();
        match promised.keeper() {
            PromiseKeeper::Ark { service, path } => {
                let (service, object, folder) =
                    (service.to_string(), path.to_string(), dest.clone());
                self.off_thread(
                    skwir_core::fs::reach::Reads::path(&dest),
                    "ark-extract",
                    move || skwir_platform::ark::extract_into(&service, &object, &folder),
                    |shell, asked, _, cx| {
                        if let Err(error) = asked {
                            shell.set_status(Words::of_error(error), true, cx);
                        }
                    },
                    window,
                    cx,
                );
            }
            PromiseKeeper::Platform(promise) => {
                let name_for: gpui::NameFor =
                    Arc::new(|folder: &Path, name: &std::ffi::OsStr| free_path(folder, name));
                let written = promise.write_into(dest.clone(), name_for);
                cx.spawn_in(window, async move |shell, cx| {
                    let written = written.await;
                    shell
                        .update(cx, |shell, cx| {
                            // Listed already, maybe: the next sync looks.
                            shell.select_arrived(pane, &dest, &written.written);
                            if !written.failed.is_empty() {
                                let why: Vec<String> =
                                    written.failed.iter().map(|e| format!("{e:#}")).collect();
                                tracing::debug!("not written where dropped: {why:?}");
                                shell.set_status(not_written(&dest, why.join("; ")), true, cx);
                            }
                            cx.notify();
                        })
                        .ok();
                })
                .detach();
            }
        }
    }
}

/// Why what another program was to write where it was dropped is not
/// there, all of it or some: the platform's words, in English, in Skwir's
/// sentence.
fn not_written(folder: &Path, why: String) -> Words {
    words!(
        dnd_promise_not_written = "What was dropped was not written into { $folder }: { $error }",
        folder = skwir_core::words::Folder::of(folder),
        error = why,
        note = "Said when files another program offered to write where they were dropped (an archive's entries, an attachment) were not written. folder: where they were dropped; error: why, in English."
    )
}

/// Where a file another program writes into `folder` under `name` goes: at
/// that name where nothing holds it, else beside it as what is made there
/// (`name (2).ext`, `op::clash::kept_name`). A name that is no single name
/// (a separator, `..`) goes nowhere outside the folder: its last part is
/// taken. Reads the folder: called off the window's thread.
fn free_path(folder: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let name = Path::new(name)
        .file_name()
        .map_or_else(|| std::ffi::OsString::from("dropped"), ToOwned::to_owned);
    let taken = |name: &std::ffi::OsStr| std::fs::symlink_metadata(folder.join(name)).is_ok();
    if !taken(&name) {
        return folder.join(name);
    }
    folder.join(skwir_core::op::clash::kept_name(&name, "", false, taken))
}

/// Whether `dropped` are exactly `own`, a selection's paths (each once), in
/// any order. A drag of a hundred thousand files comes back as many paths:
/// each looked up in a set, never searched for in the others.
fn same_paths(own: &[PathBuf], dropped: &[PathBuf]) -> bool {
    if own.is_empty() || own.len() != dropped.len() {
        return false;
    }
    let dropped: std::collections::HashSet<&Path> = dropped.iter().map(PathBuf::as_path).collect();
    own.iter().all(|p| dropped.contains(p.as_path()))
}

/// Make a row or cell of `pane` draggable. Every row is, selected or not:
/// GPUI only starts a drag from an element that had a drag listener when it
/// was pressed, and the press is what selects the row. What the drag
/// carries (paths, label, icon) is built when it starts, not per frame.
pub fn draggable(el: Stateful<Div>, pane: PaneId, cx: &mut Context<Shell>) -> Stateful<Div> {
    let shell = cx.weak_entity();
    let files = shell.clone();
    el.on_drag(
        DragPayload { pane },
        move |p: &DragPayload, position, window, cx| {
            let pane = p.pane;
            let ink = {
                let theme = cx.global::<Theme>();
                crate::icons::Ink::of(theme, theme.text_muted)
            };
            let ((count, label), icon, look) = shell
                .update(cx, |shell, cx| {
                    // A drag is not the click that collapses a
                    // multi-selection: the row pressed is the one it took.
                    let grabbed = shell
                        .press_collapse
                        .take()
                        .and_then(|(at, id)| (at == pane).then_some(id));
                    let label = shell.drag_label(pane);
                    let mut look = shell.drag_look(pane, grabbed, ink);
                    let name = dragged(label.0, &label.1, None);
                    let icon = shell.show_files_icon(look.drawn(), &name, window, cx);
                    let waits = look.cards.iter().any(|card| card.coming.is_some());
                    (label, icon, waits.then_some(look))
                })
                .unwrap_or_default();
            cx.new(|cx| {
                cx.on_release(|preview: &mut DragPreview, cx| preview.let_go(cx))
                    .detach();
                DragPreview {
                    count,
                    label,
                    position,
                    icon,
                    look,
                    shell: Some(shell.clone()),
                }
            })
        },
    )
    // Out of the window, the drag is the compositor's (gpui hands it over
    // as it leaves), under the same icon: other applications take the
    // files, and brought back it is this drag again.
    .external_drag_payload(move |p: &DragPayload, _, cx| {
        let shell = files.upgrade()?;
        let shell = shell.read(cx);
        let files = shell.drag_files(p.pane);
        let files = gpui::FileDragPaths::new(files);
        let files = match &shell.files_icon {
            Some(icon) => files.with_icon(icon.icon.clone()),
            None => files,
        };
        (!files.entries().is_empty()).then_some(gpui::ExternalDragPayload::Files(files))
    })
}

/// While files are dragged, from a pane or from another application, a
/// drop target hides what is behind it from the pointer
/// (`block_mouse_except_scroll`): only the destination under the pointer
/// is marked, never the area holding it as well (a pane, a column, the
/// sidebar), whose own drop is its background's; the wheel still scrolls
/// it. Other drags (an edge, a tab, a place moved) pass it by, so their
/// release is heard behind it (gpui patch 0046).
pub fn marked_alone<E: InteractiveElement>(el: E, cx: &gpui::App) -> E {
    if cx.has_active_drag_of::<DragPayload>()
        || cx.has_active_drag_of::<ExternalPaths>()
        || cx.has_active_drag_of::<PromisedFiles>()
    {
        el.block_mouse_except_scroll()
    } else {
        el
    }
}

/// Make an element a drop target into `dir`, for in-window drags and for
/// compositor drags (from other applications, or our own that went external).
pub fn droppable_dir<E: InteractiveElement>(el: E, dir: PathBuf, cx: &mut Context<Shell>) -> E {
    let theme = cx.global::<Theme>().clone();
    let (tint, edge) = (theme.drop_target, theme.accent);
    let dir2 = dir.clone();
    let dir3 = dir.clone();
    marked_alone(el, cx)
        .drag_over::<DragPayload>(move |s, _, _, _| s.bg(tint).border_color(edge))
        .on_drop(cx.listener(move |this, payload: &DragPayload, window, cx| {
            this.drop_into(payload.pane, &dir, None, window, cx);
        }))
        .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(tint).border_color(edge))
        .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
            this.drop_paths_into(paths.paths(), &dir2, window, cx);
        }))
        // Files another program writes where they are dropped (issue #28).
        .drag_over::<PromisedFiles>(move |s, _, _, _| s.bg(tint).border_color(edge))
        .on_drop(
            cx.listener(move |this, promised: &PromisedFiles, window, cx| {
                this.drop_promised_into(promised, &dir3, window, cx);
            }),
        )
}

/// Make an element a drop target onto `application`, a Mac's application
/// (a package, ADR-158): what is dropped on it opens with it, for in-window
/// drags and for compositor drags. Nothing goes into it.
pub fn droppable_application<E: InteractiveElement>(
    el: E,
    application: PathBuf,
    cx: &mut Context<Shell>,
) -> E {
    let theme = cx.global::<Theme>().clone();
    let (tint, edge) = (theme.drop_target, theme.accent);
    let application2 = application.clone();
    marked_alone(el, cx)
        .drag_over::<DragPayload>(move |s, _, _, _| s.bg(tint).border_color(edge))
        .on_drop(cx.listener(move |this, payload: &DragPayload, window, cx| {
            cx.stop_propagation();
            this.drop_on_application(payload.pane, &application, window, cx);
        }))
        .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(tint).border_color(edge))
        .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
            cx.stop_propagation();
            this.drop_paths_on_application(paths.paths(), &application2, window, cx);
        }))
}

/// Make an element a drop target onto `place`, a location that is no
/// folder but takes files (`Verbs::drop`: a tag's gives them its tag),
/// for in-window drags and for compositor drags.
pub fn droppable_place<E: InteractiveElement>(
    el: E,
    place: skwir_core::Location,
    cx: &mut Context<Shell>,
) -> E {
    let theme = cx.global::<Theme>().clone();
    let (tint, edge) = (theme.drop_target, theme.accent);
    let place2 = place.clone();
    marked_alone(el, cx)
        .drag_over::<DragPayload>(move |s, _, _, _| s.bg(tint).border_color(edge))
        .on_drop(cx.listener(move |this, payload: &DragPayload, window, cx| {
            cx.stop_propagation();
            this.drop_on_place(payload.pane, &place, None, window, cx);
        }))
        .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(tint).border_color(edge))
        .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
            cx.stop_propagation();
            this.drop_paths_on_place(paths.paths(), &place2, window, cx);
        }))
}

impl Shell {
    /// `from`'s selection dropped on `application` (a package, ADR-158):
    /// handed to it (`open` with `with`), never moved into it. A dialog's
    /// window goes to what is dropped (ADR-144, 10).
    pub fn drop_on_application(
        &mut self,
        from: PaneId,
        application: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.chooser.is_some() {
            let paths = self.drag_paths(from);
            return self.dialog_takes_drop(&paths, window, cx);
        }
        let entries = self.app.selected_refs(from);
        if entries.is_empty() || entries.iter().all(|e| e.path == application) {
            return false;
        }
        let args = serde_json::json!({
            "entries": entries,
            "with": PathArg::from(application),
        });
        self.run("open", args, window, cx);
        true
    }

    /// Paths from another application dropped on `application`: who each
    /// is, read on a worker in their lane, then handed to it.
    pub fn drop_paths_on_application(
        &mut self,
        paths: &[PathBuf],
        application: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.dialog_takes_drop(paths, window, cx) {
            return true;
        }
        if self.is_own_drag(paths) {
            return self.drop_on_application(self.pane, application, window, cx);
        }
        let paths = paths.to_vec();
        let application = application.to_path_buf();
        self.off_thread(
            skwir_core::fs::reach::Reads::first(&paths),
            "drop-on-application",
            move || {
                let entries: Vec<EntryRef> = paths.iter().filter_map(EntryRef::from_path).collect();
                entries
            },
            move |shell, entries, window, cx| {
                // None named would take the selection.
                if entries.is_empty() {
                    shell.set_status(dropped_gone(), true, cx);
                    return;
                }
                let args = serde_json::json!({
                    "entries": entries,
                    "with": PathArg::from(application.as_path()),
                });
                shell.run("open", args, window, cx);
            },
            window,
            cx,
        );
        true
    }

    /// `from`'s selection dropped on `place`, a location that is no
    /// folder: what its provider says a drop means there (`Verbs::drop`),
    /// told whether the files move (not with Ctrl: a tag's then takes
    /// them out of the one they were dragged from). Returns whether
    /// `place` takes drops. The trash keeps files, not copies of them
    /// (`Verbs::restore`): a copy asked for (Shift+F5) is refused there,
    /// while a drag puts them in the trash whatever keys are held, as
    /// every file manager's Trash takes one.
    pub fn drop_on_place(
        &mut self,
        from: PaneId,
        place: &skwir_core::Location,
        how: Option<DropOp>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A dialog's window goes to what is dropped (ADR-144, 10).
        if self.chooser.is_some() {
            let paths = self.drag_paths(from);
            return self.dialog_takes_drop(&paths, window, cx);
        }
        let verbs = self.app.verbs(place);
        let Some(drop) = verbs.drop else {
            return false;
        };
        if verbs.restore.is_some() && how.is_some_and(|how| how != DropOp::Move) {
            self.set_status(
                words!(
                    dnd_not_copied_to_trash = "Files cannot be copied to the trash: move them there instead",
                    note = "Said when files are dropped on the Trash with the keys that copy or link them."
                ),
                true,
                cx,
            );
            return true;
        }
        // Where the files come from, when it is not the place the pane
        // shows: a folder or a place opened in it (a board's column), which
        // a move takes them out of.
        let held = {
            let ws = self.app.workspace.read();
            ws.pane(from).and_then(|p| {
                let first = p.selection.iter().next()?;
                let holder = p.holder(first)?.clone();
                Some((p.location() == Some(&holder), holder))
            })
        };
        if held.as_ref().is_some_and(|(_, holder)| holder == place) {
            // Back where it came from.
            return true;
        }
        // What the drop says goes only where its command takes it: a
        // tag's drop is told whether the files move and from where, the
        // trash's and the shelf's take the files alone, and an argument a
        // command does not take is refused (`CommandSpec::accepts`).
        let spec = self.app.commands.get(&drop.name);
        let takes = |name: &str| spec.as_ref().is_some_and(|spec| spec.accepts(name));
        let mut drop = drop.clone();
        if takes("pane") {
            drop = drop.with("pane", from);
        }
        if takes("move") {
            drop = drop.with(
                "move",
                how.map_or(
                    !matches!(
                        crate::dnd::held(window.modifiers()),
                        Some(DropOp::Copy | DropOp::Link)
                    ),
                    |how| how == DropOp::Move,
                ),
            );
        }
        if let Some((false, holder)) = held
            && takes("from")
        {
            drop = drop.with("from", holder.to_string());
        }
        self.run(&drop.name, drop.args, window, cx);
        true
    }

    /// Paths from another application (or our own drag back through the
    /// compositor) dropped on `place`, as `drop_on_place`.
    pub fn drop_paths_on_place(
        &mut self,
        paths: &[PathBuf],
        place: &skwir_core::Location,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A dialog's window goes to what is dropped (ADR-144, 10).
        if self.dialog_takes_drop(paths, window, cx) {
            return true;
        }
        if self.is_own_drag(paths) {
            return self.drop_on_place(self.pane, place, None, window, cx);
        }
        let Some(drop) = self.app.verbs(place).drop else {
            return false;
        };
        // Who each is, read from the disk on a worker in their lane, as a
        // drop into a folder reads them.
        let paths = paths.to_vec();
        self.off_thread(
            skwir_core::fs::reach::Reads::first(&paths),
            "drop-on-place",
            move || {
                let entries: Vec<EntryRef> = paths.iter().filter_map(EntryRef::from_path).collect();
                entries
            },
            move |shell, entries, window, cx| {
                // None named would take the selection.
                if entries.is_empty() {
                    shell.set_status(dropped_gone(), true, cx);
                    return;
                }
                let mut args = drop.args.clone();
                if !args.is_object() {
                    args = serde_json::json!({});
                }
                args["entries"] = serde_json::json!(entries);
                shell.run(&drop.name, args, window, cx);
            },
            window,
            cx,
        );
        true
    }
}

/// Make an entry's row take what a dragged place gives files (a tag's
/// pill gives its tag): the row's entry, or the pane's selection when the
/// row is in it, as a drop of files acts on the selection.
pub fn takes_gifts<E: InteractiveElement>(
    el: E,
    pane: PaneId,
    id: EntryId,
    cx: &mut Context<Shell>,
) -> E {
    let theme = cx.global::<Theme>().clone();
    let (tint, edge) = (theme.drop_target, theme.accent);
    el.drag_over::<crate::sidebar::PlaceDrag>(move |s, drag, _, _| {
        if drag.gives.is_some() {
            s.bg(tint).border_color(edge)
        } else {
            s
        }
    })
    .on_drop(
        cx.listener(move |this, drag: &crate::sidebar::PlaceDrag, window, cx| {
            if let Some(gives) = &drag.gives {
                cx.stop_propagation();
                this.with_pane(pane, |this| this.give(gives, id, window, cx));
            }
        }),
    )
}

/// Make a row of an entry that is not the pane's (a column of the folders
/// above) take what a dragged place gives files, for that entry alone.
pub fn takes_gift_for<E: InteractiveElement>(
    el: E,
    entry: skwir_core::op::EntryRef,
    cx: &mut Context<Shell>,
) -> E {
    let theme = cx.global::<Theme>().clone();
    let (tint, edge) = (theme.drop_target, theme.accent);
    el.drag_over::<crate::sidebar::PlaceDrag>(move |s, drag, _, _| {
        if drag.gives.is_some() {
            s.bg(tint).border_color(edge)
        } else {
            s
        }
    })
    .on_drop(
        cx.listener(move |this, drag: &crate::sidebar::PlaceDrag, window, cx| {
            if let Some(gives) = &drag.gives {
                cx.stop_propagation();
                let mut args = gives.args.clone();
                args["entries"] = serde_json::json!([entry]);
                this.run(&gives.name, args, window, cx);
            }
        }),
    )
}

impl Shell {
    /// Run `gives` (a place's `drop`) for entry `id` of the current pane,
    /// or for its selection when the entry is in it.
    fn give(
        &mut self,
        gives: &skwir_core::command::Invocation,
        id: EntryId,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) {
        let pane = self.pane;
        let target = {
            let ws = self.app.workspace.read();
            let Some(p) = ws.pane(pane) else { return };
            // Gone since it was drawn: nothing to give to.
            let Some(entry) = p.entry(id) else {
                return;
            };
            if p.selection.contains(id) {
                None
            } else {
                let only = entry.is_only_name();
                p.path_of(id)
                    .map(|path| skwir_core::op::EntryRef::new(id.file, path).with_only_name(only))
            }
        };
        let mut args = gives.args.clone();
        match target {
            Some(entry) => args["entries"] = serde_json::json!([entry]),
            None => args["pane"] = serde_json::json!(pane),
        }
        self.run(&gives.name, args, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_back_is_its_own_selection_in_any_order() {
        let paths = |names: &[&str]| -> Vec<PathBuf> {
            names.iter().map(|n| Path::new("/data").join(n)).collect()
        };
        let own = paths(&["a b.txt", "it's", "notes"]);
        assert!(same_paths(&own, &paths(&["notes", "a b.txt", "it's"])));
        assert!(!same_paths(&own, &paths(&["notes", "a b.txt"])));
        assert!(!same_paths(&own, &paths(&["notes", "a b.txt", "other"])));
        assert!(!same_paths(&paths(&["a", "b"]), &paths(&["a", "a"])));
        assert!(!same_paths(&[], &[]));
        // A hundred thousand, as many as a big folder selected whole: one
        // pass, where searching each in the others took minutes.
        let many: Vec<PathBuf> = (0..100_000)
            .map(|i| PathBuf::from(format!("/data/file {i}.png")))
            .collect();
        let back: Vec<PathBuf> = many.iter().rev().cloned().collect();
        assert!(same_paths(&many, &back));
    }

    #[test]
    fn keys_decide_a_drop_and_the_filesystem_decides_without_them() {
        let none = gpui::Modifiers::default();
        // The system's copy key, and its move key: Ctrl and Shift, a Mac's
        // Option and Command.
        let (ctrl, shift) = if cfg!(target_os = "macos") {
            (
                gpui::Modifiers {
                    alt: true,
                    ..Default::default()
                },
                gpui::Modifiers {
                    platform: true,
                    ..Default::default()
                },
            )
        } else {
            (
                gpui::Modifiers {
                    control: true,
                    ..Default::default()
                },
                gpui::Modifiers {
                    shift: true,
                    ..Default::default()
                },
            )
        };
        let both = gpui::Modifiers {
            control: ctrl.control,
            alt: ctrl.alt,
            shift: shift.shift,
            platform: shift.platform,
            ..Default::default()
        };
        // Ctrl alone on a Mac is no copy: Finder's Option is.
        if cfg!(target_os = "macos") {
            let control = gpui::Modifiers {
                control: true,
                ..Default::default()
            };
            assert_eq!(held(control), None);
        }
        assert_eq!(drop_op(none, Some(true)), DropOp::Move);
        assert_eq!(drop_op(none, Some(false)), DropOp::Copy);
        // Not known: nothing is taken from where it was by a guess.
        assert_eq!(drop_op(none, None), DropOp::Copy);
        assert_eq!(drop_op(ctrl, Some(true)), DropOp::Copy);
        assert_eq!(drop_op(shift, Some(false)), DropOp::Move);
        assert_eq!(drop_op(shift, None), DropOp::Move);
        assert_eq!(drop_op(both, Some(true)), DropOp::Link);
        // No key held: nothing said, the drop asks or decides.
        assert_eq!(held(none), None);
        // What the menu says each row's keys are is what they do.
        for how in DropOp::ALL {
            let keys = crate::keymap::parse_keystroke(&format!("{}-a", how.keys())).unwrap();
            assert_eq!(held(keys.modifiers), Some(how), "{how:?}");
        }
    }

    /// A drop's items ask what was dropped, by name, a folder by what it
    /// is: an archive offers Extract Here, a text or a folder named like
    /// an archive does not.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_drops_menu_reads_what_was_dropped() {
        let dropped = |types: &[(&str, bool)]| Dropped {
            entries: Vec::new(),
            types: types
                .iter()
                .map(|(name, folder)| {
                    if *folder {
                        skwir_core::Typed::Inode("inode/directory")
                    } else {
                        skwir_core::Typed::Name((*name).into())
                    }
                })
                .collect(),
        };
        let holds = |dropped: &Dropped, when: &str| {
            let (ctx, types) = dropped.when();
            crate::menu::when_holds(Some(when), ctx, &types)
        };
        let archives = "kind:archive|kind:application/x-cd-image";
        assert!(holds(&dropped(&[("it's photos.zip", false)]), archives));
        assert!(holds(
            &dropped(&[("a.tar.gz", false), ("b.7z", false)]),
            archives
        ));
        assert!(holds(&dropped(&[("disc.iso", false)]), archives));
        assert!(!holds(&dropped(&[("notes.txt", false)]), archives));
        assert!(!holds(
            &dropped(&[("a.zip", false), ("notes.txt", false)]),
            archives
        ));
        assert!(!holds(&dropped(&[("not an archive.zip", true)]), archives));
    }

    /// What a drop runs names what was dropped: the command takes those
    /// entries, whatever the pane selects by the time it runs (here,
    /// nothing). Nothing named runs nothing, since a command handed no
    /// entries takes the selection.
    #[test]
    fn a_drop_runs_on_what_was_dropped() {
        let base = scratch("named");
        let (src, dest) = (base.join("from"), base.join("into ‘here’"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        let file = src.join("it's a file.txt");
        std::fs::write(&file, b"hello").unwrap();
        let config = base.join("config");
        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(&config)).unwrap();
        let dropped = Dropped::of_paths(std::slice::from_ref(&file));
        let args = dropped.args(&dest, Some(PaneId(7))).expect("named");
        assert_eq!(args["pane"], 7);
        let args = dropped.args(&dest, None).expect("named");
        let outcome = app.dispatch(&Invocation::with_args("copy", &args)).unwrap();
        let skwir_core::command::Outcome::Plan(plan) = outcome else {
            panic!("a plan");
        };
        assert_eq!(plan.steps.len(), 1);
        assert!(matches!(
            plan.steps[0].describe(),
            skwir_core::op::Change::Copy { from, .. } if from == file
        ));
        assert!(Dropped::default().args(&dest, None).is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A scratch tree under the user's cache, never `/tmp` (see AGENTS.md).
    fn scratch(name: &str) -> PathBuf {
        // Windows' (and Wine's) home is its user's profile.
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let base = PathBuf::from(home.expect("home"))
            .join(".cache")
            .join("skwir-tests")
            .join(format!("dnd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("scratch");
        base
    }

    /// Another application's files dropped run the command a drop from a
    /// pane runs: a path gone drops nothing, and a name taken where they
    /// go is asked about (ADR-054), never refused whole nor replaced.
    #[test]
    fn dropped_paths_ask_what_becomes_of_a_name_taken() {
        let base = scratch("plan");
        let (src, dest) = (base.join("from"), base.join("into"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        let file = src.join("it's a file.txt");
        std::fs::write(&file, b"hello").unwrap();
        let taken = dest.join("it's a file.txt");
        std::fs::write(&taken, b"other contents").unwrap();
        let gone = Dropped::of_paths(&[src.join("not there ‘any more’")]);
        assert!(gone.args(&dest, None).is_none());

        let app = skwir_core::App::new(skwir_core::app::AppConfig::ephemeral(base.join("config")))
            .unwrap();
        app.set_window_shown();
        let args = Dropped::of_paths(std::slice::from_ref(&file))
            .args(&dest, None)
            .expect("named");
        let outcome = app.dispatch(&Invocation::with_args("copy", &args)).unwrap();
        let skwir_core::command::Outcome::Plan(plan) = outcome else {
            panic!("a plan");
        };
        app.apply_whole(plan);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let asked = loop {
            let asked = app.take_clash_questions();
            if !asked.is_empty() {
                break asked;
            }
            assert!(std::time::Instant::now() < deadline, "never asked");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(asked.len(), 1);
        assert_eq!(std::fs::read(&taken).unwrap(), b"other contents");
        drop(app);
        let _ = std::fs::remove_dir_all(&base);
    }
}
