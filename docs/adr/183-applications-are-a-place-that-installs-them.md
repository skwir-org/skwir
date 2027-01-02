# ADR-183: Applications are a place, which installs and uninstalls the user's own

Status: accepted 2026-12-31 (from PR 83, theHamdiz; the user's word: in
0.12.0, as a plugin). The aim: a
Mac's Applications folder on every system, where a file dropped or pasted
installs its application, one feature with the desktop's own installer
where it has one. The first part installs, on Linux, what is for the
user alone; the amendment at the end adds the system's packages.
Installing on a Mac and on Windows is left for later.

## Context

- **On a Mac** installing is a copy into a folder, and the folder is the
  list of applications. Linux and Windows have no such folder: what is
  installed is told by desktop entries and Start menu shortcuts, and on
  Linux an application comes as an `AppImage`, an archive, a Flatpak or a
  package, each installed another way.
- **Some desktops have an installer of their own** (Mandara's: a window
  asked by its shell's `apps` commands, a record of every file it wrote).
  Two programs that install to two places leave applications one of them
  cannot uninstall.
- **An application's file is written by strangers.** An `AppImage` is
  run to be asked its name by most tools; an archive can name paths
  outside its folder; a desktop entry holds a command line, a name for
  each language, and a version that is any text at all.

## Decision

1. **A plugin, `applications`, is the place** (`applications:`): in the
   sidebar's Places, each application with its own icon and its name in
   the user's language, sorted, searched and shown as any listing's, in
   the grid unless the user chose another view. Opening one starts it.
   What it lists is what the system says: desktop entries by their
   folders' precedence and their own rules (`Hidden`, `NoDisplay`,
   `TryExec`, `OnlyShowIn`); a Mac's Applications folders; Windows' Start
   menu shortcuts, all users' and the user's. The folders are watched
   while the place is shown, and nothing is read while it is not.
2. **Two things core gains**, for any location: `LocationProvider::view`,
   the view it is shown in where nothing remembers one, and
   `Verbs::open`, what opening its entries runs where they are no files
   (shared with ADR-184).
3. **An application's file dropped or pasted there, or Install… in its
   menu, is a plan the user reviews first**, always. The version already
   installed is replaced, never beside. What is installed is what was
   reviewed: the file's SHA-256 is taken then, and only a copy that has it
   is unpacked or given to Flatpak (`digest`), in a folder no other user
   enters. A program that already runs as the user could still change
   that copy; it could as well write to the user's own folders, which is
   all that is written here.
   **A plan given as data** (`apply_plan`) is held to its file: the step
   reads it again, and is refused where anything the review said of it
   (name, version, what it opens, its size, the sites it downloads from)
   is not the file's; and it is always reviewed, whoever wrote it, under
   words of ours (`OpRegistry::always_reviewed`).
4. **Each step says what the user should know of it** (`Operation::notes`,
   new in core, for any step): the application whose place it takes,
   where that has another name; another processor's; what it is and
   weighs; every kind of file and address it says it opens; for a
   Flatpak, the sites it downloads from, and that its file does not say
   what it opens. The review shows them whole under the step's own line,
   never cut, however many files are installed at once and whatever
   another step says; marks a plan's writer gives do not take their
   place.
5. **What a file says of itself is not taken at its word there.** The
   review shows the name the desktop will show, in the user's language
   (`Name[fr]`), with the plain `Name` beside it where they differ, for
   that is what the user will look for and what others call it. A version
   is one (a digit first, then letters, digits and `.+-_~^:`, 64 at most)
   or is not said: it stands in a sentence of ours, and could otherwise
   be another.
6. **Nothing of the file is run to learn that.** An `AppImage`'s entry
   and icon are read out of its SquashFS by a reader of our own, which
   reads those and nothing else, up to a bound for the whole image,
   whatever it says of itself; an archive's by its listing. A
   `.flatpakref` or a bundle that says a thing twice is refused: two
   readers would take one each; so is a reference longer than 1 MiB, never
   read in part (Flatpak 1.18 does take a second name 5 MB further on).
   One whose site is not reached by `https`, with no key to check what is
   sent, is refused; one with no key says so. The review names the file
   each application comes from, and the program an archive's starts.
