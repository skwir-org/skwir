# ADR-158: A package is a folder shown and opened as one file

Status: accepted 2026-12-01, from skwir-org/skwir#25 (a Mac's
applications opened as folders). Built on Linux, its tests with a test
standing for macOS's; the macOS code is compiled only (ADR-035), its
tests run in the full checks' macOS job. Amended 2026-12-04: `with`
is checked as an application on disk (below).

## Context

- **On macOS an application is a folder** (`Mail.app`), and so are other
  things Finder shows as one file: documents (`.rtfd`), photo libraries,
  plug-ins. Finder calls them packages: the type the system declares for
  their extension conforms to `com.apple.package`. Skwir listed them as
  folders, so Enter on an application showed what it holds instead of
  starting it.
- **Skwir already tells two things apart**: what an entry is on disk
  (`kind`, what copies, moves and deletes act on) and what it is shown
  and opened as (`Entry::is_dir`, true for a link to a folder). A package
  is one more case of the split: a folder on disk, a file as shown.
- **Types are read only through `skwir_platform::mime`** (ADR-037),
  never from a list of extensions kept beside the system's.
- **Entries are made in about twenty places**, in several crates, and
  renamed: a fact worked out from an entry's name and stored on it must
  be set right by each of them.

## Decision

1. **A package is known by its name.** A folder is a package when the
   system says the type of its extension is one; a link to a folder,
   by its target's name, as a link is typed. On macOS: the type declared
   for the extension among packages (`UTType`'s
   `typeWithFilenameExtension:conformingToType:` with
   `com.apple.package`), never a made-up (dynamic) one. Elsewhere no
   folder is one. The binary gives core the system's test at start
   (`skwir_platform::mime::package_test`, `skwir_core::package::set_test`);
   core keeps no list. A place (a tag's, a server's) is named by people
   and is never a package.
2. **Worked out when asked, never stored.** `Entry::is_package` asks the
   test of the entry's type name each time. Each thread keeps the answers
   by extension (lowercased, at most a few thousand), so a name without
   a dot costs no lookup, and a sort of 100,000 folders asks the system
   once an extension. Nothing sets it at a listing, a stat, a rename or a
   search's hit, so none of them can leave it behind. The rule is
   general: an entry keeps what its source read; what follows from that
   is a method (AGENTS.md, Files and entries).
3. **Shown as a file.** `Entry::is_dir` is false for a package:
   - it sorts among files;
   - the columns view does not open it beside it, and the list does not
     unfold it;
   - a lens tests it as a file and does not look inside it;
   - nothing dropped on it goes into it (an application opens it,
     amended below);
   - its extension sorts and groups it.

   It is typed as the system types packages (amended below; at first by
   its name), and nothing is read to show it (`Entry::content` is
   `None`): no preview, thumbnail or field reads a folder as a file. Its
   icon is the system's.
4. **A folder on disk.** `kind` stays `Directory`. What sizes, counts or
   walks asks `Entry::is_folder_on_disk`:
   - its own size is no weight: the Size column is blank for it, as for
     a folder, and a selection's total leaves it out;
   - Properties counts what it holds when asked (Count), alone or among
     a selection;
   - its permissions and times read as a folder's.

   Copies, moves and the trash go by the kind, unchanged; a walk below a
   root finds a package and does not enter it (amended below, 2026-12-01).
5. **Opened by the system's opener, wherever a file opens**: in a
   folder, a search's results, the shelf. Open hands a package to the
   desktop's opener (`open_path`: `/usr/bin/open` on macOS), never to an
   application chosen by its type: typed by its name, it is a file no
   application here claims, and those claiming
   `application/octet-stream` would take it.
6. **In the Trash it is looked into, as a trashed folder**, never
   started or opened: the Trash's `location_of` and its trail's folders
   go by the on-disk kind, and so does `Pane::location_of`.
7. **Show Package Contents** (`open_with.show_package_contents`, in the
   context menu among what opens, `when` `package single`) shows what one
   package holds, as a folder. It is registered only where the system has
   packages (`package::known`). The `package` token holds where every
   entry selected is a package; `file` holds there too.

## Consequences

- Each caller of `is_dir` was read: those about what is shown keep it;
  those about what is on disk ask `is_folder_on_disk`. These are sizes
  and counts, the lens's reach, a name being written, a rename's
  folders, a selection's or a view's weight, the printed listing's size,
  the timeline's bytes and an edited buffer's slash.
- At first an application's type was said from its extension ("APP
  file"): packages are typed since (amended below).
- Linux and Windows are unchanged: no test is installed there.
- Tests run on every system with a test standing for macOS's
  (`package::stand_in`: `app` and `rtfd`).

## Next

Open With for an `.rtfd` waits for Open With off Linux (Launch Services
is not read: `docs/PORTING.md`).

## Rejected

