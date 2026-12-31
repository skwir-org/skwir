# Settings invariants

Read this before declaring a setting or changing the settings dialog
(`crates/ui/src/settings.rs`, `settings_view.rs`, `controls.rs`) or
`skwir_core::settings`. It is binding, like `AGENTS.md`. ADR-010 holds
the reasoning.

## Declaring a setting

- A preference too large for rows, which its page draws with an editor of
  its own (the exclusions' two tables, ADR-125; the keymap is the other
  such page), is `SettingSpec::drawn_by_page`: kept in the settings file,
  checked by `validate_with`, never drawn as a row. Its value holds what
  the user changed of what skwir ships, keyed by id (a table merges key
  by key in Home Manager and through an agent's change), never a copy of
  the shipped list. The page writes it with `SettingsView::change_drawn`
  (its owner's check first, then one save for every key it changes), as
  JSON that `settings.apply` reads too; `settings.apply` also takes one
  key of it (`exclusions.entries.<id>`, the id may hold dots: that key's
  value as JSON, nothing to take it out), over what the table holds.
- Use the `SettingSpec` constructors: `toggle`, `choice`, `integer`
  (`slider` for a short range judged as it changes, an opacity, rather
  than a number known as such, a memory budget), `number`, `text`,
  `path`, `command`; `records` for a list the user
  builds in the dialog (tile servers: a record needs an id in the dialog,
  which edits it by it; a file's may leave it out, as what reads records
  does, or repeat one, a record copied by hand: read and noted by
  `settings.check` (`SettingSpec::repeated_ids`), the dialog gives the
  later an id of its own, made from what it holds (never its place, so
  what comes above it moves nothing), kept at the list's next change,
  its secrets said kept no more (the keyring holds the original's), while
  one the list is changed to is refused; a list of files is added to by
  choosing them in the system's chooser, `adding_files`, a record each,
  and edited as any other), or one
  Skwir starts filled (`starting_with`: its records' ids
  their places, `1`, `2`…; a preference, which Revert and Reset all give
  back, changed by its records, never by their ids,
  `SettingSpec::records_changed`; one built from nothing is the user's
  data, which they leave alone), or one its owner keeps elsewhere (`records_kept_by`, a
  `RecordSource`: its commands list, add, edit and remove; a record may
  say what else its line does, `actions`, each a `label`, a `command` and
  its `args`, that another program changes it, `fixed`, which takes
  Edit and Remove away, what removing it does where that cannot be
  undone, `asks` (words: its Remove then asks as Restore all does, a
  first click saying it under the line and turning it into Click again
  to remove, a second removing it; a source declared
  `RecordSource::forgetting` says Forget and Click again to forget, its
  records being what is forgotten, a password kept; another page, a setting changed, or
  the record listed anew without it lets it go, `remove_goes` and
  `still_asks`; a screen reader hears it as the button's description),
  and a `choice` of its own, a dropdown on its line:
  its `value` and `label`, its `choices` (each a `value`, `label`,
  `detail`, and whether `disabled`, greyed with why) and the `command`
  choosing runs, with `args` and the value in its `field`: a language's
  grammar); `choice_kept_by` for one choice its owner keeps elsewhere
  (the desktop's default file manager, a `ChoiceSource`: its command
  answers from memory with that `choice`'s fields and a `detail`, what
  the value means for the user, said under the description), drawn as a
  choice's row, never saved, reverted or counted as changed by the user,
  refused by `settings.apply` (its owner's command changes it): never a
  list of one record for it. What either command answers says its words
  as data (`Words::to_data`): the dialog says them in the window's
  language as it lists them, and again when that changes, while an agent
  or a script asking the command reads English. A choice asked of its
  owner is answered by a move of its revision, whatever came of it (made,
  as it was, refused): the dialog asks nothing more of that choice until
  then, so a key held down never asks again for what the answer holds;
  from no value held (Not chosen), Right takes the first and Left the
  last; `data` for what the user makes
  through commands rather than the dialog (saved searches, pinned tags),
  kept in the data file (ADR-057); `state` for what skwir keeps of the
  window (ADR-056).
- What only the owner can check goes in `validate_with`, which sees what
  the value is checked beside (`Beside`): the value stored beside the new
  one (`SettingSpec::parse_over`; the dialog and `settings.apply` pass
  it), or a file's value as it stands (`settings.check`). A check may
  spare what was kept as it is (a shortcut waiting for its plugin).
- The owner states the title, description, unit, step, choice labels and
  section, so the dialog, the palette and agents need no key-specific
  branches.
- **What Automatic comes to.** A choice whose default is Automatic says
  what it gives here and now where its owner knows (`SettingSpec::now`:
  one of its choices, `dark`, or a name, a font's family), and declares
  it again when that changes (the theme's look, the fonts read: through
  `settings::show_resolved`; the icon themes once listed). Never bake it
  into the label: the label stays "Automatic", and `choice_shown` adds
  what it comes to wherever a label is shown. An Automatic that tries
  engines in an order says it with `SettingSpec::tries` (each choice and
  the name of its owner's requirement it needs, from the same list the
  runtime tries: `document::AUTO`): the dialog, which probes every
  requirement when it opens, outlines the first found
  (`SettingSpec::with_found`). Never probe to say it elsewhere: a probe
  starts a helper. A record's own choice,
  whose labels its owner writes, says it the same way: "Automatic
  (bat)" (a language's grammar, `language_records`).
- **A choice that does nothing here** says so as it is offered
  (`SettingConstraints::unavailable`, each with why): its owner declares
  what it knows (`SettingSpec::unavailable`: `ui.title_bar`'s two values
  where X11's window manager keeps its frame), declared again as it
  changes; a choice
  that needs a requirement (`tries`, or `needs` for one Automatic does
  not try: MuPDF) is unavailable where the dialog's probe found it
  missing (`SettingsView::spec_shown`, `SettingSpec::with_missing`, its
  why the Plugins page's words). The dialog offers it dimmed with why (a
  list's row, under its name; a segment's tooltip), never chosen by a
  click, a cycle or the arrows (`SettingSpec::step_choice`), said
  disabled to a screen reader. A value among them set otherwise (the
  file, an agent, a tool gone since) is kept, never refused nor
  rewritten (a synced file serves other machines), and its row says it
  "does nothing here". No command answers a setting's spec to agents
  yet (`settings.check` and `settings.apply` take values), so an agent
  reads none of it, and the answer of `settings.apply` stays its save's
  id. Never probe to say it:
  only the dialog's probe and the owner's knowledge. A long list (fonts,
  icon themes) has none yet.
- **What a setting's owner warns of now** (an index past its room:
  `fulltext.mb`, `semantic.mb`) is its spec's warning
  (`SettingSpec::warning`), one sentence that says what follows and what
  to do: the dialog draws it under the row's description, marked as a
  warning, and shows the row while its page is folded (above); a screen
  reader hears it after the description. No agent reads it: no command
  answers a setting's spec yet. Its owner says it from what it knows (the
  harvest asking its room before each batch and after what makes room,
  `Indexer::room_left`; the room changed, the plugin turned on, what it
  keeps beside changed, read on a worker), declared again only as it
  changes, never probed for it; it is never saved, and goes with the
  setting.
- **A choice of looks** (Colors from's palettes) gives each value a
  swatch (`SettingSpec::swatches`, the colors of a miniature window, as
  data): the dialog draws it in miniature before each value's name, in
  the choice's list and on its control, in the colors the value would
  give now; nothing is added under the row. Declared again when what
  they show changes (`settings::show_resolved`), each made again only
  when the desktop's colors, the system's look or the theme moved. Such a
  choice always opens as the list that narrows, however few its values
  (`settings_view::narrows`). While its list is open, the row
  highlighted (by the keys, the pointer or what is typed) is previewed
  (`settings::previewed`): its owner wears it as if chosen, nothing is
  saved, and closing the list without taking it (Escape, a click
  outside, a page changed, the dialog closed) shows what holds again;
  no list is hidden while its preview stays (`close_lists`). One taken
  stays shown while the save that carries it waits or runs (asked of
  `Settings::save_status`, the dialog open or not), and no longer once it
  ends, whatever changes the setting after; a value taken that is the
  one held sends nothing, so nothing waits. An owner that reads such a
  setting asks `previewed` first (`ColorSource::chosen`).
- A setting that applies only while a switch is on says so with
  `SettingSpec::under(switch)`, one that applies only with some values
  of a choice with `SettingSpec::under_choice(choice, values)` (the
  startup folder under Open at startup's A chosen folder), and is
  declared right after it, in its section: the dialog draws it indented
  beneath and unavailable (dimmed, announced as disabled, its changes
  refused) while the switch is off or the choice has another value
  (`SettingSpec::applies_with`). Its owner still reads both: `under` is
  how it is shown, not what it means.
- The owner states the order too, by declaring in it: a section shows
  its settings as they were first declared (`SettingSpec::order`).
  Declared again, or by a plugin turned on again, a setting keeps its
  place. Never sort a page by key or title.
- **Essential or folded (ADR-072).** A setting is folded under its page's
  More settings unless its owner marks it `SettingSpec::essential`:
  people are divided on its value (the theme, dates, autoplay), it
  decides what other programs or machines see (where notes are kept,
  private folders), or it acts on files without asking (a drop). Not
  when Automatic suits nearly everyone (an engine), it tunes resources
  (memory, history), it is a detail of the look, or it is changed where
  it is used. `crates/skwir/tests/settings.rs` keeps them to four a page
  and twenty in all: a new essential takes another's place.
- Titles are sentence case, without the plugin's name. Descriptions say
  what changes for the user, not what the key is called, in sentences.
  **The description is one sentence that stands alone**, in at most 30
  words: a row shows it (ADR-072). What each choice does, examples and
  exceptions are a message of their own after it, its `more`
  (`settings::Description`: `(words!(…_description = "…"),
  words!(…_description_more = "…"))`), shown under it in the row's
  tooltip and heard with it by a screen reader; never one message cut
  where a sentence ends (ADR-139).
  Choice labels are a word or two; the description explains them.
  `crates/skwir/tests/settings.rs` checks the titles and the sentences
  of every plugin's settings.
- **Secrets** are a record's `secret` field only: they go to the desktop's
  keyring (`skwir_platform::secrets`, on a worker), and the settings file
  only says one is there. Never put a secret in any other kind of
  setting. What the dialog asks of a record's secrets runs in the order
  it was asked, one job of a record at a time
  (`settings_records::keyring_job`): what a change not kept gives back
  never lands over what a later Save kept. A Save reads what a field
  held before changing it, to give it back, only for a record edited: a
  record added has a new id, which holds nothing, so its give-back is a
  Forget, and a keyring that confirms each read (KeePassXC's option)
  asks nothing more of it (`change_secrets`). What the keyring
  answers once the dialog is closed is kept without it (`KeyringDones`):
  the record saved in its list as the settings hold it, or the keyring
  left as the list says and why said. Test the keyring only through
  `tools/test/private-keyring.sh`, never against the user's.
- Renaming or moving a key: people use skwir (0.1.0 and on), so call
  `Settings::rename(old, new)` before declaring it, and the user's value
  follows; `Settings::check` tells a file still saying the old name the
  new one, or, where it says the new one too, that the old is not read
  (`ui.narrow_folders` is `ui.quick_filters`). A plugin given a new id
  names the ones it had
  (`Plugin::former_ids`): its toggle follows it from each, and it moves
  its own keys in `register` (the books plugin, once `epub`, ADR-106).

- **What lets agents do more is changed by the user alone**
  (`SettingSpec::for_the_user_alone`): `settings.apply` from an agent or
  a script that would change it is refused (`check_save`), never asked
  about. Give it to a switch that widens what an agent may ask for
  (`encryption.agents`), beside what the exclusions already refuse.

## Where a setting goes

The key is the owner's; the page is the subject's (ADR-072).

- **The key.** One about a plugin's content (an engine, the player of
  audio and video) is that plugin's, even when the shell reads it, so
  turning the plugin off takes it away. One the shell applies to several
  plugins' content is a namespace of the shell's own: `reading.*` (the
  reader, reading mode, the colors code is drawn in: shared by
  documents, books, comics, Markdown and the code view); `notes.*`
  (each store's Read and Write, the core's, declared by
  `App::register_notes_store`). `ui.*` is how Skwir looks, `core.*` what
  it does.
- **The page.** A setting names the page of its subject
  (`SettingSpec::page`, one of `skwir_core::settings::page`), whoever
  owns its key: the Tags plugin's settings stand on Tags and notes,
  beside where notes are kept; an engine stands with how its documents
  read, the terminal's shell with the program commands run in. One that
  names none is on its owner's page (`core` on General, `ui` on
  Appearance, `reading`, `notes`, `privacy`, `keyboard` on theirs), and
  a plugin from outside skwir has a page of its own. None of skwir's own
  plugins has one (`crates/skwir/tests/settings.rs`).
- **The section.** A page lists the order of its sections
  (`settings::BUILTIN`); a section it does not list follows, where its
  first setting was declared, and what has no section comes first. A new
  section of one of the dialog's pages goes in its list.

## The file is shared

- Another skwir, a hand edit or Home Manager (`programs.skwir`, merged
  at each activation) may change `settings.toml` while skwir runs. A save
  writes the keys this process changed (`Settings::set`, `apply`,
  `rename`) over the file as it stands, and takes in the rest; never the
  whole table it holds.
- What changes in the file, or in the data file, is taken in as it
  changes (`settings::follow` watches their folders;
  `Settings::reload`), under what this process changed and has not saved
  yet, and reaches its owners as a change made in the dialog does
  (`settings::changed`): a plugin turned on or off there is. A setting
  that needs a restart waits for one, as from the dialog.
- A file that is no TOML is never written over: the save fails and says
  why, and nothing is taken in from it until it is fixed.
- **State is not a setting (ADR-056).** What skwir keeps of the window as
  it was left (its layout, tabs, last folder, hints shown) is declared
  `SettingSpec::state` and kept in `state.toml` in the state folder
  (`folders::state`), never in the settings file.
- **What the user makes is not a setting (ADR-057).** What they make in
  skwir through its commands (saved searches, pinned tags, tags' colours
  and exclusive categories) is declared `SettingSpec::data` and kept in
  `data.toml` in the data folder (`folders::data`): theirs, so one that is
  no TOML is set aside, never written over. A key kept apart found in the
  settings file (a hand's edit, an earlier skwir's) is read until skwir
  keeps its own, which then replaces it whole: never merged with it, so a
  colour taken away stays away (`Settings::declare` reads the key from its
  file, a save sets it so). The settings file is never written for it;
  `settings.check` notes that it is no setting. Only what the dialog
  changes is a setting.
- The settings file may be read-only (Home Manager's link): a save writes
  through a link to where it leads, says when it cannot, and undoes the
  change; the dialog says so above every page. A change of state or of
  the user's data never touches the settings file.
- `settings.check` judges a file or a table as the dialog judges what is
  typed (`SettingSpec::check`, its owner's check given `Beside::File`); a
  new kind of setting is checked there too. A key kept apart (state,
  data) is noted there: not a setting, read only until skwir keeps its
  own. A shortcut to a command nothing has is a problem, unless it is
  named under a namespace nothing there registers (a plugin that is off,
  the window's own with no window): it waits for it. Home Manager's
  module runs it while the configuration builds.

## The dialog

- It is a self-contained entity: it holds the `App`, never the shell,
  and closes through an event, so it can move to a window of its own. A
  menu it needs (a Exclusions page row's) it asks for through an event too
  (`SettingsEvent::Menu`): the window's context menu, drawn above it,
  whose items run the dialog's own `ui.settings_*` commands; it never
  draws a menu of its own.
- A row's title and description keep a share of the row whatever the
  control (`TEXTS_SHARE`, a share rather than a width, so a large text
  size in a narrow window still fits: ADR-117), and their widest word, and
  the control gives way in what is left, never cut at the card's edge. A
  choice is segmented buttons only while they fit beside that
  (`elements::adaptive::Fit` measures both forms; no character counts),
  else a dropdown. A text field narrows before the texts do. Where even
  the control's narrowest leaves the texts less, it goes on a line of its
  own under them, against the right edge: a setting's row and a plugin's
  are an `elements::beside` (ADR-010, amended 2026-11-12). Their texts
  start at their share and never under their widest word, taffy's least
  width for a text since gpui 0061 (never at their own widest line where
  shorter, `Beside::fit`, as a toast's sentence does: taffy measures
  their notes, an icon beside a line, at their whole length); the
  control's narrowest and natural widths are measured on it, and a
  choice's forms (its `Fit` says their widths to the row,
  `adaptive::versions_laid_out`). The control is as
  wide as the form drawn, chosen once the row's width is known (gpui
  0079's `fit_content` basis), and the texts take the rest: a dropdown in
  place of the buttons leaves them the buttons' room. An empty revert slot
  gives way only once the control beside it is at its narrowest and still
  does not fit (`revert_slot`).
- **The pages are listed while there is room**: beside the page while it
  keeps `PAGE_LEAST` there at the text size (`settings_view::lists_pages`,
  from the window's width, known before layout). Narrower, the page's
  title in the header is a button that drops the pages down
  (`page_menu`, one `page_entries` for both), with the list's keys and
  focus (`nav`: Up and Down step the pages, the list staying down and
  the page brought into it, Enter and Right go into the page, past the
  search field, Space opens, Escape closes), and the search field stands
  under the header, after the button in the stops' order. The menu is
  the narrow dialog's alone: a window widened while it is open closes it.
  The pages dropped down are a dropdown's list, not a menu: the window's
  context menu stays the only menu the dialog has.
- **Automatic says what it gives**, as a popup's setting row does
  (`docs/invariants/shell.md`): while the default is chosen, the segment
  it comes to now is outlined in dashes (`controls::now`; every segment
  keeps room for the outline, so marking one moves none), and Automatic
  is named "Automatic, now Dark" to a screen reader; a dropdown, its
  list and the revert button's tooltip say "Automatic (Dark)"
  (`SettingSpec::choice_shown`). What it says is Automatic's own answer,
  whatever is chosen: the revert tooltip of a Theme set to Light names the
  look the desktop's preference gives, Fonts from set to GTK names where
  Automatic reads (`Shown::automatic_dark`, `fonts_automatic`), never
  what the choice gives. A name that is no choice (a desktop's own
  fonts, Plasma) outlines nothing and is said in words alone.
- **A long list narrows.** A dropdown of more than
  `settings_view::FILTERED` choices (the icon themes, bat's themes), and
  a font's however few (the code font's monospaced families may be),
  opens with a field that keeps the choices holding every word typed,
  its list drawn a row at a time as it scrolls (`settings::Narrowed`),
  twelve rows or fewer where the popover leaves less under the row: the
  list gives way, never the field nor a font's specimen; Up, Down and
  the page keys move its highlight (`ui.list_move`, which the dialog
  lets through), the pointer too, Enter takes it, Escape closes the list
  alone. The arrows on its control open it rather than step: each step
  would apply its choice (a font loaded for each one passed). A font's
  list writes the choice highlighted in itself, beneath it, and only
  that one (ADR-073): a family drawn is loaded and kept by the text
  system. Choices listed on a worker while the list is open replace its
  own, what is typed kept.
- **A text size's choices are written at the size each gives**, in its
  part's font (the interface's for Text size and Files text size, the
  reading font, the code font: `settings_view::written_at`), each label
  in a rem of its own on the list's one left edge, its row as tall as
  it needs. The control itself stays at the dialog's size.
- **A slider** (`SettingSpec::slider`, `controls::slider`) is a whole
  number's track and knob, its value written after it in its unit
  (`SettingSpec::written`: a slider of milliseconds says "1.5 s",
  `unit_of`, its key saying what it keeps: `_ms`) in tabular
  figures, in the room of its longest end, so moving it moves nothing
  else. Its knob stops at the steps. Held, it follows the pointer over
  the whole window, worn as it moves wherever its owner wears what is
  previewed (`settings::Sliding`, as a palette's list is: the window's
  own settings), and saved once let go, shown until that save ends;
  closing the dialog while it is held shows what holds again. Left and
  Right step it, Page Up and Page Down by a tenth of its range (at
  least two steps), Home and End to its ends (`ui.settings_adjust`'s
  `to`). A screen reader hears a slider, its value as written.
- **The fold.** A page with essentials shows them, under their sections,
  and folds the rest under More settings (N) at its end; unfolded, it
  shows all, in order, and stays so (`ui.settings_unfolded`, the
  window's state) until folded again. The fold's chevron points where
  the page goes, as a list's Show more does: down on More settings, up
  on Fewer settings (a right one, in a settings window, opens a page). A page without essentials folds
  nothing. What a page reached shows whether folded or not, until
  another page is reached (`SettingsView::revealed`): every setting that
  differs from its default, the one a link pointed at, a plugin's
  settings reached from its Settings button, and one whose owner warns
  of something (`SettingSpec::warning`), from when it warns, so that its
  row never goes as its warning does (`settings_view::shown_folded`).
  The search finds every setting, folded or not. Never hide a setting a
  mode or a link would then not find, nor what a setting warns of.
- **Sections alike are a table** (`settings::blocks`): consecutive
  sections of a page made of the same settings (titles and kinds, in
  order) draw as one, a line a section (its title and its first
  setting's first sentence), a column a setting, its controls named
  "section: title" to a screen reader. A choice there is a dropdown. A
  section of records or a setting under a switch is never a column. Its
  lines are essential or folded together.
- **A list is a list, not more settings.** A records setting's records
  are drawn inset in its card, under its own row, in smaller rows a line
  apart (`settings_records`), never as rows like settings; an empty one
  says so (None found for a list its owner fills, None yet for one the
  user does). One longer than `settings_records::FOLD` has a filter over
  its words, which says how many it found, and shows its first rows until
  unfolded, or until a record is added to it: what was just added is
  shown where it went. A record's own choice steps by Left and Right, as a setting's
  does, its popup under its right edge, inside the dialog. A list is
  parsed once for each text it has (`SettingsView::parsed_records`),
  never per frame or per record.
- **Every list edits a record in one form,** over the dialog, the form
  Network's servers are added in (`App::ask_form`,
  `settings_records::record_form`): Add opens a new one's (its title the
  owner's `record_add`), Edit the record's ("Edit “name”"); one refused
  by the list's check is asked again saying why; never a form drawn in
  the list. Each field is the control the dialog gives its kind of
  value: text, a whole number, pairs (Add, Remove), a secret (kept in
  the keyring), a choice (`RecordField::choice`: up to
  `settings_view::SEGMENTED_MAX` as buttons, a dropdown where they do
  not fit, more as a dropdown; a file's value no choice is, a newer
  Skwir's, is kept for its owner to leave the record out, and kept
  through every change of the list while its record holds it, the
  others editable, its form's choice a dropdown saying it, never buttons
  that would choose another; one typed or applied anew is refused), on
  and off as a switch (`RecordField::toggle`). A text field may say
  what it takes (`RecordField::reference_with`: its `?` and F1, offers
  as it is typed, ADR-137) or suggest the values the
  list's other records hold (`suggesting`: a submenu's name, chosen with
  the icon a record holding it has, `Choice::sets`); an icon
  (`RecordField::icon`, `FieldKind::Icon`) is kept by its name
  (`registry::Icon`; one a file holds that names none, a path, is kept
  as written while its record holds it as stored, the rest of the list
  editable and nothing drawn for it, never given to another record (a
  suggestion sets none for it, a submenu's icon is never it); typed or
  given anew it is refused, and a file checked as it stands
  (`settings.check`, Home Manager's build) is refused it), drawn inside a
  text field where it says so
  (`inside`), shown while that field holds text as written
  (`shown_when_written`); one naming
  a submenu suggests the context menu's too (`suggesting_submenus`: Open
  With, Compress), said by the menu's words and kept by its id
  (`settings::submenu_kept`, `@open_with`), the field showing the words
  and answering the id while left as chosen, or typed as they are said;
  a name of the user's beginning with `@` is kept doubled
  (`submenu_typed`, `@@Work`), never read as the menu's, and said as
  written (`submenu_named`); the list's row says it
  before the record's name, muted, then the sign between two steps of a
  path (`sides::onward`: "Recorders › Record images"), none where it
  names a submenu no item of the menu names any more. A text field may
  say what its text comes to under it as it is typed (`described_by`, a
  data command: what a command line runs). A choice whose values are
  groups of the context menu (`of_menu_groups`, ADR-099) says after
  each, muted, the group's first two rows, read from the menus as the
  form opens (a file's, then a folder's, then the background's;
  `menu::group_examples`, the asking owner's own rows left out): never a
  list of names written beside it. A field says what it is only where
  its label and choices do not (a Name, a Runs, no). One toggle
  of a list the user builds may be its record's tick on the row
  (`ticks_row`, a custom action on or off): turned there, saved at once,
  refused whole as Save would, and absent from the form. A list its owner keeps elsewhere is
  answered from memory (`ui.languages` reads no grammar there; asked off
  the window's thread, by a script or an agent, it checks the combined
  grammars waiting first, ADR-110).
- **A list its owner keeps elsewhere may be grouped** (`RecordSource`,
  ADR-150, 6): its answer names `groups`, each record under its
  `group`'s heading as the Exclusions page heads its categories (the
  title, how many it holds, a `switch` that runs the owner's command, its
  records dimmed while it is off), a record's `tick` a box before its
  words, a `note` under the list, and `dimmed`, every record dimmed
  where the list does nothing (Kept live under skwird's system service).
  A switch or a tick runs its command
  with `on`, the value it is to have; a command left empty is no button.
  One that adds folders (`RecordSource::adding_folders`) opens the
  system's chooser first. Nothing of this is the owner's to draw.
  What its commands run with is `settings::RecordId` (`{ "id" }`), which
  an owner's command takes as it is.
- **The AI page lists every model found** (ADR-093 as amended
  2026-12-09, `docs/invariants/models.md`): a plugin's own line for the
  pack it uses, saying the pack's id, and the window's list of the
  others (`ui.models`, `settings_packs.rs`), declared while it has a
  line and read on a worker when the dialog opens, when the page is
  shown, each time it is listed and when another list of the page moves
  (`SettingsView::follow_models`). The window tells the lines apart by
  the ids they say, never by which plugin says them, and hands a pack a
  line says to that line's Remove.
- **Data is written by its owning command, off the window's thread.**
  `settings.apply` takes no `data` setting; its command changes it
  through `Settings::set` and saves it on a worker when asked from the
  window (a save holds the settings' writer across the file's write),
  the changes queued in the order made (`ui.grammar_choose`, as the
  pinned tags do, Kept live's `Kept::edits`), and where it is asked
  otherwise; the window is woken once it is kept (`App::wake`): an owner
  keeping a list elsewhere moves its `RecordSource` and wakes.
- **Changed by you** lists what differed from its default when it was
  reached, settings and plugins (`PluginInfo::enabled_by_default`), each
  with its way back, then Restore all; its count in the sidebar is live.
- A change moves nothing. The revert button has its place in every row,
  empty while the value is the default (`settings_view::revert_slot`, the
  Keyboard page's rows too), and the save's status follows the page's
  title on its line: changing or restoring a value never reflows a
  description or changes the form of a control.
- Changes apply immediately, each through `settings.apply`: switches and
  choices on click, text and numbers on Enter or blur. The core accepts
  one save at a time, so the view queues later changes and sends them as
  one batch when the running save ends; it waits the same way for a save
  started elsewhere. The window's own changes do too, its toggles and a
  `settings.apply` run from a menu or the palette (`settings::remember`).
  What has no view to wait in (a record the keyring answered once the
  dialog closed) claims the next save's turn on its worker
  (`SaveTurn::after_running`: woken as the save running ends, however it
  ends, never by looking again and again; waited for and claimed under
  one lock, so no save begun meanwhile comes between), reads its list
  only then, and saves it there (`SaveTurn::save`), so that a save that
  fails is said and the keyring given back; a turn not used is given
  back (`SaveTurn::give_back`), none said to have run.
- Without a window, `settings.apply` completes persistence and settings
  callbacks before returning; a failure is a command error. A headless
  caller must also refuse a save when startup fell back to memory after a
  settings-file load failure, even after its warning was consumed. The
  window keeps its asynchronous SaveState protocol, including calls over
  its control connection: lifecycle callbacks can stop that connection.
- A failed save restores the live value and shows the reason on the row.
  Invalid text never leaves its field.
- A save syncs the file and its folder (`Settings::write_whole`), which a
  disk busy with other writers can hold for seconds. A test of the
  window's protocol waits for its save's `SaveState` to leave `Saving`,
  woken by the waker, under a deadline for a hang, not a measure
  (`core/tests/settings.rs`).
- The view reconciles against `Settings::revision` and
  `PluginHost::revision` when the core wakes the UI; it never reads the
  schema per frame.
- It is not a deferred draw (its dropdowns are, and gpui cannot nest
  them); it stays the last overlay child of the shell root.
- `ui.settings` takes `{ "key": "plugin.option" }` or
  `{ "page": "plugins" }`; a plugin's id as the page goes where its
  settings are, as the Plugins page's Settings button does. `filter`
  narrows the Keyboard page's list or the Plugins page's, and `role`
  picks the Exclusions page's list (`agents` brings Secrets up). Report
  a problem whose remedy is a setting with `App::notify_about_setting`
  (or `Shell::set_status_about`): its toast links to it.
- **The dialog finds everything alike** (`collate::Words`): every word
  typed in one of a thing's texts, case and Latin accents folded as names
  are ordered ("ecole" finds "École"). The search, each page's filter, a
  long dropdown's field and a long list of records' ask it; the Keyboard
  page's keys are matched as keys (`keymap::finds`). What a search found
  is kept for its query, the words said (`words::revision`) and the rows
  and plugins as listed (`settings_view::SearchFound`): found again once
  one moves, never each frame.
- **A page that lists many has its own filter** above the list: the
  Keyboard page's (an action's words or its keys), the Exclusions
  page's and the Plugins page's (every word typed in what a row says, a
  category's or a group's name or line keeping the whole of it). Escape empties it, then
  closes the dialog (`SettingsView::cancel_filter`, as the search
  does); Enter goes to the first row it kept.
- **The Plugins and Exclusions pages list by name**, as file names are
  (`collate`), never in a declaration's order: the plugins' groups
  (Essentials first, those from outside skwir last, ADR-153) and their
  plugins (`settings_view::headings`, `by_name`; the search's and
  Changed's plugins too), the exclusions' categories,
  groups and rows (ADR-125, 13). The pages and a page's settings keep
  the order they are declared in, which says what goes with what, the
  plugins' own pages after them by title, as names are ordered; the
  Keyboard page lists by place, then as bound, the actions with no keys
  by title, as is the new shortcut's list of commands.
- **An icon beside words that may wrap is `controls::noted`**: the
  words wrap in the room left, the icon by their first line in a holder
  one line of them tall (an empty text, so it follows the text size).
  Words beside an icon in a plain flex row wrap too (vendored gpui 0061),
  but the icon stands in the middle of all their lines.

## Plugins and their requirements

- Plugins are toggled with `plugins.set_enabled`, which runs the
  lifecycle callbacks on a worker and persists the choice.
- **A plugin is on when its own tick and its group's switch both are**
  (ADR-153, 2). The tick is `plugins.<id>.enabled`, the switch
  `plugin_groups.<group>.enabled` (`Group::switch_key`), neither a
  declared setting: `plugins.set_enabled` sets a tick, `plugins.set_group`
  a switch (refused for Essentials, which has none), and a change of
  either by hand or by another skwir (`plugin::is_choice_key`) reaches
  the host through `PluginHost::settle`. A switch never turns on a plugin
  whose tick is off, one off by default included; a tick changed while
  its group is off is kept. A page shows the tick (`PluginInfo::ticked`),
  what is on is `enabled`, and `settings.check` holds both kinds.
- **What a later version adds is decided once** (ADR-153, 3), written
  and recorded by the window's start alone: `PluginHost::take_stock`
  before the plugins are added, `found_all` after. A start without the
  window (`skwir cmd`, `skwir view`, `skwir index`) decides alike, in
  memory alone (`take_stock_apart`): nothing written, nothing recorded,
  the same plugins on as in the window. The record is the state file's `core.plugins_known` (each plugin and group
  with the version that first found it, `""` for what was there when it
  began; none from outside skwir). With `core.later_plugins` off, an
  addition to a group that is on is written unticked, a group added is
  switched off; one in a group that is off waits for its group;
  Essentials' come. Where the settings cannot keep it
  (`Settings::writable`: Home Manager's read-only file; with
  `mutableSettings` it is writable and kept as anywhere else), the same
  is decided in
  memory (`PluginHost::unkept`, off while the settings say nothing of
  that tick or switch), nothing is written, and the addition is left out
  of the record: decided again at each start, New until one that can
  write it. The start that first keeps the record adds nothing, whether
  the settings can be written or not. New is a plugin's or group's
  version being the one running (`PluginInfo::new`,
  `PluginHost::group_is_new`).
- **How much of Skwir to use is asked once** (ADR-153, 5 and 6), by
  `PluginHost::ask_how_much` at a look of a window of the user's own
  (after `looked_at`, on a worker), in a toast that stays
  (`App::ask_quietly_counted`, owner `plugin::QUESTION_OWNER`): only by
  the window's start, where the settings can keep the answer and hold no
  choice of plugins (no tick, no switch, no `core.later_plugins`), where
  `core.plugins_asked` (state) says it never was, and where a group has a
  switch; once a start, a later look reading nothing. Counted asked as it
  is shown: the window tells the core the first time it draws it
  (`ToastState::question_drawn`, `App::question_drawn`), never as it is
  queued, where it may wait behind another question and go unseen with
  its window, to be asked at the next start. Its answers run `plugins.answer`
  (asked only, the user's alone): every switch and `core.later_plugins`
  on, or off with an Undo that keeps everything; Choose… opens the
  Plugins page. A choice of plugins made meanwhile takes it back. A tool
  that starts a window over empty settings to measure or picture it
  seeds `core.plugins_asked` in the state file (`idle-pss.py`,
  `startup_order.py`, `readme.py`).
- **A plugin off by default may be offered, once** (ADR-153, 11):
  `Plugin::suggested`, answered while it is off, gives the question, its
  button and what to look for on this system. `PluginHost::suggest` has
  it looked for once a start, after the question above and never in a
  start that asked it; only for a plugin the user neither ticked nor
  unticked, its group on and `core.later_plugins` not off. One is offered
  a start (`plugin::SUGGESTION_OWNER`), counted in
  `core.plugins_suggested` (state) as a window draws it, closed or not. A
  look reads what may be remote or slow in jobs of its own, and tells
  (`Found::tell`) what the plugin would show, not that a program is
  installed. Neither core nor the shell names the plugin.
- `Plugin::requirements` lists external tools with a probe. Probes touch
  the filesystem: the dialog runs them on a worker when it opens, never
  during registration or rendering. A requirement that is one of skwir's
  own helpers says so (`Requirement::helper`, which
  `process::Worker::requirement` sets), one that another way of the
  plugin's stands in for (a second engine, MuPDF beside the built-in
  books') is an `alternative`, and one that is part of what another of
  its plugin's brings (a plugin set of the GStreamer the media helper
  plays with) is `within` it, listed only where that one is found:
  without the helper, nothing is known of it. What a group lacks (ADR-153, 8,
  `plugin::lacks`) is its plugins' helpers not found, each once with what
  stops: alternatives only where their plugin names several and none is
  found, then one line naming them all, any one doing, what stops their
  plugin's title (`Lack::one_of`); never a program of the system's, which
  its plugin's row says alone. A heading says it as a row does ("… not
  found — …"), muted where its group is off as a row of a plugin off is.
  Nothing missing switches a group.
- **A missing helper names what installs it** (ADR-041 amended): the
  package that holds it, where the Linux packages built skwir, or the flag
  of Nix's package that builds it, as `skwir_platform::packaged` reads
  them from `tools/package/packages` (compiled in) and the build's marker
  (`SKWIR_PACKAGES=linux|linux-git|nix`, which `deb.sh`, `rpm.sh`, the
  PKGBUILDs and `package.nix` set; `skwir-git`'s packages named with its
  suffix); the helper itself in a build from the source or
  a bundle that carries them all. `Worker::requirement` carries it
  (`Requirement::installer`, a `Lack`'s `installers`), and every sentence
  saying a helper is missing, on the Plugins page or in place of a
  preview, asks `packaged::install` and says the package ("skwir-documents
  installs it") or the flag ("turn on withMermaid in Skwir's Nix
  package"), each a message of its own, never a name put where another
  is.
- **Helpers answer `--probe`.** One of Skwir's own helpers is probed by
  starting it with `--probe` (`process::Worker::requirement`, `probe`),
  the first thing every helper answers: it checks what it opens itself
  (PDFium's library, GStreamer's playback plugins) and exits 0 when it can
  work. A helper whose linked libraries are missing never starts, so it
  is not reported installed where only its program is. A new helper
  answers `--probe` too, with a test.
- **A helper says how far it went** as lines `progress <done> <total>`
  on its standard output (`process::PROGRESS`), at most every tenth of a
  second, its answer the last line; Skwir follows them as it runs
  (`process::run_helper`), with a time limit counted only while it runs.
  The print helper says its pages drawn, and its shrink mode the images
  it went through.
- **Helpers answer `--build`** with the build of Skwir they are
  (`SKWIR_BUILD`: the version, plus the commit in a release build not made
  from the version's tag, from `tools/build/identity.rs`, which the
  helper's build script includes; About and `skwir --version` say it too).
  Skwir asks only after a call of the helper failed (`process::explain`)
  and then says, after the failure, that a helper of another build may be
  why. It never refuses one for it, since most calls work all the same. A
  new kind of call of a helper explains its failures this way where they
  are reported, never for a cancellation.
- Plugins that capture preferences at registration implement
  `on_settings_changed` and refresh only the affected providers. It is
  told of the plugin's own settings, and of those of core's it names in
  `follows_settings`: one it tests for without naming it never comes.
  Read-through preferences need no hook.
- Lifecycle callbacks are serialized and must not enable or disable
  plugins recursively. Registry and settings locks are released before
  invoking them. Never invoke them from a UI render.
- A plugin turned off declares nothing: `Settings::declare` refuses a
  key whose owner (`SettingSpec::owner`) the registries' gate has closed
  (`Settings::gated`), so a worker of the plugin that declares late
  (once it read what the copy is) leaves no setting behind. The host
  closes the gate before it withdraws.

## Privacy

- Never trace settings values: paths and shell preferences can be
  private.
- Exercise saves against an isolated config directory, never the user's
  file.
