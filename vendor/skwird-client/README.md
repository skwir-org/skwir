# skwird-client

A client of [skwird](https://github.com/skwir-org/skwird), an index of
file names for Linux, macOS and Windows kept current by the system's
change notifications. It finds an engine (the system service's, the
user's, or one it starts where skwird is installed), says hello, and
asks it: which names match, how far the answer can be trusted, what
changed since a token.

A program must work without skwird: every failure is an error to do
without, never a reason to stop. Every call can be given up on, after a
silence of the engine's or from another thread.

```rust,ignore
use skwird_client::{Client, Find};

// The system's engine or the user's, or `skwird` started where neither answers.
let client = Client::connect(&Find::new("my-program"))?;
```

`fake` is an engine of a test's making, for a client's own tests. On
Windows, an engine is reached by a named pipe.

Licensed under either of the Apache License, Version 2.0, or the MIT
license, at your option.
