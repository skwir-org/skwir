# skwird-protocol

The messages a client and [skwird](https://github.com/skwir-org/skwird)'s
engine say to each other, as JSON lines: a query of file names, the
coverage of a folder (how far an answer can be trusted), a sync, changes
since a token. Version 0, experimental until declared stable: an engine
says in its hello which versions and which features it speaks.

Most programs want [`skwird-client`](https://crates.io/crates/skwird-client),
which finds or starts an engine and speaks this for them. This crate
depends on `serde` and `serde_json` alone.

The protocol is described in skwird's `docs/DESIGN.md` (Protocol), and
the tests keep transcripts of real exchanges in `transcripts/`.

Licensed under either of the Apache License, Version 2.0, or the MIT
license, at your option.
