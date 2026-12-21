# ADR-173: An encrypted file is edited through a clear copy in memory, encrypted again as it is saved

Status: accepted 2026-12-21, proposed overnight on the user's word of
2026-12-20 (step F of ADR-172 "drafted and built" in an ADR of its own),
its choices confirmed by the user the same day, who chose how leaving
while a file is edited goes (5) and let agents ask for an edit (1, by
ADR-172, 15). 1 to 5 built 2026-12-21 on Linux, compiled only on macOS and
Windows; 6 (Undo of an edit) not yet: until it is, a save replaces the
encrypted file in place. Amends ADR-172 (its step F).

## Context

ADR-172 makes an age or OpenPGP file a container of one file: shown
decrypted when asked, decrypted beside it by a plan. What it leaves is the
everyday case of a password list, a diary or a tax form kept encrypted:
opening it in an editor, changing it, and having it encrypted again,
without a clear copy left on a disk and without a save lost.

Others' ways: `pass edit` and `sops` decrypt into a private temporary
folder (on `/dev/shm` where there is one), run `$EDITOR` and wait for it to
end, encrypt if the file changed, and remove the copy. Vim's `gnupg.vim`
and Emacs' EasyPG decrypt in the editor's memory. Kleopatra decrypts beside
the file and leaves the rest to the user. None of them can wait for a
desktop application, which often hands its file to an instance already
running and ends at once.

## Decision

1. **Edit Contents** (an encrypted file's menu, `encryption.edit`, the
   user's, and an agent's to ask for only where ADR-172, 15 lets it) decrypts the file into a folder of its own,
   never another edit's, in the session's runtime folder
   (`sealed::Keeper::edits`: in memory on Linux; the user's own temporary
   folder on macOS and Windows, said in `docs/PORTING.md`), which is told
   to no index and no agent, and opens it with the application its contents'
   type opens with. Never in the cache, never beside the file.
2. **Only what can be encrypted again as it was is edited.** The file is
   encrypted again for what opened it: a passphrase (asked once, kept in
   memory while the edit lasts, cleared once it ends); an age file for the
   user's identity alone; an OpenPGP file for keys the keyring here holds,
   by the ids the file names. A file for keys hidden, or for an age or SSH
   key not the user's, is refused, saying why and offering Decrypt Here:
   encrypting it again for the user alone would lock its other readers
   out. So is an age file for several age keys, the user's among them or
   not, as age does not say whose they are, or with a stanza that says
   nothing (grease), and one whose list of recipients goes on past what
   is read of it (64 KiB): every one is counted (`Header::names_all`),
   and none left out unseen. So is an OpenPGP file for a passphrase,
   which GnuPG's agent would ask at every save.
3. **A save is encrypted at once.** The copy is watched (`fs::watch`); a
   write followed by a quiet `watch::QUIET` is encrypted beside the file
   and put in its place whole (`file::take_place`), so a reader never
   finds half a file: as text if it was, its permissions and attributes
   (its tags) kept, the file itself and not a link to it. One written to
   while it is encrypted is encrypted anew. The edit is the user's action continuing (as ADR-080
   9 and ADR-062 8 have it): applied without review.
4. **A save is never lost.** Where encrypting fails (the tool gone, a disk
   full, the file moved, or changed by another program, whose change is
   never replaced), the copy stays and a notice says so, with Show
   and Try Again, until a save is encrypted; it is never removed while it holds what was not
   encrypted.
5. **The edit ends when the user says so** (the Done of a notice that
   stays until it is answered, `App::ask_quietly`, one edit named at a
   time; or Skwir quitting): encrypted a last time if it changed since,
   then the copy and its folder are removed, and what applications keep beside it
   (a backup, a lock); a file the user saved there under another name
   stays, and is said. Skwir cannot tell when another application is done
   with a file. A copy found at the next start (Skwir killed, a power
   cut): one that was all encrypted is removed at once, silently; one
   holding changes that were not is **kept**, and offered in a notice that
   shows it at each start until the user moves or deletes it. It is the
   user's work, nowhere else, and deleting it could not be undone; the
   price is that on macOS and Windows it stays readable on the system's
   disk until then (on Linux it goes with the session). An edit still
   going on in another Skwir is told by its lock, and left alone; one cut
   short before the copy was opened says so, and goes whole.

   **Leaving is asked about while a file is edited** (Quit, or the last
   window closed), naming the files: nothing saved there once Skwir ended
   is encrypted, and the user alone knows whether the other application
   is done. *Finish editing and quit* ends each edit, its last save an
   action under way as a copy is (ADR-115: finished without the window,
   Quit's three answers, in Activity, with no limit of time); Cancel
   leaves everything as it was. Where something else runs, Quit's own
   question comes first and the edits end once leaving is certain: Keep
   the window keeps them. One that cannot be encrypted (its key
   gone) keeps the program running without its window and says that Skwir
   needs an answer, as an operation an error stopped does; ended there
   (the presence's Quit), its copy waits for the next start. Restart is refused meanwhile.
   Stop and quit, a signal and the session ending ask nothing and wait 5 seconds
   at most: a file on a server that no longer answers, a program that
   hangs, leave their copy to the next start.
6. **Undo** of an edit puts back the encrypted file as it was before the
   edit began: the first save sends that one to the Trash (where the
   volume keeps none, kept beside as `name~` until the edit ends) and the
   History says one step for the whole edit.

## Consequences

- Another application holds the clear copy while it is open: what it
  keeps of it (a recovery file, a recent-documents list) is its own, as
  ADR-172 says of what the user copies out.
- On macOS and Windows the copy is on a disk, in the user's own temporary
  folder; FileVault and BitLocker protect it where the system disk is
  encrypted. Compiled only there.
- A second Edit Contents of the same file while one lasts shows the one
  already open.

## Rejected

- **Waiting for the application to end** (`pass edit`'s way): desktop
  applications hand the file to a running instance and end at once.
- **Asking at each save** whether to encrypt it: the user asked once.
- **Encrypting again for the user alone** whatever opened it before: the
  file's other readers lose it without being told.