7. **An `AppImage`, or an archive holding a program, goes to the user's
   own folders**: a folder of its own under Skwir's data, a desktop entry,
   an icon. Every path written is recorded (`registry.toml`), and
   Uninstall puts exactly those in the trash, each only where it lies
   where such a thing lies and is named as the record names it. Both are
   undone. An archive is refused whole for one path out of its folder, a
   link that leads out of it, a device, more than 16 GB or more files than
   an application holds. Of the entry it brought, its texts are kept; its
   command is written anew, to the program put in place. The kinds it says
   it opens are kept too, for the desktop opens a kind the user chose
   nothing for with whatever says it does; but never folders, `http:`,
   `https:`, `mailto:` or `file:`, which are no newcomer's. What the user
   chose (`mimeapps.list`) is not touched.
8. **A Flatpak is Flatpak's, for the user alone** (`--user`): no password,
   nothing done for another user. A `.flatpakref` is downloaded by it once
   the user applied the plan. It is given the copy, which is made in
   Skwir's cache, or beside the file where that is on an encrypted volume,
   so that nothing of it is in the clear elsewhere (ADR-172, 5). Cancel
   stops it. A Flatpak that does not answer refuses the plan: what is
   there is not known. Undo uninstalls what was not installed before, not
   what Flatpak brought for it to run on, said; an update by Flatpak has no
   inverse, and the review says so.
9. **A package of the system's** (deb, rpm, pacman's, apk, xbps), which is
   installed for everyone and as root, was told and not installed in the
   first part: amended below. What is Flatpak's for everyone is listed
   and opened, and Uninstall says why it does nothing. **On a Mac
   and on Windows** the place lists and opens; on a Mac Uninstall puts the
   application in the Trash, and on Windows it is its Settings'. A file
   dropped there is said not to be installed from here yet.
10. **One feature with the desktop's installer.** Where one answers, a
    file the user gives in a window, of a kind Skwir would install itself,
    is given to it: its sheet, its progress, its queue. One that is old,
    off or silent for 1.5 s is as none; given a file and then silent, the
    file is not installed a second time. Several files are given in one
    request. It is spoken to only where the program that listens is the
    user's own. An agent's or a script's file is always planned by Skwir,
    to be reviewed there. **The record is shared**: where the desktop has
    one, Skwir writes there, in its folder, format and names, and either
    uninstalls what the other installed; elsewhere Skwir keeps its own
    alike, and reads both. It keeps what it does not know in the record,
    and never writes over one that does not read.

## Consequences

- An application the desktop's installer put in a folder of the user's
  choice is outside what Skwir removes: neither uninstalled nor replaced
  here, it says so and stays on the record, whole.
- An `AppImage` or an archive on an encrypted volume is installed in the
  user's data folder, as asked: in the clear there, where that folder is.
- The desktop's installer reads Skwir's own record too from Mandara
  0.79.0 on: what was installed before it was there is listed, and
  uninstalled, by either. With an older one it stays Skwir's to
  uninstall, its entry listed by the desktop as any.
- Both take one lock while they write the record (`.registry.lock`),
  waited for ten seconds at most. A Mandara before 0.79.0 does not: a
  write between is seen by reading the record again under it, not
  prevented.
- Two of these steps have no inverse, and say so before they are asked
  (`docs/invariants/operations.md`): an application uninstalled by
  Flatpak, and one Flatpak updated.
- A plan whose steps have notes is applied or discarded whole: its review
  has no box beside each step.
- On NixOS, where the folder of what is installed is a link changed whole
  at each generation, a change made while the place is shown is not seen
  until it is shown again.

## Rejected

- **Running an `AppImage` to extract itself**: it is the very program the
  user has not agreed to run.
- **One note for the plan**, the gravest of its steps': of several files
  it leaves out what the others claim or replace, and of one file all but
  the first thing.
- **Always installing by Skwir**, the desktop's installer left out: two
  queues and two lists for one thing.
- **A record in the desktop entries' own keys**: an entry is edited and
  copied by others, and cannot say which folders are an application's.
- **Listing and removing package managers' packages** that are no
  applications: a package manager's work.

## Amendment 2026-12-31: the system's packages

Proposed by a contributor, with the code that does it.

A package's file is installed by the manager of the system it is for, as
root, and its own scripts run as root. A program of the user's can write
that file at any moment, the moment after the review and the one after
the password included. Such a program has the user's rights and not
root's: a swap that went through would give it the computer. So the side
that runs as root believes nothing it is told.

