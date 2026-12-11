//! Where the window listens, and how one reaches it (ADR-043): a Unix
//! socket in a folder of the user's alone, or on Windows a named pipe in
//! the user's name that the user alone may open, its client saying
//! nothing before it knows the user's own process serves it. One skwir
//! listens; a second finds it taken.

use std::path::PathBuf;

/// The channel's address: a socket's path, or a pipe's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address(pub PathBuf);

impl Address {
    /// The user's script endpoint beside the agent endpoint. The listener,
    /// never MCP metadata, decides whether a call may act as the user.
    pub fn scripts(&self) -> Self {
        let mut path = self.0.as_os_str().to_owned();
        path.push(".scripts");
        Self(path.into())
    }
}

/// Where the user's skwir listens: `control.sock` in skwir's runtime
/// folder (`folders::runtime`: `$XDG_RUNTIME_DIR/skwir` on Linux, the
/// user's own `$TMPDIR` on macOS, else a folder of the user's in the
/// temporary folder); `\\.\pipe\skwir-control-<SID>` on Windows, named
/// by the user's SID: two accounts of one name (a local one and a
/// domain's) are two users.
pub fn address() -> Option<Address> {
    #[cfg(unix)]
    {
        let folder = skwir_core::folders::runtime()?;
        Some(Address(folder.join("control.sock")))
    }
    #[cfg(windows)]
    {
        let user = skwir_platform::windows::user_sid()?;
        Some(Address(PathBuf::from(format!(
            r"\\.\pipe\skwir-control-{user}"
        ))))
    }
}

/// Why no window answers.
#[derive(Debug)]
pub struct NotListening;

impl std::fmt::Display for NotListening {
    /// Its words: English, but in the reader's language while an error's
    /// chain is said (`Words::of_error`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(
            &skwir_core::words!(
                control_not_listening = "Skwir is not open, or Agents and scripts is off: open Skwir and turn it on in Settings, Plugins",
                note = "Read by scripts and agents: no window answers. Agents and scripts is a plugin's name; Settings, Plugins is where it is turned on."
            ),
            f,
        )
    }
}

impl std::error::Error for NotListening {}

/// Why the channel is not reached, or not listened on: another account
/// made a pipe of its name first (Windows, where anyone may make a pipe
/// of a name not taken). Nothing is said to it.
#[cfg(windows)]
#[derive(Debug)]
pub struct NotTheUsers;

#[cfg(windows)]
impl std::fmt::Display for NotTheUsers {
    /// Its words: English, but in the reader's language while an error's
    /// chain is said (`Words::of_error`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(
            &skwir_core::words!(
                control_not_the_users = "another account holds the channel for agents and scripts",
                note = "An error read by scripts and agents, and in a notice after 'Agents and scripts cannot listen:': on Windows, another user account made the channel's named pipe first, so nothing is said there. In lower case."
            ),
            f,
        )
    }
}

#[cfg(windows)]
impl std::error::Error for NotTheUsers {}

#[cfg(unix)]
mod imp {
    use std::os::unix::fs::PermissionsExt as _;

    use anyhow::Context as _;

    use tokio::net::{UnixListener, UnixStream};

    use super::{Address, NotListening};

    pub type Stream = UnixStream;

    /// The listening socket, removed with it.
    pub struct Listener {
        listener: UnixListener,
        path: std::path::PathBuf,
    }

