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

/// Why the channel is not reached, or not listened on: a pipe of its name
/// is there and stays busy (Windows), a window of the user's that hangs
/// or another account keeping its one instance; which, no one can tell.
/// Never taken for no window: `skwir cmd` does not run the command
/// without it.
#[cfg(windows)]
#[derive(Debug)]
pub struct NotAnswering;

#[cfg(windows)]
impl std::fmt::Display for NotAnswering {
    /// Its words: English, but in the reader's language while an error's
    /// chain is said (`Words::of_error`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(
            &skwir_core::words!(
                control_not_answering = "the channel for agents and scripts does not answer",
                note = "An error read by scripts and agents, and in a notice after 'Agents and scripts cannot listen:': on Windows, the channel's named pipe is there but stays busy, a window that hangs or another user account keeping it. In lower case."
            ),
            f,
        )
    }
}

#[cfg(windows)]
impl std::error::Error for NotAnswering {}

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

    use super::{Address, NotAnswering, NotListening, NotTheUsers};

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
    /// the pipe; refused when another account made it first, or when the
    /// pipe stays busy (`NotAnswering`: a window of the user's that
    /// hangs is not said to be another account's). A pipe gone between
    /// the two questions (the other skwir quit) is made again.
    pub fn listen(address: &Address) -> anyhow::Result<Option<Listener>> {
        let name = address.0.clone().into_os_string();
        let mut again = true;
        loop {
            match instance(&name, true) {
                Ok(next) => return Ok(Some(Listener { name, next })),
                Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                    match holder(&name) {
                        Holder::User => return Ok(None),
                        Holder::Gone if again => again = false,
                        Holder::Busy => return Err(NotAnswering.into()),
                        Holder::Gone | Holder::Other => return Err(NotTheUsers.into()),
                    }
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// Who holds a pipe that was there a moment ago.
    enum Holder {
        /// A process of the user's serves it: another skwir's window.
        User,
        /// Another account: it served or refused.
        Other,
        /// Nobody: busy past [`PROBE_PATIENCE`], a window of the user's
        /// that hangs or another account keeping its one instance.
        Busy,
        /// Nobody any more.
        Gone,
    }

    /// Who holds the pipe `name`: opened as a client to ask, which the
    /// window serving it takes for a client gone at once. Busy, it is
    /// asked again: a window that listens has its next instance ready
    /// but for a moment after each client, so one busy for
    /// [`PROBE_PATIENCE`] does not answer. Refused, it is another
    /// account's: the user's own lets the user in.
    fn holder(name: &OsStr) -> Holder {
        let deadline = std::time::Instant::now() + PROBE_PATIENCE;
        loop {
            match ClientOptions::new().open(name) {
                Ok(pipe) if served_by_this_user(&pipe) => return Holder::User,
                Err(error) if error.raw_os_error() == Some(PIPE_BUSY) => {
                    if std::time::Instant::now() >= deadline {
                        return Holder::Busy;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                Err(error) if error.raw_os_error() == Some(NOT_FOUND) => return Holder::Gone,
                // Served by another account, or refused.
                _ => return Holder::Other,
            }
        }
    }

    /// Windows' `ERROR_FILE_NOT_FOUND`: no pipe of the name.
    const NOT_FOUND: i32 = 2;
    /// Windows' `ERROR_ACCESS_DENIED`: the pipe's DACL keeps the user out.
    const ACCESS_DENIED: i32 = 5;
    /// Windows' `ERROR_PIPE_BUSY`: every instance of the pipe is taken.
    const PIPE_BUSY: i32 = 231;
    /// How long a skwir starting asks again whose a busy pipe is: a
    /// window's is free again within a moment. Short: turning Agents and
    /// scripts off waits for the thread that asks.
    const PROBE_PATIENCE: std::time::Duration = std::time::Duration::from_millis(500);
    /// How long a client waits for an instance of a busy pipe: the window
    /// makes the next one as soon as it took a client (`accept`).
    const BUSY_PATIENCE: std::time::Duration = std::time::Duration::from_secs(5);

    /// A busy pipe is a window that listens, between two clients: asked
    /// again shortly, as tokio's documentation has it, never taken for
    /// one that does not listen; busy past [`BUSY_PATIENCE`], it does not
    /// answer (`NotAnswering`). No window listens (`NotListening`) where
    /// no pipe has the name, and only there: what says so lets `skwir
    /// cmd` run the command without the window. Opened so that its
    /// server may know who the client is, never act as it (tokio's
    /// default), and nothing said on it unless it is the user's and the
    /// user's own process serves it. One whose DACL keeps the user out
    /// is another account's: the user's own lets the user in.
    pub async fn connect(address: &Address) -> anyhow::Result<NamedPipeClient> {
        connect_within(address, BUSY_PATIENCE).await
    }

    /// [`connect`], a busy pipe waited for as long as `patience`.
    pub(super) async fn connect_within(
        address: &Address,
        patience: std::time::Duration,
    ) -> anyhow::Result<NamedPipeClient> {
        let deadline = tokio::time::Instant::now() + patience;
        loop {
            match ClientOptions::new().open(address.0.as_os_str()) {
                Ok(client) if served_by_this_user(&client) => return Ok(client),
                Ok(_) => return Err(NotTheUsers.into()),
                Err(error) if error.raw_os_error() == Some(ACCESS_DENIED) => {
                    return Err(NotTheUsers.into());
                }
                Err(error) if error.raw_os_error() == Some(PIPE_BUSY) => {
                    if tokio::time::Instant::now() >= deadline {
                        return Err(NotAnswering.into());
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                Err(error) if error.raw_os_error() == Some(NOT_FOUND) => {
                    return Err(NotListening.into());
                }
                Err(error) => return Err(error.into()),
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

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    /// A pipe of `address` made with the descriptor `sddl` writes, as
    /// another account's would be: the pipe's first, its other options
    /// the window's.
    // tokio takes the security attributes as a raw pointer.
    #[allow(unsafe_code)]
    fn made_as(address: &Address, sddl: &str) -> tokio::net::windows::named_pipe::NamedPipeServer {
        let mut descriptor = skwir_platform::windows::pipe::Private::of(sddl).unwrap();
        // SAFETY: the attributes `descriptor` holds, alive and in place
        // for the call.
        unsafe {
            tokio::net::windows::named_pipe::ServerOptions::new()
                .first_pipe_instance(true)
                .reject_remote_clients(true)
                .create_with_security_attributes_raw(&address.0, descriptor.attributes())
        }
        .unwrap()
    }

    /// A pipe whose DACL keeps the user out is another account's: a
    /// client is refused, never told no window listens, which `skwir
    /// cmd` would take to run the command without the window.
    #[test]
    fn a_pipe_that_keeps_the_user_out_is_another_account_s() {
        if skwir_core::system::under_wine("a pipe's DACL keeping its maker's user out") {
            return;
        }
        runtime().block_on(async {
            let address = test_address("denied");
            let sid = skwir_platform::windows::user_sid().unwrap();
            let _theirs = made_as(&address, &format!("O:{sid}D:P"));
            let opened = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&address.0);
            assert!(opened.is_err(), "a DACL with no entry lets no one in");
            let refused = connect(&address).await.unwrap_err();
            assert!(refused.is::<NotTheUsers>(), "{refused:#}");
        });
    }

    /// A pipe kept busy does not answer, a window of the user's that
    /// hangs or another account's: a client is told so, never that no
    /// window listens, which `skwir cmd` would take to run the command
    /// without the window.
    #[test]
    fn a_client_of_a_pipe_kept_busy_is_told_it_does_not_answer() {
        runtime().block_on(async {
            let address = test_address("busy-client");
            let sid = skwir_platform::windows::user_sid().unwrap();
            let _theirs = made_as(&address, &format!("O:{sid}D:P(A;;GA;;;{sid})"));
            // Its one instance taken: busy.
            let _held = tokio::net::windows::named_pipe::ClientOptions::new()
                .open(&address.0)
                .unwrap();
            let refused = imp::connect_within(&address, std::time::Duration::from_millis(200))
                .await
                .unwrap_err();
            assert!(refused.is::<NotAnswering>(), "{refused:#}");
            assert!(!crate::client::not_listening(&refused));
        });
    }

    /// No pipe of the name, and only that, is no window that listens.
    #[test]
    fn no_pipe_is_no_window() {
        runtime().block_on(async {
            let refused = connect(&test_address("none")).await.unwrap_err();
            assert!(crate::client::not_listening(&refused), "{refused:#}");
        });
    }

    /// A pipe kept busy is no window's that listens, which has its next
    /// instance ready but for a moment: a skwir starting is told it does
    /// not answer, never takes it for one of the user's that listens nor
    /// for another account's.
    #[test]
    fn a_pipe_kept_busy_is_not_taken_for_a_window() {
        if skwir_core::system::under_wine("FILE_FLAG_FIRST_PIPE_INSTANCE") {
            return;
        }
        runtime().block_on(async {
            let address = test_address("busy");
            let sid = skwir_platform::windows::user_sid().unwrap();
            let _theirs = made_as(&address, &format!("O:{sid}D:P(A;;GA;;;{sid})"));
            // Its one instance taken: busy.
            let _held = tokio::net::windows::named_pipe::ClientOptions::new()
                .open(&address.0)
                .unwrap();
            match listen(&address) {
                Err(refused) => assert!(refused.is::<NotAnswering>(), "{refused:#}"),
                Ok(listening) => panic!("taken: {}", listening.is_some()),
            }
        });
    }
}
