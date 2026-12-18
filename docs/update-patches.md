# Updating a copy of skwir's Linux tarball by patches

Status: version 1, published from skwir 0.10.0 (ADR-169), written with
Mandara's updater in mind (skwir-org/skwir#47).

skwir never replaces its own files (ADR-142). A program that installs
skwir's Linux tarball and keeps that copy up to date itself, such as a
desktop that bundles skwir, can update it from each release by
downloading a fraction of the tarball: a set of patches of the files that
changed. This page is the format: what each release publishes, and how a
copy is updated from it.

## What a release publishes

Beside the tarball it always published, each release from 0.10.0 on
carries:

| Asset | |
|---|---|
| `skwir-<version>-linux-x86_64.tar.gz` | The tarball, as before. |
| `skwir-<version>-linux-x86_64.tar.zst` | The same tar, compressed by zstd (`-19 --long=27`): about a quarter smaller. Its decompressed bytes are the `.tar.gz`'s. A window of 128 MiB, the default limit of zstd's decoders. |
| `skwir-<from>-to-<version>-linux-x86_64.patch.tar` | A set from an earlier release, one for each of the five newest published before it. |
| `update.json` | What lists them all, with their SHA-256 and size. |

Each is listed in the release's `SHA256SUMS`, and GitHub gives each
asset's SHA-256 too. A release with no earlier one carrying the tarball
lists no set.

0.9.2 to 0.9.3, for scale: the `.tar.gz` is 227.5 MiB, the `.tar.zst`
174 MiB, and the set 27.2 MiB.

## `update.json`

```json
{
  "schema": 1,
  "name": "skwir",
  "version": "0.10.0",
  "targets": {
    "linux-x86_64": {
      "archive": { "file": "skwir-0.10.0-linux-x86_64.tar.gz", "sha256": "…", "size": 239000000 },
      "archives": [
        { "file": "skwir-0.10.0-linux-x86_64.tar.zst", "sha256": "…", "size": 182000000 },
        { "file": "skwir-0.10.0-linux-x86_64.tar.gz", "sha256": "…", "size": 239000000 }
      ],
      "binary": { "path": "usr/bin/skwir", "sha256": "…", "size": 185000000 },
      "patches": [
        {
          "from": "0.9.3",
          "from_sha256": "…",
          "file": "skwir-0.9.3-to-0.10.0-linux-x86_64.patch.tar",
          "sha256": "…",
          "size": 28000000,
          "kind": "tree"
        }
      ]
    }
  }
}
```

- `schema`: `1`. A reader reads no schema it does not know.
- `archive`: the `.tar.gz`, as Mandara's own `update.json` names its
  archive. `archives`: every compression of the same tarball, the
  smallest first.
- `binary`: the program, below the tarball's top folder.
- `patches`: a set from each earlier release. `from_sha256` is that
  release's `usr/bin/skwir`: a copy whose program is another is not
  that release, and downloads no set. `kind` is `tree`: a set of this
  page, applied to a folder.

## A set

A set is a plain tar (its members are compressed each), whose first
member is `set.json`:

```json
{
  "schema": 1,
  "name": "skwir",
  "target": "linux-x86_64",
  "from": "0.9.3",
  "to": "0.10.0",
  "entries": [
    { "kind": "dir", "path": "usr", "mode": "755" },
    { "kind": "link", "path": "skwir", "target": "usr/bin/skwir" },
    { "kind": "file", "path": "usr/bin/skwir", "mode": "755", "size": 185000000, "sha256": "…",
      "source": { "how": "patch", "from": "usr/bin/skwir", "from_sha256": "…", "data": "data/3.patch.zst" } },
    { "kind": "file", "path": "usr/lib/libx265.so.199", "mode": "644", "size": 16343912, "sha256": "…",
      "source": { "how": "same", "from": "usr/lib/libx265.so.199", "from_sha256": "…" } },
    { "kind": "file", "path": "usr/share/skwir/channel", "mode": "644", "size": 8, "sha256": "…",
      "source": { "how": "whole", "data": "data/9.zst" } }
  ]
}
```

- `entries` is every folder, link and file of the new release, below
  its tarball's top folder (`skwir-<version>-linux-x86_64/`), a folder
  before what it holds. The new copy holds these and nothing else: what
  the earlier release had and this one has not is simply not made.
- A path (an entry's `path`, a source's `from`) is UTF-8, its names
  parted by `/`, relative and of plain names: no leading `/`, no `.`,
  `..` or empty name, no `\` or NUL. **An applier refuses a set naming
  any other**, and one where an entry is not directly below a folder the
  set made before it (an entry below a link is refused: writing it would
  write where the link leads).
- A link's `target` is as the tarball has it, relative: **an applier
  refuses one that is absolute, that climbs above the folder's top, or
  that has a `..` after a name** (that name may be a link, which the
  system follows before it climbs). Skwir's tarballs have none.
- `mode` is the permissions, an octal string, at most `777`: setuid,
  setgid and the sticky bit are refused. Times and owners are not
  carried: an applier writes its own.
- SHA-256s are 64 lowercase hexadecimal digits.
- A `kind` or `how` an applier does not know makes the set unreadable to
  it (take the tarball); a field it does not know is passed over. A member
  named twice is refused.
- A file comes from its `source`:
  - `same`: the old copy's file `from` (usually its own path, another
    where the release renamed it), as it is.
  - `patch`: the old copy's file `from`, patched by the member `data`: a
    delta made by [bidiff](https://crates.io/crates/bidiff)
    (`simple_diff`), compressed by zstd (level 19). This is the format of
    Mandara's own patches: `bipatch` applies it, `ruzstd` decompresses
    it.
  - `whole`: the member `data`, decompressed (zstd, level 19).
- Every file says its `size` and `sha256`; `same` and `patch` say the
  `from_sha256` of the old file they need.
- `usr/share/skwir/channel` (how a copy came, ADR-142) is always
  `whole`, as an installer may have removed it from its copy.

## Updating a copy

1. Read the release's `update.json` from its listing, check it against
   the release's `SHA256SUMS`, whose two signatures (from 0.10.0,
   ADR-170: `SHA256SUMS.sig`, Ed25519, and
   `SHA256SUMS.slh-dsa-sha2-128s.sig`, SLH-DSA; each in hex, by a key of
   `tools/release/release-keys.txt`) say it is skwir's, and take the patch
   whose `from` is the installed version. None, or a `from_sha256` that
   is not the installed `usr/bin/skwir`'s: download the tarball instead.
2. Download the set; check its `sha256` and `size`.
3. Make the new copy whole in a new folder beside the installed one, entry
   by entry: each folder made, each link made, each file read from the
   installed copy (`same`, `patch`: a regular file reached through no
   link, its SHA-256 `from_sha256`) or from the set's member, patched or
   decompressed, then checked against its `size` and `sha256`, written and
   given its `mode`. Give each folder its mode once what it holds is
   written (a folder of `555` holds files all the same), then put the new
   folder on disk (`fsync` or `syncfs`).
4. Any check that fails, any member missing, any old file not there:
   remove the new folder, leave the installed copy as it is, and download
   the tarball (`archives`, checked against `update.json`).
5. Swap the copies as for a tarball.

`binary` names the program and its SHA-256: where the installed
`usr/bin/skwir` is not of an earlier release's (`from_sha256`), no set
applies, and an installer may check the program it made against it.

The reference applier is `skwir-delta apply --folder INSTALLED --set SET
--out NEW` (`crates/delta`), which keeps every rule above. Each release applies every set it makes the
same way, to the earlier release's own files, and checks that it makes
its tarball's, before it publishes it.