1. **One small program runs as root**, `skwir-package-worker`, started by
   `pkexec`, which asks for an administrator's password in the system's
   own window. It shares no code with the window, and depends on two
   crates. It is taken only from where the system's packages put it
   (`/usr/lib/skwir`, `/usr/libexec/skwir`), where it and every folder
   above it are root's alone to write: a Skwir run from an `AppImage` or
   from the home folder says that packages need Skwir installed by one.
   So neither the `AppImage` nor Nix's package carries it.
2. **It opens no path of the user's.** The file comes as its standard
   input, opened once by Skwir. The helper copies it into a new folder
   only root enters, sums the copy there, and stops unless that is the
   SHA-256 of what was reviewed. The manager is given that copy and
   nothing else. Swapping the file, or writing in it while it is copied,
   makes another sum.
3. **The name and the version are held to the review too**, as the
   manager's own tools read them in that copy: Skwir read them from a
   file that was still anyone's to write.
4. **It checks its own arguments** (a manager it knows, a sum, a name and
   a version that can be no option and no path), and uses none of the
   caller's environment: a `PATH` of the system's folders, programs that
   are root's alone to write, `/` to work in; and the limits, the niceness
   and the place where memory is short of a service of the system's.
5. **The copy is in `/run`**, in memory, where it fits; else in
   `/var/cache`, but never for a file on an encrypted volume (ADR-172,
   5), which is refused for want of memory instead. The helper killed
   halfway leaves it, and the next one removes it: the folder is locked by
   the helper and by the manager that reads in it, and one of its names,
   root's and closed to all others, that nobody holds is nobody's.
6. **Apt, dnf and pacman**, and only the one the system is made with: the
   manager whose own database has the file that says which system this is
   (`/usr/lib/os-release`). Another distribution's, installed beside it,
   knows nothing of what is there and would write over it. Both sides ask
   that. openSUSE, with a dnf or not, and a system that is an image
   (`/run/ostree-booted`) or whose `/usr` is read-only (SteamOS) have
   none; of the last two the file says so. Void's `.xbps`, Alpine's `.apk` and
   zypper are left for later, each on its own, and a file of theirs says
   that it is not installed from here yet. `tools/test/packages.sh` tries
   the three in containers of their systems, with the swaps above.
7. **Whether a package is signed is said**, always. Debian's and Arch's
   files hold no signature that is looked at, so theirs says there is
   none. An RPM's is by a maker this computer trusts (`rpmkeys`' word), by
   somebody it does not know, or missing. Dnf does not look at a file's
   signature, so where the review said that a trusted maker signed it, the
   helper has `rpmkeys` say it of its copy. That is all it is told of a
   signature: the other two are the same to it.
8. **A package that says a thing twice is refused** (its name, its version,
   its architecture, or the record that holds them), and so is one whose
   version does not read as one: a manager takes one of the two, and the
   review may have shown the other. What the review names is what the
   package says, never what its file is called.
9. **A package is always planned by Skwir**, reviewed here, also where the
   desktop has an installer of its own.
10. **What came by a package is uninstalled by its manager**, asked whose
    the entry is. What still needs the package is asked of it as the user
    (`dpkg --dry-run -r`, `rpm -e --test`, `pacman -Rp`), as the review is
    made and again right before the password, and names itself in the
    refusal; the review names the other applications that the package
    brought, which go too. Undo of an install removes what was not
    installed before; an update and an uninstall have no inverse, and say
    so.

11. **What else it does is in the review**: the packages the manager would
    install or update with it, those it would remove for it, and that the
    version installed is a later one. The manager says it, asked as the
    user and changing nothing (`apt-get -s`, `dnf --assumeno`, `pacman
    --print`; `dpkg`, `vercmp` and RPM's own rules for the versions, their
    epochs included). Where it says nothing, as the dnf before version 5
    does to a user, the review says that more may come, and what an RPM
    itself takes the place of is read in it. The plan is refused where the
    answer is another when it is applied. **Where the manager says that it
    would not install it** (a package missing, one in the way), there is no
    review: the file is refused in the manager's words, before a password.
    Pacman leaves out of its answer what stands against the package, which
    is read in its own records (`-Qi`), of both. An answer about the user
    rather than the package (no rights, a list not fetched) refuses
    nothing: the helper's manager has the last word.
