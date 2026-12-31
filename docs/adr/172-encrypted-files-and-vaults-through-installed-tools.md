# ADR-172: Encrypted files and vaults through installed tools, and what Skwir keeps of them

Status: accepted 2026-12-20, on the user's answers the same day
(encryption tools leveraged as archives are; age by default; a Mac's
`hdiutil` and Windows' equivalent; gocryptfs and Cryptomator both,
whichever is installed; thumbnails kept in the cache rather than made
again at each opening; a setting for how, the key on the drive by
default, the keyring for a drive that is somebody else's; never locked by
itself unless asked). Step A built 2026-12-20 and steps B to E
2026-12-21, on Linux, compiled only elsewhere (PLAN.md says what is
left); step F is ADR-173.
Amends ADR-088 (which volumes are unlocked), ADR-091 (which fields
are kept) and the thumbnails' and previews' caches. Amended 2026-12-21
with the user (the choices of steps B to F confirmed): a vault's password
and an encrypted image's passphrase kept in the keyring where asked (12,
13), agents let ask to decrypt and to edit (15), the original offered to
the Trash (8). Amended 2026-12-30 with the user: a copy of a confidential
volume's file is made on its volume (5).

## Context

- **Skwir keeps in clear what an encrypted volume holds.** Reproduced
  2026-12-20 with 0.10.0's code: a LUKS image opened through udisks and
  a gocryptfs folder, shown in a window on Xvfb with folders of its own,
  then locked. Left in the cache: the photo's and the film's thumbnails,
  each naming its file (`Thumb::URI`); a 512 by 288 frame of the film
  (the media plugin's, from its preview); a failure marker naming each
  text and Word file that has no thumbnail. Nothing asks where a file is
  before keeping something of it (`FreedesktopCache::store`,
  `store_failure`, `preview::finish`). The freedesktop thumbnail
  specification, as published, says nothing of encrypted files.
- **No file manager read solves it** (sources read 2026-12-20). KDE's
  KIO caches no thumbnail of an encrypted device, unless the cache's
  device is encrypted too (`FilePreviewJob::canBeCached`): made again at
  each opening, which its users ask to change (bug 443806), and one
  drive's pictures kept behind another's key. The thumbnail code of
  GNOME, Xfce and Nemo asks nothing of encryption (GNOME Files' issue
  4037 reports this same leak). macOS's Quick Look leaked so in 2018;
  no fix was found, nor refuted. KDE's recent files ask nothing either.
- **What Skwir records of folders visited:** its windows' tabs and the
  folders its dialogs last used, in its state, and the files chosen in
  its dialogs, in the desktop's shared list. zoxide it only reads.
- **What Skwir has already:** volumes unlocked with the keyring (ADR-088),
  steps that ask for a secret and never keep it (ADR-059), staging, a
  container's member previewed as the file it is
  (`PreviewProvider::extract`), helpers asked over a socket (askpass).
- **The tools, tried on this machine** (synthetic files and keys):
  - *age* 1.4.0: key files need no question. `-p` reads a terminal alone
    (`/dev/tty`), but its `batchpass` plugin takes the passphrase from a
    file descriptor (`AGE_PASSPHRASE_FD`). `age-inspect --json` says
    which kinds of recipients a file has, without a key.
  - *GnuPG* 2.4.9: `--list-only --status-fd` says which keys a file is
    for, without decrypting; its agent asks for a key's passphrase
    itself. Given a file tampered with, it wrote all 3 000 000 bytes
    before it failed.
  - *gocryptfs* 2.6.1: made, mounted and unmounted as a plain user, the
    password on standard input, mounted in 145 ms; a wrong password ends
    with code 12; tags (`user.*`) are kept.
- **Read, not tried:**
  - *udisks* unlocks VeraCrypt volumes (`Encrypted.Unlock`, with `pim`,
    `hidden` and `keyfiles`), but takes a device for one only where
    `/etc/udisks2/tcrypt.conf` exists, which root makes. A loop device
    of the user's own file asks an active session for nothing
    (polkit's `loop-setup`, `encrypted-unlock`).
  - *VeraCrypt* mounts as root on Linux and a Mac; on Windows, once an
    administrator installed it, any user mounts with it. On Windows its
    command line takes a password as an argument alone.
  - *Cryptomator's CLI* takes the password on standard input, uses FUSE,
    macFUSE or FUSE-T, or WinFsp, and serves the vault while it runs.
  - *`openssl enc`* has no authenticated mode, by its authors' choice.
  - *CryFS* left nixpkgs until its version 2 is stable.

## Decision

### What is kept

1. **What Skwir keeps of a file is no less protected than the file.** A
   volume is *confidential* where reading it takes a key that reading
   the cache does not: one rule, asked of core by path (as
   `fs::reach` is), never of a plugin's list.
   - Linux: the encrypted layers (`dm/uuid` beginning `CRYPT-`) under
     the volume, by sysfs as `volume::disks_of` walks it, compared with
     those under the cache. An encrypted home with its cache in it is
     ordinary; a LUKS drive beside it is not. A FUSE vault
     (`fuse.gocryptfs`, `fuse.cryfs`, Cryptomator's) is always one.
   - macOS: an encrypted image or APFS volume other than the cache's,
     as `diskutil apfs list` (a volume's `FileVault`) and `hdiutil info`
     (`image-encrypted`) tell it, and a FUSE vault by its mount's source:
     DiskArbitration and IOKit carry no such mark. Windows: a BitLocker
     or VeraCrypt drive other than the cache's, as the shell says
     (`System.Volume.BitLockerProtection`, Explorer's padlock) and the
     drive's device is named (`\Device\VeraCryptVolume…`). Core runs no
     program: the platform tells it (`confidential::Finder`, installed by
     the binary), on a worker as the mounts change.
   - A file the filesystem encrypts (`stat::Flags::encrypted`: fscrypt,
     EFS) where the cache's folder is not: with no volume of its own to
     hold a key, what is kept of it stays in memory, told by the stat
     that already asks its device. The setting chooses for it as for
     every drive; it has no menu of its own.
   - Not known yet, or not to be known, it is confidential: what is kept
     can be made again, what leaked cannot be taken back.
2. **What is kept of one is sealed with a key the volume holds.** 32
   random bytes in a hidden file at the volume's root (in a vault, inside
   it, so encrypted with the rest), made once there is something to keep,
   never because the volume was opened. Thumbnails, failure markers,
   previews, films' frames, converted documents and fields go to the
   cache encrypted and authenticated with it; their names are a keyed
   hash, which names no file. Opened, the volume gives the key and all is
   there at once; locked, Skwir forgets the key and nobody reads them;
   the key deleted, they are lost for good.
   - A slot of core's `Cache` is asked for the path it keeps something
     of, and answers a sealed one: no caller encrypts, nor can forget to.
     Thumbnails go to Skwir's own cache (`FreedesktopCache::own`), not
     the desktop's shared one, within its budget.
   - The cipher is a reviewed library's (`ring`, in the build already),
     each entry's key derived from the volume's. Sealing 32 KiB took
     0.06 ms (AES-256-GCM) to 0.13 ms (ChaCha20-Poly1305) on one core
     (OpenSSL's `speed`).
   - What a tool writes or opens by a path (a thumbnailer, a converted
     PDF) is written in memory, whatever the file (`file::memory_dir`,
     `/dev/shm`), and sealed after it.
   - The file is made as nobody's yet (`O_EXCL`, read again if another
     made it first), readable by the user alone, marked hidden, among
     the Secrets no agent reads (ADR-125), and left out of a folder Skwir
     copies; picked by itself, it is copied as any file.
   - Indexes, which are files read in place, are not sealed: none is made
     of a confidential volume.
3. **How is the user's choice, for every volume and for one.** A
   setting, *Previews and history of encrypted drives*:

   | Choice | Kept | Written on the drive |
   | --- | --- | --- |
   | Key on the drive (default) | sealed | the key file |
   | Key in my keyring | sealed | nothing |
   | Not kept | in memory while open | nothing |
   | Not protected | as any file's, shared with the desktop | nothing |

   - The keyring's is for a drive that is somebody else's, and as safe as
     the login password (ADR-088). *Not protected* says under it that
     pictures and names can be read here while the drive is locked; it is
     what other programs expect where the whole disk is encrypted.
   - A drive's menu has the same choices for it alone (*Cached Previews*),
     noted by its UUID, and *Forget Cached Previews*, which removes the
     key wherever it is and what it sealed. The first key written on a
     drive is said once in a toast, with *Change…*, as it writes on
     what may not be the user's.
   - A root the user cannot write (read only, root's own) holds no key:
     the keyring's where it keeps that volume's passphrase already, else
     in memory. No keyring, in memory.
   - A choice changed applies at once. No key is removed by it: one on a
     drive may be another computer's, whose previews it would lose. Only
     *Forget Cached Previews* removes one.
   - Whoever asks while a volume's key is looked for waits for it, two
     seconds at most (a keyring may be waiting for the user), then keeps
     in memory: told at once to do without, the thumbnails asked together
     as a drive opened were made again.
4. **What Skwir records of where the user went** follows the same choice:
   a tab there is sealed in the state, the volume's name and UUID beside
   it (`skwir_core::locked`, an address opened as a remote's is,
   ADR-077); locked, it says "A folder on Backup" and offers Unlock, and
   comes back with its volume (ADR-149). Its filter is left out, and
   where no key was at hand, or keys are kept in memory, it is the volume
   alone. The other records are helps that a sealed one would not serve
   while locked: the folders dialogs and printing offer, the searches run
   and the folders unfolded in the sidebar are not written of it. Files
   there are not added to the desktop's shared recent list, which cannot
   be sealed. What the user adds is theirs to name: a bookmark, a pinned
   place, a folder told to remember its order. *Not protected* records as
   today.
5. **A member written out** (`preview-members`) of a confidential file
   goes in the session's runtime folder (`folders::runtime`, memory on
   Linux), removed as ever, and as the volume is let go of; never in the
   cache (amended 2026-12-21). On macOS and Windows that folder is the
   user's own temporary one (`folders::in_clear`), closed to other users
   but on the system's disk: what is shown is there in the clear while it
   is shown, and what a Skwir cut short left there is removed as the next
   one starts, never another's still running. What is taken out of such a
   member, and what is kept of one, is as private. A decrypted file too.
   A copy made of such a file (Convert To, Reduce Size), or made into
   such a volume, is made in the folder it goes in, in a staging folder
   there, never in the cache (amended 2026-12-30): what the helpers
   write while they make it (their pages, their temporary files) stays
   on the volume that keeps it, which a film's frames would not fit in
   memory to do, and the copy is put in place by a rename. Any other
   file's is made in a staging folder in the cache (amended
   2026-12-31, `copy_work::folder`). Being a copy's staging folder
   (`StepContext::stage`), what a Skwir cut short left there is removed
   as any copy's is: as the next Skwir starts, as its volume comes back,
   or by the next copy made there; and one cancelled goes once the
   program writing in it has ended.
6. **What was kept before goes:** as a confidential volume is first
   opened, Skwir's own thumbnails and markers naming a file there are
   removed from the desktop's cache (unless not protected). Other
   programs' are left. Removing is not erasing (an SSD, a snapshot), and
   the guide says so.

### Encrypted files

7. **An encrypted file is a container of one file.** Selected, its card
   says what the tool tells without a key: age or OpenPGP, for which
   keys, whether one is here. *Show Contents* decrypts and previews it as
   an archive's member; nothing decrypts because a file was selected.
8. **Encrypt… and Decrypt Here are steps of a plan**, with a dry run,
   names taken settled as an extraction's and Undo to the Trash (which
   keeps the decrypted file: the step's words say so). What a tool writes
   stays in staging until it ended well, so a tampered file leaves
   nothing. A folder is a tar streamed into the tool by the archive
   helper. The original stays. The toast of an Encrypt asked in the
   window says it is still readable and offers *Move Original to Trash*,
   beside Undo: the Trash's own plan, of every file that Encrypt
   encrypted, refused whole where one of them was saved, moved or
   replaced since it was read, or its encrypted copy is gone. It says the
   file is readable in the Trash until emptied, and nothing is ever
   called a secure deletion. No setting does it unasked.
9. **age by default, GnuPG where it is asked** or where the recipient is
   one of its keys. Encrypted for: a passphrase (asked twice), the user's
   own key, people (GnuPG's keyring; age's and SSH's public keys the user
   keeps). A folder's `.gpg-id` or `.age-recipients` is proposed. No key
   is fetched. *openssl* is left to custom actions (ADR-152).
10. **A secret** goes to a tool by a file descriptor or its standard
   input, or is asked by the tool itself (GnuPG's agent), never on a
   command line. Where age has no `batchpass`, only key files are
   offered, and the form says why.
11. **Signatures are shown in Properties beside the checksums**, for a
   file with a `.sig`, `.asc` or `.minisig` beside it: who signed, the
   file unchanged or not, whether the key is known. A key not here is
   said missing, never "bad"; a good signature by a key nobody vouched
   for says so.

### Vaults

12. **A vault is a place that locks.** A folder holding
    `gocryptfs.conf` or `vault.cryptomator` opens by asking its password
    (kept in the keyring only as ADR-088 keeps a volume's: where the user
    turned Remember on, once it opened the vault, named by a hash of
    where the vault is; *Forget Password* in the open vault's menu), is
    mounted
    under `folders::runtime`, and shown as a drive is; Eject locks it.
    Each opens with the tool that made it, the formats being their own.
    *New Vault…* makes one with a tool installed here, gocryptfs chosen
    first where both are, says what to install where none is, and shows
    the recovery key once. *Lock All*; locked after a time unused or
    before sleep only where the user asks so.
    A remote's crypt stays rclone's, in the `remote` plugin.
13. **An image file opens as a volume**: LUKS and VeraCrypt (`.hc`, or
    any file by *Open as Encrypted Volume…*, as its bytes say nothing),
    and a plain `.iso` or `.img` by the same way.
    A plain image is attached read only: mounted to be written in, it is
    changed by being opened, and a download no longer matches its
    checksum. An encrypted one, kept to write in, is not, but where its
    file cannot be written (`attach_image`). Its passphrase may be
    remembered as a volume's (ADR-088), by the UUID its header holds, so
    a copy of the image opens by it too; a single encrypted file's never
    is.

    | | Linux | macOS | Windows |
    | --- | --- | --- | --- |
    | Plain image | udisks' loop device | `hdiutil attach` | the system's own mount (ISO, read only) |
    | The system's encrypted image | LUKS through udisks | `.dmg`, `.sparsebundle` through `hdiutil` | BitLocker in a `.vhdx` |
    | Vault folder | gocryptfs, Cryptomator | gocryptfs (beta there), Cryptomator | Cryptomator |
    | VeraCrypt | udisks where `tcrypt.conf` is, else handed to VeraCrypt | handed to VeraCrypt | handed to VeraCrypt |

    - **macOS:** `hdiutil isencrypted -plist` says which images are;
      `attach -stdinpass -plist` opens one, the passphrase ended by a
      NUL on standard input; `create -type SPARSEBUNDLE -encryption
      AES-256 -stdinpass` makes the system's own vault, growing by 8 MB
      bands, which needs nothing installed and is *New Vault…*'s default
      there; `detach` locks it. The newer ASIF images are `diskutil
      image`'s, not `hdiutil`'s.
    - **Windows:** a `.vhdx` with BitLocker in it is the equivalent, and
      lesser: turning BitLocker on needs Pro, Enterprise or Education,
      and Microsoft says attaching a `.vhdx` needs an administrator (an
      ISO does not). Skwir opens one by the system's own verb, Windows
      asking for the administrator, then by the unlock dialog it already
      opens (`unlock-bde`); it makes none. *New Vault…* is Cryptomator's
      there. EFS encrypts files for a Windows account, not behind a
      password: shown in Properties as today, never offered as a vault.
    - **Handed to VeraCrypt:** its own window asks the password.

### Who does it

14. **Two owners.** A new plugin, `encryption`, holds files, signatures
    and vault folders, each tool a backend that says why it is
    unavailable, as the `remote` plugin's connectors do. Image files are
    the `places` plugin's, which unlocks volumes. The rule and the
    sealing (1 to 4) are core's. No tool is carried in a package, nor required.
15. **Agents** may inspect and verify, and propose a plan encrypting for
    a public key. Unlocking and making a vault are the user's alone
    (`user_only`), and a confidential volume open is as private to them as
    a folder of Secrets (ADR-125). Decrypting and editing are too, unless
    the user turns *Let agents ask to decrypt files* on
    (`encryption.agents`, off; refused to an agent and to a script, which
    an agent may run). An agent then proposes: a plan always reviewed,
    whatever it asked, which says that what it reads of the result may be
    sent to whoever runs it; an edit asked about each time, with no
    "always". A plan of the agent's own making (`apply_plan`) holding a
    step that decrypts is held to the same. The user types any passphrase, and the clear copy of an edit
    is shown to no agent: its folder stays private.

### What is remembered

16. **Every password Skwir remembers can be seen and forgotten** (the
    user's choices, 2026-12-21, for the release after 0.11.0):
    - **Settings › Privacy lists them** (*Remembered passwords*): those
      Skwir keeps for drives and disk images, vaults and servers, grouped
      so, each named as the keyring names it (its label, read without
      unlocking it, never the password). Each owner says what it keeps
      (`Registry::remembered`, core's `remembered`), so the shell names no
      plugin. A row whose name the keyring withholds is not shown: a
      locked keyring says so, with *Unlock Keyring*, which asks the
      keyring's own window, never at the opening of Settings. GNOME
      Keyring gives its items' names while locked (checked against one
      of its own, `tools/test/locked-keyring.sh`), so the list shows at
      once there; the button is for a keyring that hides them. The settings
      keep ids that tell nothing (a container's UUID, a hash of where a
      vault or an image is), never a name: the keyring is where names are.
      An agent asking for the list is told the ids and groups, no name.
      No *Forget All*: forgotten one by one.
    - **Forgetting asks first.** Skwir cannot bring a password back: the
      list's *Forget* is clicked twice, what it does said under its row;
      a menu's (a drive's, a vault's or a server's place; a vault's file
      beside *Unlock Vault*; a disk image's file beside *Open as Volume*,
      where Skwir noted it held the volume) asks in the window, *Forget*
      in red, in words every owner shares (core's
      `remembered::question`). An agent may ask: the question that lets
      its call run says the same in the user's words, naming what Skwir
      knows (a name the agent gives is never shown), and nothing more is
      asked. A script, the user's own, is not asked. A password another
      program keeps (GVfs's, Nautilus's) is neither listed nor forgotten.
    - **A Mac's Keychain** gets each password's name from now on (it had
      none, so one kept before shows unnamed); Windows' credentials have
      theirs in their comment.

## Order

- **A. Nothing left to read** (1 to 6), which mends today's LUKS drives.
  Its test opens, shows and locks a vault, then looks for its names and
  pictures in every folder Skwir writes; opened again, its thumbnails
  come from the cache and none is made.
- **B. Told without a key:** the card (7) and signatures (11).
- **C. Files:** encrypt, decrypt, show contents, with age and GnuPG.
- **D. Vault folders:** gocryptfs, then Cryptomator.
- **E. Images:** LUKS, plain images and VeraCrypt on Linux; `hdiutil`;
  Windows' ISO and `.vhdx`.
- **F. Opened, edited, encrypted again on save,** in an ADR of its own: a
  clear copy another program holds, and a save that must not be lost.

## Consequences

- A drive's thumbnails are made once for each computer, and its cache
  is trimmed as any other.
- The cache still tells how many things are kept, their sizes and when.
- The key is a file: another program copying the whole drive elsewhere
  takes it along, and whoever has that copy and this cache reads the
  previews (of files they then have too).
- The rule covers what Skwir writes: not swap, another program's
  thumbnails, nor what the user copies out. (Amended 2026-12-28 by
  ADR-176: a drive's key and the passphrases are kept out of swap, and on
  Linux out of core dumps; what a drive shows is not.)
- macOS and Windows are compiled only until a machine runs them
  (`docs/PORTING.md` gains each row as it is built). Not known from here:
  whether `hdiutil` run by Skwir meets a privacy prompt, what Windows
  says when a plain user opens a `.vhdx`, whether WinFsp's mounts are
  told as a drive's.

## Rejected

- **Formats of Skwir's own for the user's files**, or the `age` crate
  linked in (the cache's sealing is for what can be lost): the tools
  hold the user's keys, agents and hardware tokens, and principle 4.
- **`openssl enc` as a format offered:** what it decrypts is not known
  to be what was encrypted.
- **A list of confidential mount types alone:** it would miss a LUKS
  drive, and call an encrypted home confidential to itself.
- **Making `tcrypt.conf` for the user:** a system setting, root's.
- **Nothing kept of a confidential volume** (first proposed; KDE's way):
  a drive of many photos is drawn again at each opening.
- **Thumbnails kept on the drive** (the specification's shared
  `.sh_thumbnails`): thousands of files on a backup drive, slow on a hard
  disk, none on one read only.
- **A key made from the passphrase or the volume's UUID:** Skwir does not
  see a passphrase given to another program, and a UUID is no secret.
- **KDE's "encrypted too" as the rule:** one key would then open what
  another protects.
