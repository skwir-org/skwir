# ADR-170: A release signs its checksums twice, Ed25519 and SLH-DSA

Status: accepted 2026-12-18 (the user's choices: sign from 0.10.0;
Ed25519 in Mandara's format, and a post-quantum signature beside it from
the start). Amends ADR-053 (a step of `release-build`) and ADR-169 (what
proves `update.json`).

## Context

- **Releases were unsigned.** `SHA256SUMS` lists every asset, but
  whoever can replace a release's files can replace it too. Only the
  apt and dnf repositories are signed (ADR-142), by an OpenPGP key that is
  valid 180 days at a time and extended.
- **Mandara asked** (issue #47) to verify a signature if skwir signed.
  Its own releases sign their `SHA256SUMS` with Ed25519, as
  `SHA256SUMS.sig`, 64 bytes in hex, checked by `ring` against keys
  compiled in from a `release-keys.txt` (a new key added before the old
  is let go of). Mandara checks no OpenPGP or minisign signature today.
- **Ed25519 falls to a quantum computer** large enough to derive a
  private key from its public key, which could then sign a release.
  None exists: the largest elliptic-curve key recovered on quantum
  hardware is 15 bits (Project Eleven's Q-Day Prize, April 2026,
  <https://www.coindesk.com/tech/2026/04/24/researcher-wins-1-bitcoin-bounty-for-largest-quantum-attack-on-underlying-tech>;
  none larger reported by December 2026). But the estimates keep
  falling (under 1,200 logical qubits for a 256-bit curve, Google
  Quantum AI, March 30, 2026,
  <https://research.google/blog/safeguarding-cryptocurrency-by-disclosing-quantum-vulnerabilities-responsibly/>),
  NIST deprecates EdDSA after 2030 (IR 8547, final in October 2026), and a signature's verifiers
  must trust a post-quantum key before such a machine exists: the slow
  part is reaching them (keys compiled into an updater), not signing.
- **What OpenSSL 3.5 signs**, measured on a 27 KB `SHA256SUMS`:

  | | Public key | Signature | Signing |
  |---|---|---|---|
  | Ed25519 | 32 B | 64 B | 6 ms |
  | ML-DSA-65 (FIPS 204, lattices) | 1,952 B | 3,309 B | 9 ms |
  | SLH-DSA-SHA2-128s (FIPS 205, hashes) | 32 B | 7,856 B | 225 ms |

  `ring` 0.17 verifies OpenSSL's Ed25519 signature, and RustCrypto's
  `slh-dsa` its SLH-DSA one (pure, no context), each refusing a file
  changed by a bit.

## Decision

1. **Each release from 0.10.0 signs its `SHA256SUMS` twice**: with
   Ed25519, as `SHA256SUMS.sig`, and with SLH-DSA-SHA2-128s, as
   `SHA256SUMS.slh-dsa-sha2-128s.sig`, each the raw signature in hex
   and a line end, over the file's bytes (pure EdDSA; pure SLH-DSA, empty
   context, as OpenSSL signs by default). `SHA256SUMS` lists every other
   asset, `update.json` included, and neither signature: one file
   checked vouches for the release.
2. **Ed25519 in Mandara's format,** so that what verifies Mandara's
   releases verifies skwir's, its key added. **SLH-DSA beside it,** for
   a quantum computer: hash-based, it rests on SHA-256 alone, which
   `SHA256SUMS` already rests on, where ML-DSA adds the younger lattice
   problems; its public key is 32 bytes, a line of `release-keys.txt`
   as Ed25519's; its larger signature and slower signing cost nothing
   once a release.
3. **A release is genuine where both verify.** A verifier checks each
   signature it knows, and once it knows SLH-DSA's it refuses a release
   without it: else a forger strips it and forges Ed25519's alone.
4. **The public keys** are `tools/release/release-keys.txt`, a line
   each, `<name> <hex>`. A key changed is added after the old, which is
   removed once those who verify know the new one (at once, a key
   exposed): a release verifies by any key listed for each algorithm.
5. **The private keys** are made once by `just release-keys`, encrypted
   by one passphrase, in a folder of the publisher's alone outside the
   source (`~/.local/share/skwir-build/release-keys/`,
   `SKWIR_RELEASE_KEYS`). `release-build` asks for the passphrase as it
   starts, checks that the keys sign as those published before the hour
   of checks, and signs once the bundle is made; `verify` (and so
   `upload`) checks both signatures against the tag's
   `release-keys.txt`. The manifest's schema is 4.
6. **OpenSSL** signs and verifies (3.5 or later, the dev shell's): no
   cryptography of Skwir's own, no new dependency.

## Consequences

- Mandara verifies skwir's releases with code it has, and adds the
  post-quantum check when its crates are ready; the reply to issue #47
  says so.
- Anyone checks a release by hand with OpenSSL and coreutils
  (`docs/RELEASING.md`), not with a tool they know as gpg's or
  minisign's: the price of one format with Mandara.
- Two secrets more to keep, and to back up: a key lost cannot sign, and
  those who compiled it in must be told of another.
- The apt and dnf repositories stay signed by OpenPGP, which apt and rpm
  require.
- Signatures say who published the files, not how they were built: no
  CI provenance (ADR-053 builds on the publisher's machine).
- `update-patches` checks the earlier releases it downloads against
  `SHA256SUMS` and GitHub's digest, and, from 0.10.0, the first signed,
  that file's two signatures (built 2026-12-21, for 0.11.0): a later
  release without them is refused.
- Amended 2026-12-18, by skwir-9d's review: the private keys are
  encrypted by scrypt (N 2^14, r 8, p 16: 16 MiB and 0.4 s a guess;
  OpenSSL refuses more than 32 MiB), no longer by `genpkey`'s PBKDF2 at
  2,048 iterations (5 ms a guess), should their folder leak. Keys made
  before are encrypted again by `just release-keys --encrypt-again`, or
  by another passphrase with `--change-passphrase`, which asks the old
  one at the prompt.
  Both keys are made beside their folder before either is put in it.
