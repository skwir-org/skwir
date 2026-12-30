# ADR-176: Secrets are kept out of swap

Status: accepted 2026-12-28 (issue 65, mortezashojaei: memsafe offered
for the cache's key; the user's choice: the key and the passphrases, in
0.12.0, accepted by its author and reviewed by the user after). Amends
ADR-172. Amended 2026-12-31 (issue 65, mortezashojaei's review): its
title said "in memory no other program reads", which root, a debugger
and hibernation belie; Windows' pages readable between reads, and
BLAKE3's copies of the key wiped (decision 5).

## Context

- **Skwir holds secrets for a while.** A drive's key seals what the cache
  keeps of an encrypted volume (ADR-172) for as long as the volume is
  shown; a passphrase or a password goes from the window's field to the
  step, the server or the tool that asked it, and an encrypted file's
  passphrase is kept while it is edited (ADR-173).
- **Memory may be written out.** A page may be swapped to a disk that is
  not encrypted, written whole in a core dump a crash leaves (systemd's
  `coredump`, an application's crash report), or copied into a child
  forked from the process. A `String` let go of keeps its bytes until
  the allocator gives the memory again.
- **ADR-172 said so:** its rule covered what Skwir writes, "not swap".
- **memsafe** (MIT) keeps a value on pages of its own: locked out of
  swap (`mlock`, `VirtualLock`), left out of core dumps and wiped in a
  child (`MADV_DONTDUMP`, `MADV_WIPEONFORK` on Linux), sealed between
  reads (`mprotect` with no access on Unix; `VirtualProtect` read-only on
  Windows, where it has no seal with no access), wiped and unlocked when
  dropped.
  Its code was read whole before it was taken (1,700 lines; one
  dependency per system, libc and winapi).

## Decision

1. **A drive's key is on a locked page, readable** (`secrets::Locked`):
   every thread that seals or opens what a drive keeps reads it, so it is
   not sealed between reads. It is drawn and read from its text where it
   is kept, with no copy on the way; its text, written to the drive or
   handed to the keyring, is wiped once written (`zeroize`).
2. **A passphrase or a password is on a sealed page from the field on**
   (`secrets::Phrase`, in `SecretAnswer`): opened only while it is read,
   one reader at a time. What reads it gets a copy wiped when dropped
   (`Phrase::reveal`) and hands it on at once: to a tool's pipe, a
   helper's socket, the keyring. What the remote plugin passes between
   its askers, what the askpass socket carries and what a form's fields
   hold are wiped as they go. On Windows the page is read-only between
   reads, not closed: locked and wiped all the same.
3. **A page the system refuses to lock** (its limit of locked memory
   reached), or a passphrase longer than a page holds (1 KiB), is kept on
   the heap and wiped all the same: what asks for it still gets it. The
   log says so once.
4. **No secret type tells what it holds:** no `Debug`, no `Display`.
5. **What BLAKE3 derives from a drive's key is derived by a hasher
   wiped after** (`sealed::derived`, BLAKE3's `zeroize` feature), never
   `blake3::derive_key`, whose buffers are left as they are; the result
   is the same, so what was sealed before opens. The key that names what
   is kept is derived once, onto a locked page of its own; the key of
   each value sealed is wiped once ring has it.

## Consequences

- Each secret held takes a page (4 KiB; 16 KiB on Apple silicon; 64 KiB
  of address space on Windows), a few at once.
- Not covered, and said so: whoever may read Skwir's memory (root, a
  debugger allowed to attach), hibernation, which writes all memory to
  the disk, core dumps off Linux, and on Windows a passphrase's page
  between reads (readable, not closed); ring's key expanded from each
  value's key (made for each value sealed or opened, never wiped), and
  what BLAKE3's compression leaves on the stack; the window's text
  field while one is typed (gpui's buffer), what the keyring's library and the session bus hand
  over, what another program holds once given a secret (age, GnuPG,
  ssh, rclone, GVfs), and what a drive shows (thumbnails, previews: the
  cache's rule, ADR-172).
- macOS and Windows are compiled only, and checked by memsafe's own
  tests there; Apple silicon not tried (`docs/PORTING.md`).

## Rejected

- **Our own `mlock` code:** what memsafe does, written again, with the
  unsafe code the workspace keeps out (`unsafe_code = "warn"`).
- **`secrecy` alone:** it wipes a value when dropped and hides it from
  `Debug`, but leaves it where it may be swapped or dumped.
- **Failing where a page cannot be locked:** a user whose limit is low
  could not open a drive or mount a server at all.