    impl Listener {
        pub async fn accept(&mut self) -> std::io::Result<Stream> {
            self.listener.accept().await.map(|(stream, _)| stream)
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    /// Listen at `address`, in a folder that is the user's alone. `None`
    /// when another skwir listens there already. A socket left by a skwir
    /// that ended without removing it is replaced.
    pub fn listen(address: &Address) -> anyhow::Result<Option<Listener>> {
        let path = &address.0;
        let folder = path
            .parent()
            .ok_or_else(|| anyhow::anyhow!(channel_folder()))?;
        // Another part of skwir may have made it first (the marker of the
        // one taking launches, a socket of the remote plugin's): made the
        // user's alone, whoever did.
        skwir_core::folders::private(folder).context(channel_folder())?;
        if path.exists() {
            match std::os::unix::net::UnixStream::connect(path) {
                Ok(_) => return Ok(None),
                Err(_) => std::fs::remove_file(path)?,
            }
        }
        let listener = UnixListener::bind(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        Ok(Some(Listener {
            listener,
            path: path.clone(),
        }))
    }

    /// What failed: the folder the channel is in, made or found.
    fn channel_folder() -> skwir_core::words::Words {
        skwir_core::words!(
            control_channel_folder = "the channel's folder",
            note = "An error's first part, why follows: the folder where the window listens for agents and scripts could not be made."
        )
    }

    pub async fn connect(address: &Address) -> anyhow::Result<Stream> {
        UnixStream::connect(&address.0)
            .await
            .map_err(|_| NotListening.into())
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::{OsStr, OsString};

    use skwir_platform::windows::pipe::{Private, served_by_this_user};
    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
    };

    use super::{Address, NotListening, NotTheUsers};

    pub type Stream = NamedPipeServer;

    /// The pipe's next instance, waiting for a client.
    pub struct Listener {
        name: OsString,
        next: NamedPipeServer,
    }

    impl Listener {
        pub async fn accept(&mut self) -> std::io::Result<Stream> {
            self.next.connect().await?;
            let next = instance(&self.name, false)?;
            Ok(std::mem::replace(&mut self.next, next))
        }
    }

    /// An instance of the pipe `name`, which the user alone may open (a
    /// DACL naming them alone: Windows' default lets every account read
    /// it), local clients alone; the pipe's first where `first`.
    // tokio takes the security attributes as a raw pointer: the one
    // `unsafe` call, given what `Private` holds for the call.
    #[allow(unsafe_code)]
    fn instance(name: &OsStr, first: bool) -> std::io::Result<NamedPipeServer> {
        let mut private = Private::new()?;
        let mut options = ServerOptions::new();
        options
            .first_pipe_instance(first)
            .reject_remote_clients(true);
        // SAFETY: `attributes` points at the SECURITY_ATTRIBUTES `private`
        // holds, alive and in place for the call.
        unsafe { options.create_with_security_attributes_raw(name, private.attributes()) }
    }

    /// Listen at `address`. `None` when another skwir of the user's has
    /// the pipe; refused when another account made it first.
    pub fn listen(address: &Address) -> anyhow::Result<Option<Listener>> {
        let name = address.0.clone().into_os_string();
        match instance(&name, true) {
            Ok(next) => Ok(Some(Listener { name, next })),
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                if held_by_this_user(&name) {
                    Ok(None)
                } else {
                    Err(NotTheUsers.into())
                }
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Whether the pipe `name`, which is there, is served by the user's
    /// own process: opened as a client to ask, which the window serving
    /// it takes for a client gone at once. One busy is serving clients,
    /// taken for a skwir's (its clients ask whose it is all the same).
    fn held_by_this_user(name: &OsStr) -> bool {
        match ClientOptions::new().open(name) {
            Ok(pipe) => served_by_this_user(&pipe),
            Err(error) => error.raw_os_error() == Some(PIPE_BUSY),
        }
    }

    /// Windows' `ERROR_PIPE_BUSY`: every instance of the pipe is taken.
    const PIPE_BUSY: i32 = 231;
    /// How long a client waits for an instance of a busy pipe: the window
    /// makes the next one as soon as it took a client (`accept`).
    const BUSY_PATIENCE: std::time::Duration = std::time::Duration::from_secs(5);

    /// A busy pipe is a window that listens, between two clients: asked
    /// again shortly, as tokio's documentation has it, never taken for
    /// one that does not listen. Opened so that its server may know who
    /// the client is, never act as it (tokio's default), and nothing said
    /// on it unless the user's own process serves it.
    pub async fn connect(address: &Address) -> anyhow::Result<NamedPipeClient> {
        let deadline = tokio::time::Instant::now() + BUSY_PATIENCE;
        loop {
            match ClientOptions::new().open(address.0.as_os_str()) {
                Ok(client) if served_by_this_user(&client) => return Ok(client),
                Ok(_) => return Err(NotTheUsers.into()),
                Err(error)
                    if error.raw_os_error() == Some(PIPE_BUSY)
                        && tokio::time::Instant::now() < deadline =>
                {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                Err(_) => return Err(NotListening.into()),
            }
        }
    }
}

pub use imp::{Listener, connect, listen};

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// A pipe of this test's own, apart from the user's channel.
    fn test_address(name: &str) -> Address {
        Address(PathBuf::from(format!(
            r"\\.\pipe\skwir-control-test-{}-{name}",
            std::process::id()
        )))
    }

    /// The channel's pipe is the user's alone, and a client reaches it
    /// once it finds the user's own process serving it; a second skwir
    /// finds it taken by one of the user's, not refused. (Another
    /// account's pipe cannot be made in a test.)
    #[test]
    fn the_user_s_own_window_is_reached() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let address = test_address("reached");
            let mut listener = listen(&address).unwrap().expect("the first listens");
            let (client, served) = tokio::join!(connect(&address), listener.accept());
            client.unwrap();
            served.unwrap();
            if skwir_core::system::under_wine("FILE_FLAG_FIRST_PIPE_INSTANCE") {
                return;
            }
            assert!(listen(&address).unwrap().is_none(), "taken by the user's");
        });
    }
}
