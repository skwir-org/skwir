# Working on Skwir

Skwir is an experimental file manager in Rust with a GPU-accelerated UI
(gpui): a small core, everything else a plugin, driven alike by people,
scripts and AI agents. This file is the context every contributor, human
or model, needs before touching the code. Read it once, fully. Before
working in an area, also read that area's rules (see
[Area rules](#area-rules)): they are as binding as this file.

## Where to look

- `docs/PLAN.md`: phases, gates, current status, recorded deviations and
  what is left. It also describes planned work: check the source before
  assuming a crate, command or API exists. `docs/STATUS-LOG.md` is the
  dated record behind it: what was built, measured and checked.
- `docs/adr/`: decisions that closed a door ([index](docs/adr/README.md)).
  ADR-000 holds the principles and budgets.
- `docs/invariants/`: the binding rules of each area.
- `CLAUDE.md` includes this file; put shared contributor guidance here.

## Privacy and fixtures

- Never add personally identifying information to the repository: tests,
  docs, screenshots, captured logs, commit messages. Paths and file names
  from a bug report are private input, not fixtures.
- Reproduce bugs with synthetic names that keep the relevant properties
  (apostrophes, whitespace, Unicode, nesting). Use temporary directories
  or generic example paths; never hard-code a real home directory.
- Review the staged diff and new artifacts for personal data before
  committing. Sanitize session output before copying it into a file.

## Principles (ADR-000, binding)

1. **Always responsive.** No blocking work on the UI thread, ever.
   A folder appears whole, built, sorted and its names' fonts made
   ready on a worker; searches stream (ADR-120); every provider call is
   async, batched and
   cancellable; visible work goes first. The UI sleeps until the core
   wakes it (`App::set_waker`); never run a `request_animation_frame`
   loop.
2. **Light.** Idle memory and startup are budgeted (ADR-000, revised by
   ADR-002 and ADR-033: Skwir's own share of PSS, not the GPU driver's
   code). `just bench-check` and `just idle-pss` stay green. Budgets are
   tightened when the reference improves, never loosened without an ADR.
3. **Stateless and idempotent.** No daemon of its own, no database, one
   deletable cache (`skwir_core::cache`): deleting it loses nothing beyond
   recomputation, or what the system's own tool would answer (a Mac
   trash's items read without a record, ADR-165). skwird, the index of
   names a
   search asks, is a program of its own, installed apart or carried beside
   Skwir's by a package; a search, or keeping or forgetting a drive's
   index, may start it, and it ends a minute after its last client
   (ADR-050). Re-applying an applied plan is a no-op.
4. **Harness the environment.** Reuse OS thumbnails, icon themes, the
   MIME database, bookmarks, zoxide, recently-used and installed tools
   (`ffmpeg`, `plocate`, `$EDITOR`, `$TERMINAL`) before building our own.
5. **Small core.** Only what two plugins must agree on lives in
   `skwir-core`. Everything else is a plugin with a runtime toggle.
6. **Agent-ready.** Commands are serializable data with JSON schemas.
   Mutations are plans reviewed before they apply. A file has a stable
   identity (`FileId`: device + inode, told apart by its mount where a
   FUSE program makes inodes up), and an entry is a file under one of its
   names (`EntryId`, ADR-049). Metadata carries provenance. AI output is
   a suggestion until a human confirms it.

## Engineering rules

- **Fix structurally, not with band-aids.** A symptom seen a second time,
  or a fix that needs hand-maintained constants, means an invariant is
  broken. Find it, make the violation impossible, document the rule where
  the next author will read it, and remove the workarounds. (The grid
  reflowed a frame late after every panel toggle; the fix moved
  size-dependent layout into the element's prepaint,
  `crates/ui/src/view.rs`, instead of patching each toggle.)
- **No tuning for the machine it was measured on.** The reference machine
  measures budgets and regressions; it is not the target. Choose
  behaviour for its hardware (GPU vendor or driver, hardware decoder,
  core count, memory) only when the gain holds with certainty on the
  machines Skwir runs on (other GPUs, no GPU, fewer cores, less memory),
  by a mechanism that does not depend on that hardware. When one machine
  is all the evidence, record what was measured and keep the platform's
  default (see the decoder note in `docs/invariants/media.md`).
- **UI layout.** Never derive layout from a measured size in `render`.
  Size-dependent layout lives in an element's `prepaint`, where bounds are
  real (`crates/ui/src/elements/`). The only later reads of prepaint
  values allowed are for keyboard paging and, in the columns view, how
  many folders it lists and how far its divider drags
  (`strip::StripState`): what is listed is data, and prepaint opens no
  listing. When prepaint changes something that shows only in the next
  frame (a scroll offset), ask for that frame once with
  `window.on_next_frame`: a `refresh` asked while drawing is
  dropped. A text narrows to its widest word where its row is short, and
  wraps (vendored gpui 0061, as CSS has it): what must stay on one line
  (a control's label, a name cut with an ellipsis) says so,
  `whitespace_nowrap` or `truncate`; a bar or a row of fixed height (a
  footer, a menu's row, a list's header) says it once for all it holds,
  `whitespace_nowrap` being inherited, and what may give way there is
  cut, said whole when pointed at (`elements::clip`). What is laid out
  on its own at its natural size (a popup, a measure in prepaint) is given
  `AvailableSpace::max_size`: at `min_size`, its texts narrow to their
  widest word. A popup's text starts anew (`popover::column`), whatever
  the bar it hangs from says. Texts beside the controls that act on them, in a row that
  can grow narrow, are an `elements::beside`: the controls go under the
  texts rather than cut a word or run off the row, and a word wider than
  the whole row (a file's name in a toast) takes the row and is broken
  between its letters, never run out of it over what is beside. Labels in a column
  beside their values (Properties, About, a dialog's fields) are as wide
  as their widest word (`labels::column`), never a length written for
  them: a word wider than its column, in another language or at a larger
  size, is broken between its letters.
- **Tokens.** Colors, radii, shadows and fonts come from `theme.rs` (its
  header lists the scales). State colors are tokens too (`hover`,
  `selection_*`, `success`/`warning`/`error`, `scrim`); never derive one
  locally. What is drawn on `selection_bg` is `selection_text`, always:
  a desktop's selection may be dark in a light look, or the accent
  itself. Make what is chosen a ground (`theme::Chosen::chosen`, gpui's
  `Styled::ground`): its words, icons, shortcuts and chevrons are drawn
  in its ink whatever color they name, so never pick their colors by
  whether it is chosen. What is no ink is chosen where it is drawn, in
  `selection_text`, never the accent: a mark drawn as a shape (a box, a
  dot, a bar, a ring), a picture (`icons::Ink::beside`), a run recolored
  where part of a text is chosen. A new
  color token is derived in `Theme::derive` from the look's `Base`, its
  contrast guarded, or kept as Skwir's (`Kept`) when no desktop's colors
  change what it means (ADR-071). A font is a role
  (`theme.font`, `reading_font`, `code_font`, ADR-073), read where it is
  drawn and never copied: a change shows at once. A text size is a named
  size (`sizes::TextSizes`: Body by default, for all text you read or
  act on, every control included; Small only for a note read after the
  Body text beside it, a shortcut, a count or unit, what is said under
  a name, a column's header, a menu's or the sidebar's group heading
  (a view's groups are headed in Body), a badge; nothing smaller;
  Title for a dialog's title; ADR-117), never `text_xs`, a literal or
  a length; a length that holds text is written at 100 % and grows with it
  (`sizes::sized`, `sizes::Scale`), while pictures and icons keep
  their size.
- **Words (ADR-139).** What Skwir says is data, said where it is drawn
  or sent in the reader's language: the window's in the window, English
  for agents. A sentence is one message, written in English beside its
  id (`words!`) once a crate is converted, and until then one literal or
  one `format!`, never assembled from pieces, capitalised, pluralised
  or quoted in code. Words two owners share meet by an id core owns,
  never by their text; no code matches or takes apart what Skwir says,
  and no label is made from an id (`docs/invariants/words.md`).
- **Toolkit isolation.** gpui appears only in `skwir-ui` and the binary.
  Views implement `PaneView` in `skwir-ui`; a toolkit-independent
  `ui-api` crate waits until a third-party view exists.
- **Vendored gpui.** `vendor/zed` is gpui's crates from a commit of
  Zed's main branch plus our patches, each a diff in `vendor/patches/`
  in Zed's layout, ready to upstream; `tools/gpui/vendor.py` makes and
  updates it, with Zed's pins as Zed has them (ADR-064). Read
  `vendor/zed/README.skwir.md` before touching it. gpui's API moves
  between commits: read the vendored source, not memory. Always set an
  explicit font family (a default stack that fails to resolve costs
  35–50 ms per frame).
- **Plugins are independent.** A plugin depends only on `skwir-core` (and
  `skwir-platform`), never on another plugin; plugins talk through
  core-owned data (entries, metadata fields, selection, locations). Every
  contribution is tagged with the plugin id and withdrawn on disable;
  `crates/skwir/tests/plugins_toggle.rs` proves each plugin disables
  without a trace. Settings go under the plugin's own `plugin_id.*`
  namespace; state stays in the plugin's own struct.
- **No plugin hook per frame or per row.** Providers (metadata,
  thumbnails, locations) work in batches and streams on the scheduler.
- **Scale.** A folder of 100,000 entries, and a selection of all of
  them, are ordinary: code reached with a listing, a selection or a plan
  stays linear (or n log n) in it. Membership goes through a set or a
  map, never `contains`, `any` or `position` inside a loop over another
  collection. A cache is keyed on what its result depends on (the
  versions under "Entries arrive before metadata"). A caller in this
  process passes typed arguments (`App::dispatch_args`), never a JSON
  list of ids. What a plan asks the system of each item is answered once
  (a mount table watched, a folder listed once a plan). `just
  bench-check` measures the cases that were quadratic
  (`entry_at_selection`, `delete_tail`, `tags_forget`).
- **The shell names no plugin.** The UI asks a location, provider or
  place what it needs; it never branches on a scheme or a plugin id
  (`docs/invariants/locations.md`).
- **Commands are the one surface.** Every user action is a command
  (`skwir_core::command`), shared by the keymap, the palette, the CLI,
  MCP and agents. Commands that change files return a `Plan`; the caller
  decides to apply it. A user's single action applies at once and is
  undoable; batch results and anything from a background task or an agent
  go through `App::propose` for review (`docs/invariants/commands.md`). A
  stopped action going on by itself once its server answers again is the
  user's action continuing (ADR-080, 9), not a new one; so is Windows'
  delete-on-paste, another application ending a move of Skwir's cut by
  copying it: the window applies its plan at once, with no review and
  no Undo (ADR-062, 8). What the user switched on to go by itself, notes
  synced from another machine, applies unreviewed too, marked
  `Plan::by_itself`: Undo passes over it, the History takes it back
  (ADR-181, 6). A command only the system asks of Skwir is
  declared `.never_from_elsewhere()`: no tool lists it, and no agent or
  script runs it. Every command names its topic where it is registered
  (`command::Topic`, ADR-100).
- **Operations have inverses**, a dry-run `check`, and idempotent
  semantics (`docs/invariants/operations.md`), all but `EndMove`, which
  removes for good what another application already copied.
- **Provenance.** Metadata fields record where they came from
  (`Provenance::{Filesystem, User, Plugin, Model}`); model output is a
  suggestion until promoted to `User`.
- **Locks and re-entry.** Snapshot what you need under a lock, then drop
  the guard before dispatching a command, navigating, calling a plugin or
  doing I/O: these can take the same workspace or registry locks. One
  exception, by contract: an open location's `path_of`, `location_of` and
  `close` answer from memory or cancel, so the workspace calls them under
  its lock (`OpenLocation`); a pane let go of closes in place.
- **Pane ownership.** Resolve the target `PaneId` when work starts and
  carry it through commands and results. Never redirect a delayed action
  to whichever pane is active when it finishes. Layout callbacks that use
  shell state restore the intended pane with `Shell::with_pane`.
- **Network.** Three plugins make requests, each only once the user
  chose it: `map-tiles` (ADR-020), for a background that downloads;
  `updates` (ADR-142), once a day for a copy downloaded from the website
  whose user said yes; and `semantic` (ADR-093), a model pack the user
  fetches, Skwir's copy from its release in `skwir-org/skwir-models`, or
  its original from Hugging Face, made smaller here, where Skwir's cannot
  be had or the user chose so (`semantic.source`). Nothing a file names
  is fetched. Their HTTP client
  is the platform's (`skwir_platform::http`, its `http` feature, for them
  alone). The core has no network layer, and Skwir speaks no
  file-system protocol: a remote folder is a mount an installed tool
  makes (sshfs, GVfs, KIO's kio-fuse, rclone, the system's), which the
  `remote` plugin starts when an address is opened, and Skwir holds no
  credential (ADR-077, ADR-081, `docs/invariants/remote.md`). Servers
  nearby are found by Avahi and wsdd while the Nearby place is shown
  (ADR-084). A new use of the network needs an ADR of its own.
- **Every system (ADR-035).** Skwir is built for Linux, macOS and
  Windows; `just lint-all` compiles all three (`check-cross`).
  - Parity is the aim: a feature is built for each system its own way,
    never taken to work there as on Linux. A new feature adds its row to
    `docs/PORTING.md`'s Parity table, a cell for each system (built,
    compiled only, not yet), and a gap says so (`not_yet`), never by
    answering nothing: an empty list, a place always empty, a setting
    that does nothing, a file of Linux's looked for where none is.
  - Code only one system has sits behind `cfg` where it is used, with the
    others' answer beside it: their own code, or an error naming the
    system (`skwir_core::system::not_yet`: "Listing a folder is not
    available on Windows yet"). Never Linux's behaviour where it would be
    wrong.
  - What a package carries beside skwir's programs (helpers, the type
    database, licences, fonts, a helper's libraries) is looked for from
    `skwir_core::folders::program`, links followed (Homebrew links a
    Mac's app into its bin), never `current_exe().parent()`.
  - Reach the filesystem through core's seams, not `std::os::unix` or
    rustix's `fs`: `fs::Dir` (a folder held open, listed and stat-ed),
    `fs::stat` (`stat::identity`, `stat::changed` for metadata in hand),
    `fs::xattr` (a volume that keeps none, on Windows), `op/sys.rs`.
  - A name is bytes through `OsStr::as_encoded_bytes`, and back through
    `os_path::from_bytes`.
  - A program is made by `process::command` (`skwir_platform`), never
    `std::process::Command::new`, which clippy refuses (`clippy.toml`):
    on Windows a console program started otherwise opens a console
    window (ADR-074). It gets the environment skwir was started with: a
    variable skwir sets for itself is set by `process::set_own_variables`,
    which `command` leaves out (ADR-002's driver filter), and the display
    is the one skwir's windows are on (`display::find`, #75); a program a
    crate starts (the terminal's shell) asks `process::given_variables`,
    and a file is opened by `open::open_path`, never the `open` crate.
    Tests, build scripts and a helper starting a program of its own may
    make one directly, an `#[allow]` saying why.
  - Tests: `#[cfg(unix)]` for links, modes, scripts standing in for
    programs; `#[cfg(target_os = "linux")]` for `mknodat` pipes, the
    freedesktop trash, `/proc`; for what Windows has and Wine lacks (its
    shell's trash, alternate streams), ask
    `skwir_core::system::under_wine` and say why the test passes there.
    What only such tests use (a helper, a constant) is behind the same
    `cfg`, or the file is (`#![cfg(unix)]`): elsewhere it is unused, which
    `just check-cross` refuses.
  - Windows code is tried under Wine (`just test-windows`: its own prefix
    and XDG folders, no display). What Wine cannot answer, and everything
    for macOS but other programs' reveals (which GitHub's runners run in
    an app of the tree, `macos-reveal.yml`), is compiled only, and says
    so where it is recorded.
    `docs/PORTING.md` lists what is still Linux-only.
- **Unsafe.** The workspace sets `unsafe_code = "warn"`, and `just lint`
  makes warnings errors. An exception needs a narrow `#[allow]` with a
  justification, as in `crates/skwir/src/gpu.rs` (setting an environment
  variable before threads exist). Never weaken the workspace lint.
- **Decisions.** Anything that closes a door gets an ADR in `docs/adr/`.
  Every phase updates its status in `docs/PLAN.md`, deviations included,
  honestly, and what it leaves in PLAN.md's "What is left"; the detail
  (measurements, what was checked and how) goes in a dated entry at the
  end of `docs/STATUS-LOG.md`, not in the plan.

## Files and entries

- **A file and an entry are two identities (ADR-049).** A `FileId`
  (device + inode, `fs::stat::id_of`; a stat names it through
  `fs::stat::file`, which tells a made-up inode number apart by its
  mount, ADR-077) is the file; what belongs to the file is keyed by
  it: thumbnails, fields, notes in attributes, Usage's hard links, an
  `EntryRef`'s identity. What the cache keeps beyond a run knows a file
  by `FileId::kept_as`. An `EntryId` is the file under one
  of its names: its `at` hashes the folder holding the name and the name
  (`EntryId::in_folder`, which `stat_entry` gives every entry it stats).
  A location that knows entries by path alone (the shelf, a tag's) uses
  `EntryId::at_path`. Two hard links are two rows.
- Rows, the selection, the cursor and what waits for a paste are kept by
  entry. Compare a stat with a row through `entry.file()`.
- A rename is an entry renamed: the provider pairs the name that went
  with the one that came by their file and sends `ListingEvent::Renamed`;
  the pane follows (`Listing::take_renamed`, `Selection::rekey`). A Mac
  tells the two names apart, the second maybe in a later window
  (`watch::Changes::renamed`): a file gone under a name told renamed is
  looked for by its number where it is now (`Dir::path_of`), and where
  the volume cannot say, the window waits for the other name a moment
  (`RENAME_PARTNER`). A name
  another file takes (a rename onto it, an editor saving) is its row
  still: the provider sends the old id renamed to the new. A folder shown
  that moves, or a folder above it, says so (`ListingEvent::Moved`), and
  the pane shows it where it went: Skwir's own plans tell it
  (`path_provider::told_moved`), and a watch of the folders above tells
  another program's (`watch::watch_above`); where the system cannot tell
  where it went, it is said gone at the next read. Put in a trash, from
  outside one, its pane says it was moved to the trash, and shows it
  again once it is brought back (Undo, Restore). A listed entry named
  by a reference is found at its path
  (`Pane::entry_at`). A listing finds its entries by name through its
  index (`Listing::named`, `named_file`, `is_named`, `find_by_name`),
  kept current as entries arrive, are renamed and go; never walk a
  listing to find a name.
- **Words typed find a name through one matcher**, core's
  `name_match::NameMatch`: a search's name terms, a filter's words, the
  name filter and `/`. Case is folded by `to_lowercase` unless it
  counts, and the term is matched in both its forms (NFC and NFD),
  lowercased first, a glob in its literal parts alone. No name is
  rewritten. Never test typed words against a name with `contains` or a
  glob of your own. Typing to reach an entry goes by the collation
  (`collate::Prefix`), which already takes both forms alike.
- **References.** Reference entries by `EntryRef` (id + path hint), never
  by path alone. A reference follows a file to a new name only when it
  knew the file had one name (`EntryRef::only_name`: from
  `EntryRef::from_path`, `Entry::is_only_name`, carried into inverses with
  `with_only_name`), never to another name of a file with several. Not
  known, it resolves at its path.
- **An entry keeps what its source read** (its name, kind, link target,
  hidden marks, metadata); what follows from those is a method of
  `Entry` (`is_dir`, `type_name`, `content`, `is_package`), never a field
  another path must remember to set: entries are made in about twenty
  places, and renamed. (Core's private `NameKey`, which the listing works
  out again when it is missing, is the one exception.)
- **Symlinks.** A link is an entry of its own (`kind: Symlink`, the
  link's identity) that knows its target (`Entry::target`: kind, identity
  and resolved path, followed to the end when listed or stat-ed). It is
  shown as what it opens: `Entry::is_dir` is true for a link to a folder;
  its type comes from `Entry::type_name` (the target's name, never
  `entry.name`); its size, times, owner and permissions are the target's
  (a broken link keeps its own). What operations act on is `kind`, and a
  selection's `EntryRef` names the link.
- **What is read** to show an entry is `Entry::content`: a link's
  target, with its own identity. Preview and thumbnail requests carry it,
  so a provider may type a file by `req.entry.path` and read it. Code
  holding only a path types it with `fs::content_path` (on a worker) or,
  where nothing may be read, `App::selected_typed`; never by the path's
  own `file_name()`. A search matches type terms (`type:`, `kind:`,
  `mime:`) and content on what a link opens, name terms on its own name,
  and never descends through a link.
- **Special files.** A pipe, a socket or a device
  (`EntryKind::is_special`), or a link to one, is what it is whatever its
  name says (`inode/fifo`…) and is never opened: opening a pipe waits for
  a writer, and a device may act. `Entry::content` and `fs::content_path`
  are `None` for it (and for a link that leads nowhere), so no preview,
  thumbnail, field or plugin is asked to read it. Type an entry through
  `mime::of_entry`; what is typed after a lock is let go (a selection, a
  column, a drop) carries `Entry::typed` (what it is whatever its name, a
  package as one, a file by its name) to `mime::of_typed` or `of_all`, a
  path held alone `fs::typed_path`, never its name and inode type apart,
  which take a package for a file. What only a file can be (an archive,
  a picture) asks `Typed::file`.
- **Packages (ADR-158).** A folder the system shows as one file (a Mac's
  application, an `.rtfd`), or a link to one, is a package
  (`Entry::is_package`): its kind stays `Directory`, and it is shown and
  opened as a file (`is_dir` false, `content` `None`, opened by the
  system's opener), typed as the system declares its extension among
  packages (`Typed::Package`, `mime::package_type`: a Mac's application
  is `x-uti/com.apple.application-bundle`, said "Application"), never as
  a file of its name; the search's `type:` and `kind:` take it for a
  file. What sizes, counts or walks asks `Entry::is_folder_on_disk`;
  what is shown or opened asks `is_dir`.
  Which folders are packages is the system's answer for the type name's
  extension (`skwir_core::package`, installed by the binary), never a list.
  A walk below a root finds a package and never enters it, and counts it
  as no folder left out (`walks::Below::is_package`, `package_above` for
  a path named without walking); a walk asked of one walks what it holds.
  Files dropped on an application open with it (`open` with `with`).
- Code that opens a file it was handed uses `file::open_regular` (core's
  `fs::file`, re-exported by the platform). A file another application
  keeps beside a file (a sidecar, a `.trashinfo`, a `._` file) is read
  whole with `read_regular`, which refuses one larger than expected
  rather than truncating it.
  A file replaced whole is written beside it and put in its place with
  `file::take_place`: Windows refuses a plain replace of a file anyone
  has open, and the file in place keeps the hidden mark of the one it
  replaced (`fs::hidden`).
- **Entries arrive before metadata.** Treat missing fields as unknown,
  request hydration in batches, and react to `Updated` events; never stat
  rows while rendering. A hydration answers every id it is given:
  `Updated`, `Removed`, or `Unreadable` for what is there and cannot be
  read, marked `keys::UNREAD` (hydrated, so nothing waits for it; nothing
  known, so a test of its size or tags stays unknown). An id answered
  unread without being read (a drive Windows lets go of) is asked again
  by the next listing again (`Names::unread`). A stat alone is not
  a reading: it makes an entry hydrated (`Metadata::is_hydrated`: its size
  and dates, what weighs or dates it), and only the metadata providers'
  pass makes it filled (`Metadata::is_filled`, set by
  `MetadataProviders::fill`: its tags, its rating, what is beside it).
  What asks for an entry to be read (a view for its rows, Properties, a
  lens, a test of its tags) asks whether it is filled: a search's hits,
  stat-ed by its walk, are asked for like any other row. A fact too costly
  for every listing (a picture's position) is a field read on demand
  (`App::fields`, ADR-023): a plugin
  registers a `FieldProvider`, a caller on a worker asks `Fields::get`,
  answers are kept by file identity, and a labelled key shows in
  Properties. A remembered field also belongs to its provider id/version
  and registry generation, captured with the provider; an old read never
  fills a replacement's memory. Only successful answers (including no
  value) are cached: read failures remain retryable, not permanent absence.
  Work redone per listing change keys on the narrowest version that
  moves it: `names_version` for entries come, gone or renamed,
  `shown_version` for whether one is shown, `tree_members_version` for
  the entries of folders opened in place; `version` and `tree_version`
  only where metadata matters. A test of every entry (a filter's lens, the
  selection after a pump) is redone only for what `updated_since` names.
- **Virtual locations.** A search or the shelf is not a directory: use
  `OpenLocation::path_of` or `App::selected_refs`. A command that works in
  a folder but can run from a search uses `App::work_dir`, not
  `pane_dir`.

## Paths, types and dates

- Keep paths as `Path`/`PathBuf` and process arguments separate for as
  long as possible. Shell quoting, query quoting and URI encoding are
  different grammars; a display string is an escaped form of none of
  them. Two spellings of one place (a plan's path, a folder shown) are
  compared as the system compares names (`os_path::as_compared`), never
  byte for byte; one name in any case through
  `os_path::same_name_any_case`.
- The XDG directories come from `skwir_core::xdg` (re-exported as
  `skwir_platform::xdg`: an empty variable takes its default, relative
  paths are ignored). Never read the variables elsewhere, nor add a
  distribution's folders beside them (NixOS names its own in
  `XDG_DATA_DIRS`). They are the desktop's, compiled on Linux alone
  (ADR-035, 6): a caller off Linux answers its system's way. What stays
  every system's says why by its name: `xdg::type_database_dirs` (the
  type database), `xdg::tools` (git, bat, Helix, fish, rclone: tools
  that keep `~/.config` on a Mac too).
  What is installed into Skwir (plugins, packs, the map's places, the
  grammars it builds) is in `folders::installed`, the system's folder.
  Windows' bookmarks are Skwir's own, kept with its settings
  (`folders::bookmarks`).
- What a running skwir keeps for the session (sockets, markers, mount
  points) is in `skwir_core::folders::runtime`, which alone names it
  (its fallback where the session has no runtime folder too), and every
  folder made there is made with `folders::private`, the user's alone: a
  plain `create_dir_all` makes it open to all, and what listens there
  (the channel of agents and scripts) would be reachable by others.
- A plugin that needs a search dispatches `query.search` with separate
  `expr`, `root` and `pane` arguments (see `timeline.select`). The query
  plugin owns literal escaping (`lang::quote`): never interpolate raw
  paths into `in:` expressions, and never depend on the query plugin to
  reuse its helpers. Handle a disabled command or provider as a normal
  error.
- **Dates are the user's (ADR-017).** Query text records no zone. Every
  calendar boundary (dates, `today`, `this-week`, the timeline's bars) is
  a day of `skwir_platform::calendar::Calendar`: the system's time zone
  with its clock changes, and the locale's first weekday.
  - Count days as civil day numbers; make instants only with
    `Calendar::day_start`. A day is not 86 400 seconds.
  - A week, a month or a year is a `calendar::Period` (`floor`, `next`,
    `around`, `before`, `count`); never count months where needed. A date
    read from text is `civil_day`, which refuses one that does not exist.
  - Query date ranges include the whole end date: a half-open bucket
    `[start, end)` is `modified>=start modified<end`.
  - When changing date behaviour, test boundary instants explicitly, with
    an explicit calendar (`lang::parse_in`).
  - The user's time zone is `skwir_core::locale::zone()`, the system's
    unless a test sets one (`locale::set_zone`), and now is
    `locale::now()`, in that zone; clippy refuses `TimeZone::system()`,
    `try_system()` and `ZonedDateTime::now()` elsewhere, and a
    `SystemTime` is made a date through a `Timestamp` and `zone()`,
    never `ZonedDateTime::try_from`. A test never sets `TZ`: jiff keeps
    the zone it read for minutes, so a later `TZ` is not seen.
- **Types (ADR-037).** Read types only through `skwir_platform::mime`:
  the system's own registry first, the desktop's database behind it. On
  Linux they are one; on macOS (UTType) and Windows (the registry's
  classes) the system names a file by its extension and the database may
  refine it, reads the bytes and holds the aliases and hierarchy.
  - `kind:` groups files as the desktop's MIME database does
    (`mime::Kind`, from each type's generic icon and descent from
    `text/plain`; on macOS, what the type conforms to). Keep no lists of
    types beside it.
  - A provider takes files by type, never by an extension list: the
    request's type (`mime::of_request`, read from the bytes where a name
    is ambiguous, e.g. `.otf`), tested against a kind or a `mime::Types`
    (one name per type, matched through the database's aliases, case
    ignored).
  - Desktop entries say what an application opens, not what its
    documents are (LibreOffice claims plain text, CSV and PDF): office
    documents are one list (`preview::is_office`), asked by previews,
    thumbnails and stored pictures alike.
  - Two providers that hand a file to each other ask one question
    (`preview::shown_as_pages`, `preview::playlist`).
  - A code view's language is the name's, as most languages have no
    signature to read; where no grammar knows the name, its type's
    (`highlight::language_of`).

## Background work and streamed state

- `CommandRegistry::dispatch` runs on the caller's thread; dispatching
  does not move a command to a worker. A command that may wait (a plugin
  from outside answering) asks `scheduler::on_window_thread`: there, it
  waits on a worker and answers through a proposal or a notification;
  elsewhere (an agent's call, a script's) it waits where it is.
- `LocationProvider::open` and `OpenLocation::hydrate` are synchronous
  entry points: enqueue expensive work and return promptly.
  `pump_until_complete` and the executor's blocking methods are for
  headless tests and tools, never UI callbacks.
- **Listings stream in slices.** `Listing::drain` takes what was queued
  when called, for at most `workspace::PUMP_BUDGET`; a sync that leaves a
  backlog gives the event loop a turn (a real timer: a zero one is a
  ready task in gpui) and syncs again. A folder opened is filled on a
  worker (ADR-120, `Listing::filled_elsewhere`): the pane's listing
  stands for it and holds nothing (`is_held`, never `is_complete`)
  while the pump hands what the location sends to short jobs
  (`fill_job`, `PumpReport::fills`), and takes it whole and sorted once
  complete, failed or redirected; "Loading…" says how many were read.
  Meanwhile the view draws the files of the folder left until the window
  changes as one (`Pane::drawn_entry`, never what a command finds). For a pane
  whose order reads a stat or the metadata providers, the folder
  provider reads every entry as far as the order needs (a stat alone, or
  the providers' pass too) before the listing completes
  (`OpenContext::reads`, `SortSpec::needs`, from `SortKey::needs`, the
  one list); an order asked anew that reads what the entries lack is
  made once the listing has read that much (`OpenLocation::read`,
  `Listing::reading_wanted`, ADR-121 amended), what moves meanwhile
  left where it was.
  The window's thread builds no folder it opens. The pass that keys the
  names a location sends hands their characters to `skwir_core::glyphs`
  (the UI's hook) before the listing takes them: the window ranks no
  font for them as it first draws them (ADR-120, 9). An order asked anew
  (a column's header) is made on a worker too, the order before shown
  until it is back (ADR-121, `Listing::order_shown`, `sort_job`): what
  reads a pane's order reads `order_shown`, never `sorted`. What streams
  (`LocationProvider::streams`: searches, the Trash, Nearby) is applied
  here as it comes. What waits for an entry to be shown (a reveal)
  waits while its listing `is_held`. `Listing::sorted` places
  arrivals in the cached order (ranks kept while the listing streams, a
  quarter of the order at a time); any other change sorts again. Never
  loop on a channel until it is empty while its producer runs.
- **A window changes in one frame (ADR-163).** What one action changes
  (the tab shown, a pane's files, the preview) is drawn from what each
  part holds, never from what is asked: each keeps the old drawn while
  the new gets ready, and none changes on its own; `Shell::settle`, at
  the end of a sync, changes them together once each is ready, or as they
  stand once the window's hold is due (`tabs::HOLD` from the first sync
  where a part waits, `Shell::hold_until`). A pane on its way is no
  state to draw: "not known yet" keeps what is drawn
  (`preview::Target::NotYet`), only "nothing" lets go at once. A part
  that can wait joins the window's hold and says its readiness to
  `settle`; `just frames-check` checks the frames between two states,
  step by step.
- **The session bus is one connection** for the whole program
  (`skwir_platform::bus::session`, Linux): the desktop's style, the media
  controls, the devices the remote plugin follows. Nothing closes it;
  when the session's bus is started again, `session` makes a new one,
  and what follows or serves there for the program's life goes through
  `bus::keep`, which hands it each new connection, tried again on its
  own thread without waking the window. A listener there takes each
  message at once (`bus::follow`,
  `bus::listen`, which end with their token) and hands what may wait (a
  question to a program that answers slowly) to a thread of its own:
  zbus queues and drops nothing, so a listener that stops reading holds
  every user of the connection. What it serves there it takes back when
  it ends (the media controls' objects and name). A question that must be
  given up on after a while (a GVfs monitor, `kiod6`) opens a connection
  of its own with a call timeout, closed once answered: the shared one
  has none, and a call there to a program that hangs waits for good.
- **Waking.** Send listing events through `OpenContext::channel` /
  `EventSink`, which wake the UI after enqueueing. Other background
  results call `App::wake` or a captured `waker_handle` after publishing
  (a handle calls the hook installed when it is called, so one taken at
  registration works). `Complete` ends the initial listing; updates and
  removals may still follow.
- **A wake says what it is for** (ADR-122): what one window shows alone
  (its preview, its player, its terminal, its readers, its map tiles)
  wakes with `Shell::waker` (`App::window_waker`); a pane's listing
  wakes its pane (`App::pane_waker`, given by `open_in`); a thumbnail
  its asker's window. Only the windows a wake concerns draw
  (`finishing::woken`), and every one for a wake that says nothing
  (`App::wake`, `waker_handle`): a source that names no window is never
  wrong, only costly. Name the window where a source is one window's and
  wakes often.
- **What no watch tells** (how full a volume is) is asked again when
  a window comes to the front (`Plugin::on_looked_at`, on a worker) and
  when a plan ends (`Executor::observe`), and on a slow pace only while
  someone looks (`App::looked_at`), published only when it changed.
- A wake applies what the core sent (`Shell::sync`), then asks for a
  draw; it never leaves the applying to the draw. A window the
  compositor is not showing (another workspace, minimized) is never asked
  to draw, so a media key or a track that ended must not wait for the
  window to be looked at. `render` syncs too, for what the user did
  since; a sync that finds nothing is cheap.
- A window draws only when something asks for a frame (a notify, a
  refresh, `on_next_frame`), on Wayland where gpui asks the compositor
  for a frame only then. X11 still polls at the display's rate. Each wake costs a draw: a source that wakes the core with nothing
  new is an idle redraw loop.
- **A folder is watched through `fs::watch` alone** (`watch`,
  `watch_above`, `Settled`, `KeptWatcher`): Windows' watch holds its
  folder open, and each is kept (`watch::kept`) so that Eject and a step
  of Skwir's that moves a folder above it let go of it first (ADR-149,
  amended 2026-12-15). clippy refuses notify's watchers made elsewhere
  (`clippy.toml`).
- **Watchers act on changes, never access.** notify reports a file
  opened (`IN_OPEN`), so a watcher that rescans on any event rescans
  forever on its own reads. Drop `EventKind::Access`, as `fs/watch.rs`
  and Usage do. A name only written to (a download, a log growing) is
  told once a second from its first write (`watch::WRITTEN_WINDOW`), not
  at each window; any other change of it, its close after writing
  included, is told at once with what waited. macOS and Windows report
  no close: there a written file is told within the second. What is told
  says which names are still being written (`Changes::writing`: written
  in the last `watch::QUIET`, and on Linux not closed since; a name told
  so is told again once written no more, so every mark ends by itself),
  which the entry carries (`keys::WRITING`). inotify tells a modification
  time given alone (`File::set_modified`, `utimensat` leaving the access
  time) as a write (`IN_MODIFY`) no close follows: a writer putting a
  file's time back gives both times (`FileTimes` with the access time),
  told as attributes. A stat of it meanwhile carries the mark too (a
  row hydrated: the folder's provider keeps what was last told). Of two
  reads of an entry, the one begun later stands, whichever is told last:
  each takes a ticket just before it reads (`Shared::ticket`; a listing,
  a refresh's or a rescan's, one for all its names), and what an older
  one found is left out once a newer was told (`Names::newest`, under the
  names' lock), whatever each found, gone included (`fs::Newest`:
  one entry a name, noted only while a read begun before it is under
  way); a full hydration left out behind a stat alone is read again.
  Every location that reads on workers keeps it alike
  (`docs/invariants/locations.md`): one of many folders hydrates through
  `fs::read_paths_newest`, its answers applied and sent under its own
  lock. A rescan, which says nothing of it (the kernel's queue
  overflowed), tells those names again unmarked.
- **Remote paths (ADR-077).** A path may be on a server that stops
  answering, where `stat` waits for good. Work that reads one says what
  it reads (`fs::reach::Reads`: a path, an entry's file, a known lane)
  and runs in its remote's lane, which core picks
  (`Scheduler::spawn_reading`, `split_reading`; `Shell::off_thread`,
  whose `Reads` comes first), a link on the way followed; never holding
  a lock other folders share across the call. Whether a path is remote is
  asked of the mount table in memory (`fs::reach`), the folders on the
  way read on a worker where memory cannot tell, never a remote's. What is read unasked
  there (thumbnails, read-ahead, walks below a root, Usage) follows
  `docs/invariants/remote.md`.
- **Cancellation.** The scheduler skips cancelled jobs before they start;
  running jobs check their token themselves; a call blocked where no
  token is looked at (a read on a socket) is ended by
  `CancelToken::on_cancel`, a hook run where the token is cancelled that
  must not block (a socket shut down), never by a thread waiting for the
  token. Use child tokens for work
  tied to the app or an open location, and cancel superseded requests.
  Accept only results for the current request (e.g. the generation check
  in `crates/ui/src/preview.rs`): cancellation alone does not keep stale
  results out. In the UI, work asked one at a time (a note, a picture, a
  search) is a `latest::Latest`: ask, forget, take, cancelled on drop.
- A worker idle a second after its jobs gives back what they freed
  (`scheduler::release_when_idle`, the allocator's `collect`, wired by the
  binary). A plugin thread that allocates and then waits keeps it: wait on
  the scheduler instead where you can; a thread of its own that waits
  long between bursts (the harvest's between runs) waits through
  `scheduler::wait_releasing`. What another thread frees of what a worker
  or such a thread allocated stays with it until it releases: after
  letting go of something large others built, call
  `scheduler::release_on_workers` (the grammars, `code_preview`, an index
  of a root let go of, `harvest::Rooted`).
- **Pane-owned work** links to `Pane::location_lifetime`, so navigation,
  Back and closing the pane cancel it independently of the next render.
  Show locations through `App::show` (navigate, Back, Forward) and
  `Pane::replace_open`, so no navigation path misses this. Work that
  goes on whatever the pane does and shows a location there once ready
  (a volume unlocked and mounted) takes `App::going_in` when asked and
  shows through `App::navigate_going`: the newest asked of a pane alone,
  and whatever the pane shows meanwhile wins; what was let go is offered
  in a notice.
- Directory open, stat and watch setup run on workers too: a sleeping
  disk can block any of them. Opening failures arrive as listing errors.
- **A folder is listed once** while something shows it. A pane keeps
  open, beside its location, what its view also shows
  (`PaneView::kept_locations`: the columns view's folders above), kept
  current by watchers and pumped with the pane. Going to one adopts its
  listing as it stands; the folder just left waits until the next sync
  for the view to keep it or let it go (`App::keep_locations`). A view
  never opens a location of its own.

## Conventions

- Key bindings use gpui notation: `ctrl-shift-n`, `G` for Shift+G,
  `g g` for a sequence. gpui leaves out the Shift a symbol took: bind
  `ctrl-?` and `ctrl-+`; `ctrl-shift-?` parses and never fires.
- `when` is a space-separated list of tokens that must all hold:
  `selection`, `single`, `dir`, `file`, `package` (a package, which
  `file` holds of too, ADR-158), `runs` (one program the user may run,
  menus alone, ADR-159), `empty`, `folder`, `search`,
  `sweep`, `place`, `refs`, `drops`, `creates`, `restores`, `opens` (the
  location says what opening an entry does, an application starts),
  `split` (the panes split), `filtered` (a folder filtered by name), `completes`,
  `labelling` (a preview's links labelled for keys), `reference` (a
  field that says what it takes, ADR-137), `lists` (while its list
  shows), `offers` (while a row of it is lit for Tab: what goes on with
  its text, or one the arrows chose), `planning` (while a plan is worked
  out for the window, `shell/planning.rs`), `floats` (while the sidebar or
  the preview's panel is open over the files), `choosing` (while the window
  answers another program's dialog, ADR-141), `typing` (while a name
  typed to find a file shows), `walks` and `unplayed` (a player in peek or
  a viewer, whose arrows walk the files: Up and Down, and all four until
  it is played, `docs/invariants/media.md`), `plays` (an archive's list
  of files beside the player of one of them), `folders` (on a folder unfolding in the
  sidebar, the Folders pane's, ADR-154 and ADR-155, in place of `split`), and a place by its
  token (`pane`, `address`, `palette`, `sidebar`,
  `preview`, `menu`…, each listed once in `keymap::PLACES` with its key
  context and what F1 calls it). `a|b` holds when either does, `!a` when it does not.
  A Mac's menu bar dims an item where its keys' `when` does not hold on
  the active pane (`keymap::acts_on_the_pane`).
- Menu `order` groups by its hundreds, by what is done to what the menu
  is about (ADR-099): 0xx open it, 1xx copy and keep it (the clipboard,
  the shelf, bookmarks), 2xx change it (rename, move; the destructive
  last, 280 to 299), 3xx make or find from it (new, extract, compress,
  find similar), 4xx the views and tools it opens, 5xx describe it (tags,
  ratings, a picture's position), 9xx the end (Properties). The UI draws
  separators between groups; a submenu's row stands at its first item's
  order. Related actions share a submenu named by what they do
  (Compress, Open With), never a "More".
- `ui.*` commands are carried out by the shell; a plugin may bind to
  them.
- Zoom keys come from one table (`keymap::ZOOM_KEYS`). F5 refreshes in
  every state. A key never changes meaning with the layout (the split's
  transfers are Shift+F5 and Shift+F6).
- On a Mac files have no Cut, as in Finder: Cmd+C, then Option+Cmd+V
  (Move Item Here) moves what was copied, whichever application pastes
  (ADR-062, 7).
- What the pointer does has a key: the middle button's background tab is
  Ctrl+Enter; the right button's menu is the Menu key and Shift+F10;
  Ctrl+click is Ctrl+arrows then Ctrl+Space.
- A part of the window that takes the keyboard (ADR-164) joins F6's
  round, gives it back to the files on Escape, has a Focus command with
  an Alt+letter (`keymap::GO_TO_KEYS`, none on a Mac), and shows that it
  holds it (`keys_shown::Part`, its outline). A digit with Ctrl and Shift
  cannot be bound: gpui leaves out the Shift a digit takes.
- **Commit messages** follow Conventional Commits (since 2026-11-17;
  what came before keeps its sentences): `type(scope): what it does`,
  in the imperative, begun in lowercase (a name keeps its capital), no
  full stop, 72 characters at most:
  `fix(windows): start the Git helper without a console`.
  - The type is `feat` (something new a person, a script or an agent
    can do), `fix`, `perf`, `refactor`, `docs` (documents alone: an
    ADR, the plan, the guide), `test`, `build` (Cargo, the flake, the
    packages), `ci` or `chore`.
  - The scope, which may be left out, is the one area changed: an area
    rule's name (`shell`, `views`, `remote`, `words`…), a plugin's id,
    `core`, `platform`, `gpui` (`vendor/zed`), or the one system that
    sees it (`windows`, `macos`).
  - A change that builds or amends an ADR names it at the end:
    `feat(words): say dates by the locale (ADR-139)`.
  - A change that breaks what people, scripts or agents rely on (a
    command, a setting or a key renamed or gone) takes `!` before the
    colon, and a `BREAKING CHANGE:` footer says what to do instead.
  - The body says why, and what was checked; trailers come last.

## Area rules

Binding. Read the file for the area before working in it.

| File | Area |
| --- | --- |
| [shell.md](docs/invariants/shell.md) | the window: toolbars, popups and focus, the top rows and trail, layout, address field, search pills, context menu, drag and drop, feedback and footers, details and links, the sidebar, keys, tabs, what the window remembers, the terminal panel, the player |
| [views.md](docs/invariants/views.md) | views: one look per entry, selection, cut entries, folders opened in place, the board, rubber band, grid, zoom, list columns, scrolling, plugin views, Usage |
| [locations.md](docs/invariants/locations.md) | locations: what the shell asks of them, places, trails and verbs, tag locations, the trash as a place, searches, the lens and Quick filters |
| [notes.md](docs/invariants/notes.md) | tags, ratings and comments: stores, reading, writing, merging, categories, the tags index, companion files |
| [operations.md](docs/invariants/operations.md) | plans and steps, running a plan, staging, copies, volumes, the trash's operations |
| [commands.md](docs/invariants/commands.md) | declaring commands, agents and scripts, the permission layer, what leaves the machine, plugins from outside |
| [settings.md](docs/invariants/settings.md) | declaring settings, the dialog, plugin requirements, helpers' `--probe` and `--build` |
| [previews.md](docs/invariants/previews.md) | structured previews: inspections, archives, HTML reading mode, EPUB and email, code folds, the preview frame |
| [reader.md](docs/invariants/reader.md) | PDF readers: PDFium, Poppler and MuPDF workers, continuous scrolling, page coordinates, atlas eviction |
| [media.md](docs/invariants/media.md) | audio and video: GStreamer worker, frame slots, generations, fullscreen controls, the atlas |
| [accessibility.md](docs/invariants/accessibility.md) | what a screen reader hears: roles and names, built only while one listens, focus and the active descendant, lists, what is exposed, `just a11y-check` |
| [remote.md](docs/invariants/remote.md) | remote folders: reach and lanes, what differs on a network (thumbnails, refresh, walks, trash, references), addresses and their redirect, connectors, credentials, testing against servers on this machine |
| [indexes.md](docs/invariants/indexes.md) | derived indexes (the harvest, the text field, the index of contents): every index an accelerator, coverage never overstated, scope, one read per file, pace, freshness, formats |
| [models.md](docs/invariants/models.md) | models (designed; only the cleaners built): providers by task, the helper, what leaves the machine, answers are data, suggestions, plans from models |
| [words.md](docs/invariants/words.md) | what Skwir says, in every language (being built): whole messages, writing one, arguments, who reads it, words two owners share, nothing read back, catalogs, tests, what stays English |

## Layout

```
crates/core        skwir-core: entries, locations, commands, ops/plans, registries,
                   plugin host, scheduler, cache, settings, thumbs, metadata
crates/platform    per-OS adapters: MIME, icons, thumbnails, places, open, terminal
crates/ui          the gpui shell: views, panels, prompts, keymap, elements
crates/skwir       the binary: wires plugins and starts the UI
crates/*-worker    optional helper processes: pdf (PDFium, loaded at runtime),
                   poppler, mupdf (AGPL, ADR-014), heif (libheif, ADR-148),
                   djvulibre and djvu (djvu-rs, pure Rust; ADR-061), media
                   (GStreamer), archive
                   (libarchive), mermaid, math and model (pure Rust), git
                   (gitoxide: histories and the files' state, ADR-133/134), module (a
                   plugin's WebAssembly module, Wasmtime), kmtp (a phone
                   KDE's kmtpd holds, as a FUSE folder; ADR-097)
crates/plugins/*   one crate per plugin
crates/plugin-api  what a plugin from outside Skwir is and speaks (ADR-045, ADR-046)
crates/extend      the host of plugins from outside: programs and WebAssembly modules
crates/plugins-outside/*  plugins from outside built here: the template, the hex
                   view as a module, a Netpbm thumbnailer
crates/bench       synthetic trees and the performance regression check
vendor/zed         gpui from Zed's main branch, patched (vendor/zed/README.skwir.md)
vendor/xdg-mime    xdg-mime 0.4.0, built on every system (ADR-037)
vendor/shared-mime-info  the type database the macOS and Windows packages compile
spikes/            the Phase 0 toolkit spikes, kept runnable
docs/              PLAN.md, STATUS-LOG.md, adr/, invariants/, plugins/, the guide
```

## Entry points

- `crates/skwir/src/main.rs` wires the plugins; `crates/ui/src/shell.rs`
  routes commands and keeps the panes' UI state. The built-in list, grid
  and columns views are in `crates/ui/src/views/`, not plugin crates.
- A new plugin needs the workspace dependency alias, the binary's
  dependency and registration, its group (`Plugin::group`, ADR-153: what
  turns it on and off with others of its kind), and an entry in
  `crates/skwir/tests/plugins_toggle.rs` (its group in
  `every_plugin_built_in_names_its_group`'s table). Extend that test's snapshot
  when adding a provider scheme or a new kind of contribution (its
  provider-scheme list is explicit).
- `Plugin::register(&App)` runs again on re-enable.
  `App::unregister_owner` withdraws registered contributions;
  `Plugin::on_disable` cancels work and releases resources held outside
  registries. Test disable and re-enable, with in-flight work when the
  plugin starts background tasks.
- Integration tests involving several plugins belong in
  `crates/skwir/tests/` (see `timeline_query.rs`), so plugin crates stay
  independent.

## Build, test, lint

The dev environment is the Nix flake (`flake.nix`, loaded by direnv).
Without an active shell, run `nix develop --command just <recipe>`. Its
Rust is the one `rust-toolchain.toml` pins (rustup follows it
too, in CI's macOS and Windows jobs): a new release's lints arrive only
with the commit that moves the pin and fixes them.

`just --list` describes every recipe. The usual ones:

```
just build / test / lint   default members (no native workers); tests via nextest;
                           lint is rustfmt --check + clippy -D warnings
just test-changed / lint-changed [base]   the same for the crates a change reaches
                           since base (HEAD) and those depending on them
just workers               build the Poppler, MuPDF, DjVuLibre, libheif, GStreamer and libarchive workers
just test-all / lint-all   every crate, workers included; lint-all adds check-cross
just check-cross           clippy for Windows and macOS from Linux (ADR-035)
just macos-sdk             Apple's macOS SDK, by xmac, for building for macOS (you accept Apple's licence)
just macos-dev / macos-reveal-check   on a Mac: an app of this tree; other programs' reveals in it (ADR-140)
just test-windows          the Windows build's tests under Wine (args go to nextest)
just prune                 what no build uses any more, out of target/debug (--dry-run)
just bench-check           generate bench-data/ on demand and enforce budgets
just idle-pss              idle memory and first frame of the `dist` build on this display (ADR-033)
just startup-order         what a start runs, in order, for `dist` builds to lay out together (ADR-128); before tagging
just smoke                 the release window on an X display of its own (CI)
just a11y-check            what a screen reader hears of it, read over AT-SPI
just frames-check          what each frame draws, step by step: no flash (ADR-163)
just remote-check          remote folders against servers on this machine (sshfs, GVfs, KIO, rclone from nixpkgs; NFS and AFP in namespaces; AFC against a stand-in iPhone; servers found nearby on a network of its own)
just notes-sync-check      notes synced through Syncthing, git and rclone's WebDAV, on this machine alone
just mtp-check             a phone plugged in over MTP, through a GVfs of its own (writes a folder there, removed after)
just screenshots           the README's screenshots, made again (docs/images)
just deny / notices        dependency licences and advisories; the packages' notices
just plugins               build the plugins from outside as modules (target/plugins)
just package-nix/deb/rpm/aur, package-try <distro>   Linux packages (ADR-040)
just package-windows       Windows' zip and installer, made on Linux, tried under Wine (ADR-074)
just package-macos         skwir.app for Apple silicon, made on Linux, looked over (ADR-075)
just ci-check              cheap routine GitHub CI (core/API, formatting, release tools)
just release-check         full required checks, the likeliest to stop first; stamps a clean commit (ADR-053)
just release-preflight     release-check's first checks alone, those needing no build
just release-rehearse      release-check here and GitHub's full workflow, on HEAD (before tagging)
just release-build/upload <tag>   verified Linux bundle / GitHub draft (docs/RELEASING.md)
just run [dir] / dist / flame [dir]   run the release build; build for packaging; profile
```

- **Check what a change reaches while working, the whole once.** Each
  step is checked by `just lint-changed` and `just test-changed`, which
  build the crates it touched and those depending on them alone (a
  change to a plugin or the UI: two or three crates; to core: nearly
  all); `just test`, `frames-check` and the other window checks run on
  the finished tree. Commit a step once its checks pass, where commits
  were asked for: a finished batch split into commits afterwards rebuilds
  and checks every tree between (a file of core swapped rebuilds every
  crate), the most costly way to reach the same history. Measure a
  speed against a build before only where the change is on a hot path,
  and keep the binary built before rather than build it again.
- **Done means the full checks are green:** `just release-check` runs,
  the likeliest to stop first (ADR-053): `lint-text`, `deny`,
  `notices-check`, `release-tools-check`; the release build, `smoke`,
  `a11y-check`, `frames-check` (each step twice, the second with slow
  workers); then `clippy-all` and `check-cross` (with `lint-text`, what
  `lint-all` runs), `test-all`, `test-windows` (every crate's tests under
  Wine, one crate at a time), `poppler-check`, `mupdf-check`,
  `djvu-check` and `bench-check`. Passed on a clean tree, it stamps the
  commit, which `release-build` takes.
  Routine GitHub CI runs only `ci-check`; the full workflow (Linux
  packaging included) runs nightly on main when main moved, and by hand,
  as a rehearsal asks it (ADR-053). A green routine CI alone is not the
  full gate. The native workers are outside `default-members`,
  so the default build needs no Poppler, MuPDF, DjVuLibre, libheif,
  GStreamer or libarchive; run the `-all` recipes before committing worker changes.
  `spikes/` is a separate workspace, not covered by the root checks.
- A dependency added or updated passes `just deny`: fix an advisory by an
  update, or ignore it in `deny.toml` with its reason. Then `just notices`
  makes the packages' notices again: they are kept with the source, in
  `tools/package/notices`, for the packages to copy (ADR-063).
- Clippy runs pedantic with the allowances in the root `Cargo.toml`; an
  allowance in code needs a reason in a comment.
- A new helper program is listed in `tools/package/programs` and in
  `tools/package/packages` (the package that holds it, its group's or one
  of its own, and Nix's flag for it, ADR-041 amended;
  `tools/package/fuse` when it works only where the system has FUSE), in the
  packages' file lists (`crates/skwir/Cargo.toml`'s metadata, the
  PKGBUILDs and `package.nix`, which `release-tools-check` holds to the
  table: `skwir-git`'s and `skwir-bin`'s functions stay the release's), in `tools/package/macos/programs` and
  `tools/package/windows/programs` where it ships, and its notices are made
  (`just notices`). Data a package carries beside the programs (skwir's
  own fonts, ADR-118, from `tools/package/fonts.py`) goes in
  `share/skwir/` (above `bin` on Linux, beside the program on Windows, a
  Mac's `Resources/share`), where skwir looks for it, and each package's
  check looks for it too. A helper program answers
  `--probe` (ADR-040, ADR-041) and `--build` (its `build.rs` includes
  `tools/build/identity.rs`; see `docs/invariants/settings.md`).

### Tests

- Run tests through nextest (`just test`), never `cargo test`. nextest
  runs `tools/test/isolate-xdg.sh` once per run (`.config/nextest.toml`),
  pointing every test's `XDG_DATA_HOME`, `XDG_CONFIG_HOME`,
  `XDG_CACHE_HOME`, `XDG_STATE_HOME` and `XDG_RUNTIME_DIR` at
  `~/.cache/skwir-tests/xdg`: one set of folders, shared by the tests of
  every run (a test wanting folders of its own makes them), so on Linux
  and under Wine a trashed fixture never lands in the user's Trash; what
  was trashed there more than a day ago is pruned at each run. On
  macOS and Windows skwir's folders and the trash are the system's, which
  these variables do not move (`docs/HELP-WANTED.md` says so to testers).
  Where no data folder holds a type database (a CI runner, whose dev
  shell keeps only its own folders; a Mac), it compiles the vendored one
  once a release and puts it after the system's (`XDG_DATA_DIRS`): a
  test asking a type has a database wherever it runs, the machine's
  where it has one. Windows' CI job names MSYS2's.
  Each test has a process of its own there: in core's own tests, what
  changes what is process-wide (`locale`'s setters, the size units, the
  catalogs) refuses in a test sharing its process, as `cargo test` runs
  them, unless asked alone by its exact name (`locale::alone_in_process`).
- Tests that need a real filesystem feature (trash, xattrs) use a temp
  dir under `~/.cache/skwir-tests/`, never `/tmp` (tmpfs) and never real
  user files.
- Use `AppConfig::ephemeral` for headless tests so settings and cache
  writes stay isolated, and no index service of the machine's is asked
  (`App::index_services`: a test finds what a walk finds whatever the
  machine runs, and starts no engine). Await listing completion or events with a
  deadline, never fixed sleeps (`crates/core/tests/common/mod.rs` has
  examples).
- A test that mounts a remote names it apart from every other test's
  (`rclone://optioned/`, not `rclone://dav/` twice): tests run at once
  and share the runtime folder, where Skwir names a mount point by its
  address, so two tests mounting one name take each other's mount.
- Test the user-facing command path for cross-plugin bugs, not just the
  helper that formats a string. Include synthetic special-character paths
  and assert the returned entries, not merely that parsing succeeds.
- Operation property tests verify that undo restores the original tree
  and redo the applied state, partial failures included. Applied steps
  can cancel out (two swaps): a nonzero applied count does not imply a
  different tree. Investigate and keep reproducible failure cases; a
  passing randomized rerun does not resolve an earlier failure.
- `just bench-check` enforces the microsecond budgets in
  `crates/bench/budgets.toml`; `bench-data/` is generated by
  `skwir-bench gen` and git-ignored. `skwir-bench list|check --only
  <metric,…>` (`just bench-check --only …`) measures only the metrics
  named and generates only the trees they read; a metric without a
  budget is reported, not failed, and `--report` fails none (the full
  workflow's: a shared runner is not the reference machine whose
  budgets they are; `release-check` enforces them). It does not check
  UI startup, frame times or idle PSS: `just idle-pss` measures idle
  memory and the first frame; frame times need the real-app checks
  below.

## Verifying UI changes

- Run the real app on `bench-data/images10k` (grid) and
  `bench-data/flat100k` (list); scroll; check that idle CPU returns to
  ~0% (`top -p $(pgrep -x skwir)`).
- **On the session (Hyprland):**
  `hyprctl dispatch 'hl.dsp.send_shortcut({mods="CTRL", key="2", window="class:org.skwir.skwir"})'`
  sends keys to the window; `grim` captures it (`-s 0.5` for the whole
  layout). Drags need a virtual pointer on the wlr protocol (recreate the
  Phase 3 dragtool from `wayland-protocols-wlr` if needed).
- **On a display of its own**, which never touches the session:
  `Xvfb :97 -screen 0 1280x860x24`, then run the app with
  `WAYLAND_DISPLAY` unset, `DISPLAY=:97` and
  `VK_ICD_FILENAMES=/run/opengl-driver/share/vulkan/icd.d/lvp_icd.x86_64.json`
  (NVIDIA's driver cannot create a surface on Xvfb; lavapipe can). Send
  input with `xdotool` (`nix build --print-out-paths nixpkgs#xdotool`),
  capture with `import -window root`. Point `XDG_CONFIG_HOME`,
  `XDG_CACHE_HOME` and `XDG_DATA_HOME` at scratch directories: settings,
  the cache and the Trash live under them.
- **Measure:** the first frame from the shell's log line; idle memory
  with `just idle-pss` (own share, driver and total by mapping); other
  memory from `/proc/<pid>/smaps_rollup` (PSS); corrections and traces
  with `RUST_LOG=skwir_ui=trace`. The binaries use a tuned mimalloc
  (`crates/alloc`, ADR-011) and heaptrack sees only glibc's malloc, so
  profile a build made with `--no-default-features`. Compare memory
  between builds back to back under the same conditions: PSS shares pages
  with whatever else runs.

## Shell hygiene

- Never put backticks inside a double-quoted `git commit -m "..."`: bash
  runs them. Write the message to a file and use `git commit -F`.
- `pkill -f <pattern>` matches the shell running it when the pattern is
  in your own command line; use `pkill -x name`, or find pids with
  `hyprctl clients -j`.
- Chain verification with `&&` before a commit, so a failing lint or test
  cannot be committed.
- `target/` grows without bound (cargo never collects stale dependency
  artifacts, nor the split debug info an incremental rebuild leaves; one
  day of parallel agents left 141 GB on a root filesystem that also hosts
  `/tmp`). `just prune` removes what no build uses, as Cargo lists it
  (`just build`, `test` and `lint` record theirs; `test` and `lint` prune
  by themselves under 40 GB free). Never by time: the root is mounted
  `noatime`. Never a `.dwo` an artifact still names: an incremental
  rebuild reuses its compiled parts without writing their `.dwo` again,
  so debug info taken from a kept unit stays lost until that crate is
  built from scratch. Real-window checks delete their fixture trees
  under `/tmp`.

## Working as several agents

- Scaffold crates and register workspace dependencies and aliases before
  parallel work starts, so nobody edits the root `Cargo.toml`
  concurrently.
- Each agent owns its crates only. Plugin agents never edit `crates/core`,
  `crates/platform`, `crates/ui` or `crates/skwir`: they work around gaps
  locally and report the exact signature they wished for; the integrator
  applies core changes.
- Subagents never commit. The integrator verifies (lint, tests,
  bench-check) and commits per track.
- Reports state what was verified and how, measurements with units, and
  gaps. Never describe as working something that was not exercised.
