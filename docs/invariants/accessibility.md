# Accessibility invariants

Read this before adding a place that takes the keyboard's focus, a
control, or anything a screen reader should hear (ADR-065). Binding,
like `AGENTS.md`.

## How the tree is made

- gpui reports an element to AccessKit when it has an id and a role
  (`.id(…).role(…)`), every frame while assistive technology listens
  (`Window::is_a11y_active`), and nothing otherwise. Plain strings
  (`&str`, `String`, `SharedString` children) are not in the tree: a
  control is named by `aria_label`, never by the text it draws.
- **Built only while a reader listens.** What only assistive technology
  reads (a name, a description, a count) is built under `shell.a11y`
  (read once a frame in `Shell::render`; `SettingsView::a11y` in the
  settings, `Window::is_a11y_active` in a view of its own). A role, a
  state or a string already in hand (a `&'static str`, a `SharedString`
  the control draws) is set always. Never compute a string for it
  otherwise: a frame without a screen reader costs what it did.
- Nodes are the same node across frames when their global element ids
  are: an id that changes says a node went and another came.
- **What a reader gets is said plainly** (ADR-139): no name's isolation
  mark (FSI, PDI) in a name, a description, a value or an announcement,
  as `Words::say_plain` says them. Speech needs no isolation, and a
  braille display shows a mark as a stray cell. One rule in one place:
  gpui leaves U+2066 to U+2069 out of every node's label, description,
  value and placeholder as it ends the frame's tree (patch 0077,
  `window/a11y.rs`, `finalize`), so a string said for drawing (`say()`, a drawn text's own
  value, the window's title) reaches the reader plain. A text's runs keep
  their characters: the caret counts them.
- **The tree reads as the screen does.** Where the layout gives children
  in another order than they read (the trail, laid out from the right so
  that its first folders wrap out of sight), the container puts its
  node's children back in reading order (`a11y_synthetic_children`, after
  they are laid out), never the layout's.

## Focus

- **Every element that tracks a focus handle has an id and a role.**
  Without them gpui logs "focused element … has no accessibility node",
  and a screen reader says the window instead of the place.
- **The focus stays where the keys go.** A list keeps the keyboard focus
  on its container; the item under the cursor claims
  `aria_active_descendant`, and a screen reader says it as the focused
  one. The claim holds only inside the focused element: set it on the
  cursor's item whatever has the focus.
- **A picker's field keeps the keyboard; its highlighted option is said
  as focused** (`aria_active_descendant_for`, patch 0030): the palette,
  Jump, Choose, the tag editor, the address's suggestions, the list
  under a field that says what it takes (`reference::FieldHelp`,
  ADR-137) and a form's grid of icons, from its filter (the arrows, the
  page keys, Home and End move its highlight, Left and Right along a
  row: `form::icons`) build their lists with `modal::options` and
  `modal::option`. The address's is said
  once the arrows reach it: while a path is typed, the field reads back
  its text and caret. A field typed in and a list beside it are the
  web's combobox: a reader hears the option the keys reach, and echoes
  what is typed.
- **Every part takes the keyboard** without the pointer: F6 goes round
  the sidebar, the files, the timeline, the preview, the pinned player
  and Activity (`ui.focus_next_part`, shell.md), F4 in and out of the
  terminal, Tab along the toolbars. Each part that takes it is a group or
  a list named by what it is: the pinned player by its track ("Pinned
  player: …", `just a11y-check` reaches it by F6 where a media worker is
  built).
- The window is named by the active pane's location ("‹location› —
  skwir", `Shell::sync_title`).