12. **Nothing is removed that the review did not name.** Apt is told to
    remove nothing and pacman answered as by nobody, so either stops. Dnf
    removes what a package says it takes the place of (`Obsoletes`), with
    no word for not doing so: the helper asks it first, as root, and
    stops at a package that was not named to it.
13. **Settings the user changed stay as they are** when a Debian package
    is updated (`--force-confdef --force-confold`): dpkg asks, and nobody
    being there to answer leaves the package half installed. Apt's own
    sandbox for what it downloads stays on.
14. **The version that is there is installed again** (`apt-get
    --reinstall`, `dnf reinstall`; pacman does so by itself): another build
    of it has other files, and apt and dnf would leave the old ones and end
    well. The review says so. Dnf with nothing to do is a failure.
15. **Nobody to ask for the password** is told from a wrong one by what
    `pkexec` writes, for it ends with 127 in both: the message says that a
    polkit agent is missing. Pkexec's own, which would ask in the terminal
    Skwir was started from, is turned off. A wrong password, a user who
    may not and Cancel in Plasma's window are the same to it, and the
    message says all three (GNOME's Cancel ends with 126, and says
    nothing).
16. **The password's window says what it is for**, in the desktop's
    language: a polkit policy (`org.skwir.skwir.packages.policy`), in the
    package that holds the helper and for the folder it is in, has a
    sentence for installing and one for uninstalling. `pkexec` by itself
    shows the helper's command line, in English. The sentence names no
    package: polkit has nothing but the command line to take one from, and
    the review has just named it. So the window of another program that
    starts the helper at that moment looks the same, where `pkexec`'s own
    would show the end of its command line. The policy lets nobody do more than
    without it, and the password is asked each time (`auth_admin`): kept
    for some minutes (`auth_admin_keep`), it would be any program's of the
    user's to have the helper install with.
17. **A logout, a shutdown or a script short of memory does not stop it
    halfway.** `pkexec` leaves the helper in the user's session, which
    ends all it holds at a logout: the package stayed half configured, and
    the copy in `/run`. Before it touches anything, the helper asks
    systemd for a scope of the system's own with itself in it
    (`StartTransientUnit`, through `busctl`), so the manager starts there,
    and the helper is there to clean up after it. Moving the manager alone
    was tried and is not enough. The scope is then abandoned
    (`AbandonScope`): else, where memory is short and one program of a
    package's script is ended for it, systemd ends the rest. A shutdown is
    held back while the manager works (`systemd-inhibit`), as apt and dnf
    do and dpkg, rpm and pacman do not. Where systemd does not run the
    system, or refuses, the helper goes on where it is.
18. **Another package manager at work is waited for**, a minute, the
    password given already: dpkg, rpm, dnf and pacman give up at once. The
    helper asks the lock itself (`F_GETLK` on dpkg's and rpm's, pacman's
    file) before it starts the manager, and never takes it; still held
    after the minute, the helper ends and the message says so, but for
    pacman's: one that was killed leaves its file for good, and pacman,
    started, says which to remove. Reading it in what a manager says was
    tried: each says it in its own words, and dnf 5.4.6 does not say it.
    Apt is told to wait ten seconds more (`DPkg::Lock::Timeout`), and dnf
    4 waits for another dnf as long as that takes. One that starts in the
    seconds dnf takes to read its repositories is not waited for.
19. **What is installed is looked at again after that wait.** The helper is
    told the version the review saw, or that there was none, and refuses
    where it is another by then: automatic updates bring a later browser
    while the password is asked for, and dnf and pacman would put the one
    reviewed in its place.

What stays so: a package that was reviewed and is what it says runs its
own scripts as root. And the review itself is made by the user's side: a
program that swaps the file back and forth while Skwir reads it could have
the applications a package adds, what it opens, or what comes with it,
told of another file. The sum, the name, the version, the trusted maker
and what is removed are held again by root's side; those three are not,
nor, but by apt, that the version is an older one.

Rejected: **giving `pkexec` the manager itself and the file's path**, as
the first version did: the manager opens that path when it comes to it,
after the review and after the password. A copy in the user's own folder
is as open to the user's programs as the file.
