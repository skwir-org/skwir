# ADR-158: A package is a folder shown and opened as one file

Status: accepted 2026-12-01, from skwir-org/skwir#25 (a Mac's
applications opened as folders). Built on Linux, its tests with a test
standing for macOS's; the macOS code is compiled only (ADR-035), its
tests run in the full checks' macOS job.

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
   - nothing dropped on it goes into it;
   - its extension sorts and groups it.

   It is typed by its name (`Entry::inode_type` is `None`), and nothing
   is read to show it (`Entry::content` is `None`): no preview,
   thumbnail or field reads a folder as a file. Its icon is the system's.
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
- Until packages are typed (below), an application's type is said from
  its extension ("APP file").
- Linux and Windows are unchanged: no test is installed there.
- Tests run on every system with a test standing for macOS's
  (`package::stand_in`: `app` and `rtfd`).

## Next

To amend this, after it lands:

- packages typed by the system ("Application" rather than "APP file");
- files dropped on an application opened with it.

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