- **The window says the language its words are said in** (ADR-139): the
  first of `locale::languages`, on the tree's root
  (`a11y_language::apply`, gpui patch 0073), which every node inherits,
  so a voice reads French in French. A part known to be written in
  another language (a document's own `lang`) says its own
  (`aria_language`); none does yet. A file's name says the window's: what
  it is written in is not known.

## Controls and dialogs

- **The shared controls say what they are** (`controls.rs`): a switch and
  whether it is on, radio buttons in a group, a button by its words, an
  icon button by the name it is given, a dropdown with its value, a
  slider with its value, its least and its most (the seek bar's in
  seconds, a setting's as its row writes it). One that
  draws no words of its name (a switch, a choice, a dropdown, a slider) is named by
  its caller from the label beside it: a setting's control by the
  setting's title, described by its description (`SettingsView::named`).
- **A toolbar button** (`toolbar::Button`) is a button, a menu item in a
  popup, named by the words it shows, else by its title, which otherwise
  describes it; it says its keys, that it is dimmed, that what it stands
  for is on (pressed in a toolbar, selected in a menu), and a dropdown
  whether its menu is open.
- **A text field** (`input.rs`) is named by `TextInput::set_label` where
  its placeholder is a hint rather than a name; its text is one run of
  graphemes (the units the caret moves by) with the caret and selection
  in them. A secret is a password field and says bullets.
- **A dialog** is `modal::panel`: a modal dialog with an id of its own,
  named by its caller; a question asked before acting is an alert dialog.
- **What is announced** is a live region (`aria_live`, patch 0031): a
  toast, polite, or assertive for a failure, named by its message, and
  an answer said where it was asked, the same way (a preview's find:
  `preview_bar::find_popup`). Its buttons are `Live::Off`, or they are
  announced with it. A running plan's card in Activity is a progress
  indicator, never live: it would speak at every step; Activity's strip
  is a button named by what it says ("Activity: 42 % · about 3 min
  left"), read when asked; an action that joined is said once, polite,
  by a live region of its own beside it while the strip announces it
  ("Copy “a” started", "Copy “b” waits for …"), whose words do not
  change meanwhile (ADR-114, amended again 2026-11-03). A status that changes with
  every key (the footer) is a status line read when asked, never live.

## Previews and the terminal

- **What is previewed is named once** (`preview::said`: the file's name
  and the facts the header shows): the panel's landmark, Peek's dialog,
  the whole screen's, the picture, the player, a document and the
  inspector take it from there. Peek is named by the file it shows, so a
  reader says the next one as the arrows move to it.
- A document in the reader says its page (`reader::said`) and carries
  the page's text, a run a line as its engine broke them
  (`reader::expose`); the reader's view is the document, the picture
  place around it says nothing more.
- A label's words are its value (`aria_value`), as gpui's text gives
  them; a name set on a label is not said.
- **What a block says is not always what it shows** (`Block::said`,
  given as `StyledText::with_said` by `inspector_text::block_text`, and
  built only while a screen reader listens: `MarkdownStyle::listener`):
  a drawing says its words (a formula
  its TeX, never the character it is drawn over); what a page tells
  screen readers to skip (`aria-hidden`) is shown and not said
  (`Run::unsaid`); what it hides from view for them (the "visually
  hidden" pattern) is said where it stands and not shown
  (`Block::unseen`). A copy takes what is shown (`Block::copied`), each
  drawing as its words. CSS decides what is seen, ARIA what is said.
- **A terminal is read as text**: each row of the screen a text run, the
  blank cells between its runs as spaces, the cursor as the caret, built
  in the panel's `a11y_synthetic_children` from the screen it draws
  (`terminal::read_out`).

## Lists

- A list is a `ListBox` of `ListBoxOption`s, a tree a `Tree` of
  `TreeItem`s. The pane's lists are multiselectable.
- **Grouped, a list counts its entries** (ADR-130): a group's heading
  is a `Heading` (level 2) among the rows, named by its group and count
  ("Today, 3 items", `groups::said`), for a reader's review; it is never
  an option, so positions and the count stay the entries'. A group's
  first entry says its group first in its description (`Seat::group`),
  so the arrows crossing into a group say so. A heading the keys are on
  (ADR-131, 1) is the list's active descendant, heard focused and never
  selected, the cursor's entry then not focused; pinned at the top with
  its own row scrolled away, the pinned heading is the one heard, the
  active descendant while the keys are on it; it says whether its
  group is unfolded (`aria_expanded`), which AccessKit's AT-SPI adapter
  (0.19) passes on for no element: on Linux a fold is heard as its
  entries gone, the heading and its count kept (`just a11y-check`).
- **What arrives is counted out too** (ADR-135): what a plan brings that
  has not landed is a `ListBoxOption` disabled among the rows
  (`views::arriving::expose`), named by its name there and described by
  how far it has come ("arriving, 42 %", "arriving, waiting"); never an
  option the keys reach nor one selected, and no position, so the
  entries' positions and count stay theirs. A group no file is in yet
  is a `Heading` named "Videos, arriving" (`groups::fresh_said`). A file
  another program writes is described "being written".
- **Position and count follow AccessKit, not the web**: an item's
  `aria_position_in_set` counts from 0, and the count is
  `aria_size_of_set` on the container. gpui's example puts both on the
  items, 1-based, as ARIA does; set that way, no reader hears the count.
- A tree item says its level (`aria_level`, from 1) and, for a folder,
  whether it is opened (`aria_expanded`), not its position: a reader
  counts siblings by level.
- **An entry says what `entry::behave` gives it** (`views/entry.rs`): its
  name, then as its description whether it plays ("playing", "paused",
  what the badge on its picture says; the badge itself a button named
  by what a click on it does, "Pause" or "Play"), what fades or marks it ("cut",
  "hidden" for one hidden though its name does not say so, "leads to
  what the filter keeps" for a folder dimmed as only the way, ADR-126)
  and its
  tags and stars (`tags::said`: "Tagged Paris, print; 4 stars", the names
  its chips show, without those its place says), whether it is selected, its `Seat` (index, depth in a
  tree), and on the cursor the active descendant. A side column's row
  and another place's card say their tags the same way. A view passes the seat; it never
  names or states an entry itself. A view's container takes its role
  from `PaneView::role` (a list box, a tree, or a group of list boxes:
  the columns, the board's), named by the location, with the count; a
  pane that lists nothing says its placeholder as the description.

## What is exposed

| Place | Role | Name |
| --- | --- | --- |
| window | frame, in the language its words are said in | "‹location› — skwir" |
| list and grid | list box of options; grouped, a heading for each group among them; what a plan brings and has not landed, an option disabled among them (ADR-135) | the location; a heading its group and count ("Today, 3 items"), a group's first option described by them too; what arrives its name, described by how far it has come |
| tree | tree of items | the location |
| columns, board | group of list boxes | the location; each column its folder |
| an empty or failed pane | group, described by its placeholder | the location |
| sidebar | tree: groups, then their places (selected: the one shown); a place unfolded expanded, its folders a level below it in a group named by it, the Folders section's under its heading (ADR-155) | "Sidebar"; a place described by its space or state; a folder's cursor the active descendant only while the folders have the keyboard |
| address field, prompts, settings fields | entry (password text for a secret) | its label, else its placeholder |
| what a field takes (`reference::FieldHelp`, ADR-137): its `?`, the list under it, a question's line saying what is typed comes to | the `?` a button, expanded while everything shows; the list a list box beside the field, its rows options, the row lit the field's active descendant (none lit in everything shown before the arrows move); the line a status, polite, while it is said of the text, and saying once that an answer given waits for it ("Working out what this does…"); the answer's button disabled while what is typed is no answer | the `?` "What it takes", with its keys; the list the reference's title ("Template", "Access"); each row as written, what it means, what it gives ("{n:03}, the number, three digits, 001"); the line what it says |
| the trail | navigation of links in reading order, the last selected; buttons for its menus | "Path"; each place; a menu by its tooltip |
| palette, Jump, Choose, tag editor | dialog: field, list box beside it | the dialog's; "Commands", "Places", "Choices", "Tags" |
| context menu, toolbar popups, history menus | menu of menu items; its row of tags a group of check boxes, each a tag's (on, mixed where some files have it, off) | "Context menu"; each item its title; a tag its name, described "Not known yet" while its files are not read |
| dialogs, confirmations | dialog, alert dialog | its title or question |
| a proposal's steps (`review.rs`) | a list of items; where they carry marks (ADR-095, 3), a group of check boxes (a step not marked an item), the keys' the active descendant | each its line and state ("trash a.txt, pending"); a check box described by why and how sure ("…, 80% sure"); the group how many are kept ("Steps, 3 of 4 kept") |
| settings | dialog; its pages a tab list (in a dialog too narrow for it, a combo box dropping them down as a list box, the page shown its selected option); its controls | "Settings"; the combo box "Page", the list "Pages"; each control its setting's title |
| the Exclusions page (`Page::Exclusions`) | a group: each category's heading a button that expands (expanded or not), its switch a control of its own, each entry a check box, the cursor the active descendant (a heading's button or an entry); a row's menu the window's context menu; what a change did a status, polite; the question before agents may read what an entry names an alert dialog | "Exclusions excluded from ‹role›" ("…from searches and tags"); a heading its name and counts ("Secrets, 63 of 71 excluded from agents, 17 here, folded"), its switch the category and the role ("Secrets excluded from agents", on or off); a row what it names as written, described by what it is and how it stands; the status what the change did |
| toolbars, tabs | buttons; a tab list of tabs | their titles; each tab its location |
| toasts | status (alert for a failure), live; its buttons not, an Undo that cannot act disabled, described by why | the message |
| Activity | its strip a button; a group of progress indicators, a list of what waits, a list of what ended that the History does not hold (Earlier), behind a button that says whether it is unfolded | what runs and how far; each card its plan's title; the fold "Earlier" |
| the History | the footer's Undo and its chevron buttons (the chevron says whether it is open); a group: a list of what Undo can take back, built in view only (the count on the list, each row its place), each row's buttons, one said and not offered disabled, and a link to the action that holds it | "Undo history"; each row its title, how it stands and why its Undo waits; a link "Go to ‹action›" |
| preview panel | landmark (complementary) | "Preview", described by the file and its facts |
| Peek, the whole screen | modal dialog | the file; its facts and keys |
| a picture, a film, a structured preview that is a picture alone (a model's stored picture, a circuit board: `preview::shown_picture`) | image (its size), video | the file |
| a document in the reader | document of the page's text, a run a line | the file; the page shown |
| a map (a track, places) | figure; its places a list, the one PageDown reached said as it is reached | "Map: ‹file›"; what it holds and its keys; each place its name and where it is |
| the Map view | figure; its status a line; its files' places as a map's | "Map"; what is placed |
| the Games view | list box of its games, headings and the last played's Play button among them; a toolbar of the launchers and the order | each game its name, its launcher, when it was last played and how long; "Play ‹game›" |
| a 3D model | figure | "3D model: ‹file›"; its triangles and its keys |
| the hex view | document of lines | the file; each line its offset, bytes and characters |
| text, Markdown, structured previews | document of its lines | the file |
| an archive's members, a message's parts, a table's rows | tree, list box; the row the arrows reach said as focused | the file; each row its first cell, the others after their columns' names ("Size: 6 B") |
| the media player | group; its seek bar a slider of seconds | "Player: ‹file›"; "Position", "0:02 of 0:03" |
| a player's volume (the speaker's popup, the panel's and the dock's: `media::volume_panel`) | menu holding a slider of percent, upright, in the tab order before Mute (a menu item, selected while muted); the speaker a button saying the level | "Volume"; the slider "Volume", its value "80%" or "Muted"; the speaker "Volume · 80%" |
| terminal | terminal: its screen as text, the cursor as the caret | "Terminal"; the program's title |
| footer | status line, never announced | what it shows: the count, the selection; described, where a search by meaning says "more may match", by what its tooltip says (how many it looked at, what finds more) |
| a name being typed (type-ahead) | status line, never announced: the entry reached is said as the cursor moves | what names must begin with; "No match" after it |
| timeline | list box of its bars, the keys' bar the active descendant | "Timeline", described by what it counts and its keys; each bar its period ("Week of 9 March 2026"), described by what it holds |
| search chips | buttons; a tag's category a link | their titles |

Not yet: a scanned page's text (no engine reads it).

## Checking

- `just a11y-check` (`tools/test/a11y.py`) starts the window on a display
  and a session bus of its own, with the AT-SPI registry, raises the flag
  Orca raises, presses keys and reads the focus back over AT-SPI. A place
  newly exposed adds its step there.
- By hand: `just a11y-check --keep` leaves the window, its display and
  its session bus running, and prints the bus's address for a client of
  one's own; never read the user's session.
- Windows and macOS are compiled only (`just check-cross`): their
  adapters are AccessKit's.

## Known gaps (AccessKit 0.24, Linux)

- The adapter passes neither a tree item's level nor whether it is
  expanded: on Linux the tree view's items say their names only.
- The adapter answers AT-SPI's `Locale` with nothing: the window's
  language reaches a client only as each text's "language" attribute
  (`Text.GetAttributes`, what `just a11y-check` reads), so Orca does not
  choose its voice by it yet.
- libatspi refuses the signature of AccessKit's `RemoveAccessible`
  ("dbind-WARNING … Unknown signature so"): a client keeps a removed
  node until it reads its parent's children again.