- **A kind of its own** (`EntryKind::Bundle`, as #25 first proposed): a
  package is a folder on disk and a file as shown. A kind beside
  `Directory` made each check of the on-disk kind need a second case, and
  left `is_dir` true, so the views still opened it as a folder.
- **A list of extensions with a check for a file inside**: types are the
  system's (ADR-037), and the list missed document packages.
- **A flag stored on the entry**, set by a stat: quicker to ask, but
  every path that makes or renames an entry would have to set it.
  Worked out from the name, no path can forget it.
- **Asking each folder** (`NSURLIsPackageKey`): Finder's exact answer,
  its bundle bit included, at the cost of a read of each folder of every
  listing, a server's too.
- **Starting it only from a folder, browsing it elsewhere** (as #25 first
  proposed): an application found by a search opened as a folder.

## Amendments

**2026-12-01: walks stop at packages** (the user's call 6B on #25).
What a walk below a root finds as it would a file, it does not enter: a
package below the root is found itself, as the file it is shown as, and
what it holds is not (`walks::Below::is_package`; an index's answer or a
change inside one, `Below::package_above`, from `package::above`). It is
no folder left out: never counted as one (`ListingEvent::LeftOut`), no
hole in an index's coverage, and `excluded:yes`, which walks what the
exclusions leave out, does not open it; a walk asked of a package (Show
Package Contents, then a search) walks what it holds. So do the search
(its walk, the names indexes' answers and holes, the changes it
follows), the harvest of the indexes (what a plan moves into one, or a
folder renamed into one, let go of), the cleaners (met as an entry they
do not judge, so a folder holding one is not empty), tags' counts and
index (its own tags read), and the timeline (dated as a file). Usage
draws it as one block of all it holds, nothing drawn inside it nor lent
(`Node::drawn_as_folder`); its bytes and files are all it holds. Copies,
moves, the trash, Count and sizes go through it, as before. The walks'
fingerprint says whether the system has packages, so what was counted
where they were entered is counted again, and nothing is on Linux or
Windows.

**2026-12-01: packages typed by the system** (the user's calls 5A: 1A,
2A, 3A, 4A, 5A).

1. **How an entry is typed is one value**, `skwir_core::Typed`
   (`Entry::typed`): what it is whatever its name, a package by its
   name, or a file by its name. What types an entry after a lock is let
   go carries it: a selection's types (`App::selected_typed`,
   `targets_typed`), a drop, a menu's `kind:`, the player's queue, quick
   filters, custom actions, Find Similar. The platform types it
   (`mime::of_typed`, `of_all` for many); a path held alone is stat-ed as
   a listing would (`fs::typed_path`: a link as what it leads to). What
   only a file can be (an archive to extract, a picture, a PDF) asks
   `Typed::file`, which a package never answers. The pairs of a type name
   and an inode type it replaces took a package for a file of its name:
   a Keynote, Pages or Numbers document kept as a package was typed as
   the zip it is as one file.
2. **A package's type is the system's**: what it declares for the
   extension among packages (`mime::package_type`, macOS's
   `uttype::package_type`, asked once an extension), never the
   database's, whose globs name files. Its words and kinds are the
   system's: an application is a program ("Application"); a document
   package is a document, as `uttype::KINDS` now reads
   `public.composite-content` (which a PDF is too). A selection's package
   is its type alone, none of what a file's implies
   (`application/octet-stream`): nothing offered for any file's bytes
   takes it.
3. **A type the system declares without a MIME name** (an application)
   is named by its identifier after `x-uti/` (`mime::UTI`:
   `x-uti/com.apple.application-bundle`), a form no MIME type takes and
   of no kind's top level, found again by the identifier; never said to
   people, nor written for them (a custom action's types say its kind).
4. **The search's `type:`, `kind:` and `mime:`** take a package for a
   file, typed as the system types it: `type:file` holds, `type:dir` and
   `kind:folder` do not, `kind:program` finds applications. Where the
   system has packages, a names index is asked its folders for
   `type:file`, and the term has the last word on what it names.

Linux and Windows are unchanged: no package is typed there
(`package_type` is `None`). Checked on Linux with the stand-in and the
type a name gives; macOS's answers (`x-uti/com.apple.application-bundle`
said "Application", a program; an `.rtfd` a document) by a test the
full checks' macOS job runs.

**2026-12-01: files dropped on an application open with it** (the
user's call 8B). A package whose type is a program (`mime::is_application`,
the system's type for it, so after the amendment above) takes a drop:
what is dropped, from a pane or another program, is handed to it, never
moved into it, and no menu asks (`Look::application`,
`dnd::droppable_application`). The window runs the core command `open`
with `entries` and `with`, the application's path, which the open-with
plugin hands to the system's opener at once (`open::open_with_package`:
`/usr/bin/open -a <app> <files…>`, on a worker in the files' lane), the
application itself left out. A document package takes no drop, a file
as shown; nothing goes into either. Elsewhere `with` says opening with a
package is not available on that system: none is a package there.
Checked on Linux: the opener's arguments, which names are applications
(none there); `/usr/bin/open -a` compiled only.

**2026-12-04: `with` is an application on disk** (the review before
0.9.0, MC-3; 2a7fa06a). `open` with `with` takes the application's
whole path, never a word the Mac's opener would look up by name, and
the worker that opens checks it is an application there (a folder on
disk the system types as an application package, `mime::is_application`,
`open::is_application_at`), else says "… is no application". The opener
is watched, and one that ends badly is said, as Run says a program that
failed; an agent's or a script's call waits where it is and is answered
why. Checked on Linux by tests (a bare word, a relative path, a missing
one, a file named `.app` refused); the Mac's branch compiled only.
