# ADR-053: Local Linux releases and minimal routine CI

Status: accepted, 2026-10-11 (the user chose local releases after hosted
CI and repeated package builds took too long). Amended 2026-11-24: the
full gate runs the Windows build's tests under Wine. Amended 2026-12-07:
the gate fails fast, is passed once a commit and rehearsed, and GitHub
checks main nightly.

## Context

Every push ran four full check jobs, native builds and Linux packaging;
tagging repeated the package builds. The Nix workstation already has
prepared distribution roots and build caches. ADR-040 and ADR-052 make
conventional Linux packages possible there without a container daemon.

## Decision

1. Routine GitHub CI runs one cached Rust job: workspace formatting,
   core/plugin API lint and nextest tests, and release-tool integration
   tests. UI, native workers, cross builds, dependencies, window tests and
   performance remain required full checks, run locally through
   `just release-check`. The former full workflow and package workflow
   remain available manually. A tag push validates metadata only.
2. `just release-build <tag>` requires clean source at the tagged commit,
   matching stable versions and dated changelog/AppStream metadata. It
   runs the full gate, builds and checks the AppImage and its tarball
   (added 2026-10-13), Debian, Ubuntu (added 2026-10-12), Fedora and Arch
   packages in their existing roots, and stages one bundle atomically in
   `target/releases/<tag>`. Split package names come from package
   metadata; unrelated, missing or duplicate assets fail. Existing
   bundles are not replaced. The bundle includes notes, commit/check
   records and checksums.
3. `just release-upload <tag>` verifies the bundle and the remote tag's
   commit, then creates or updates a GitHub draft through `gh`. It refuses
   published/immutable releases and unexpected remote assets, replaces
   matching draft assets, and never publishes or moves tags. Publishing
   remains the maintainer's final review. Draft uploads may be retried.

## Consequences

- Green routine CI does not prove the complete application passes. The full
  local gate is mandatory before releases; manual workflows provide an
  independent fallback. macOS/Windows runtime findings still belong to 5b.
- Workstation availability and preserving the local bundle become release
  responsibilities. The manifest records checks but is not a signature or
  hosted provenance attestation. Distribution inputs retain the existing
  packagers' caching and update policy; this does not claim reproducible bytes.
- Uploading a draft is not a transaction. Keep one operator and leave it
  unpublished while uploading; a failed upload leaves a reviewable draft
  that a retry can complete. No new application network capability is added.
- AUR publication, native installers and signing remain separate work.

The workflow and commands are described in [Releasing](../RELEASING.md).

## Amendments

- 2026-11-24 (the user's choice): **`release-check` runs the Windows
  build's tests under Wine** (`just test-windows`, ADR-035), after
  `test-all`. Run by hand only, they last passed whole on 2026-10-25,
  and a run on 2026-11-24 found 62 failures in ten crates that had come
  in unseen since. Given no arguments, `test-windows` builds the tests
  once, as `cargo test` builds the default members (their features
  unified as `test-all` has them, line tables only), and each crate's
  are then listed and run alone from that build (`--binaries-metadata`,
  a `package()` filter): listing every test program at once starts a
  Wine for each, which a busy machine's memory did not hold. A test
  that passed only on its retry is named at the end (FLAKY). It takes
  about 40 minutes, half of it building, and 42 GB in target/cross
  (2026-11-25). Wine answers for the logic, never for Windows itself
  (ADR-035).
- 2026-12-07 (the user's choice): **the gate fails fast, passes once a
  commit, is rehearsed, and main is checked nightly.** 0.9.2's release
  build stopped three times, each on a check running for the first time
  on its commit: `deny` after 16 minutes (advisories published that
  day), `test-all` after 42 (the system's rsync updated), `frames-check`
  after 53 (a race this machine almost always wins). Each
  stop cost a fix, the tag moved and the whole gate again; the run that
  passed took 4 h 35, the gate about 1 h 35 and packaging about 3 h.
  1. **The likeliest to stop first.** `release-check` runs three
     groups, each check timed as it ends: what needs no build
     (`lint-text`, the formatting and catalogs; `deny`;
     `notices-check`; `release-tools-check`), then the likeliest to
     fail (`build-release`, `smoke`, `a11y-check`, `frames-check`),
     then the long and steady (`clippy-all`, `check-cross`, `test-all`,
     `test-windows`, the readers' checks, `bench-check`). `lint-all` is
     `lint-text clippy-all check-cross`, the same commands in the same
     order. `release-preflight` runs the first group alone. A bundle's
     manifest (schema 2) records where and when the gate passed
     (`gate`) and how long each check and package took (`durations`);
     a bundle of schema 1 verifies against the checks of its day.
  2. **Once a commit.** A whole gate passed on a clean tree stamps its
     commit (`target/release-checks/<commit>.json`). `release-build`
     takes a stamp of the tag's commit, or of an ancestor whose
     difference is Markdown and `docs/` alone, at most 72 hours old,
     with the same checks and leaving out nothing the build does not
     (`SKWIR_RELEASE_SKIP`), and then runs `deny` alone before
     packaging: advisories move with the day, the rest of the first
     group only with the source. The manifest says whose stamp, and
     when its checks ran. A version bump is no document: the gate is
     rehearsed on the release commit itself.
  3. **Rehearsed.** `just release-rehearse [tag]` pushes HEAD over HTTPS
     to `check/rehearse-<hash>` (never a tag), asks GitHub's full
     workflow there, and runs `release-check`, which stamps HEAD; it
     waits for no run. A release night is: freeze, the release commit,
     rehearse, fix and rehearse again until both are green, then
     `release-build`, which takes the stamp.
  4. **Nightly.** The full workflow also runs at night on main, when no
     run of it checked main's commit yet (a rehearsal's included; one
     whose checks ran: a night that found nothing to check, or that
     GitHub did not answer, is none), on GitHub's hosted runners, free for a public repository: what
     moves outside the code (an advisory, a runner's or a system's
     tools) shows within a day, not on a release night.
  5. **Races lost here.** `frames-check` checks each step twice, the
     second time with every job of the workers made late
     (`SKWIR_SLOW_WORKERS`, ADR-163 amended): a race a fast workstation
     wins and a shared runner loses fails here every time (c3c2d03a's
     rule put back: 12 failures in 12). A run takes about 145 s, from
     97.
  6. What follows the build (`release-verify`, `release-upload`,
     `aur-prepare`, `aur-publish`) reads the release's files from the
     tag, checked out apart, whatever HEAD and the working tree hold; a
     build still needs the tag checked out, clean.

  Packaging is unchanged: seven Rust builds from scratch, one a package
  (Arch's alone about 51 minutes). The next bundle's `durations` say
  where its hours go before anything is changed there.

- 2026-12-18 (ADR-169): **`release-build` makes the patches** for copies
  others update, after the packages (`just update-patches`, timed as
  they are): the tarball by zstd, a set from each of the five newest
  earlier releases and `update.json`, in the bundle (manifest schema 3),
  which `verify` checks against `update.json`.
