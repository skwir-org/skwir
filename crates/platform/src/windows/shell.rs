//! Windows' shell, asked on threads of Skwir's own, each a
//! single-threaded apartment that serves its calls in order for the
//! program's life and hands its messages on while it waits: a handler
//! that goes on after its call returns (a DDE conversation, a
//! `DelegateExecute` object) finds it there. Nothing of COM's leaves them:
//! what goes wrong comes back as its code and its text ([`Refused`]).
//!
//! - `skwir-shell` ([`on_shell`]): what opens what, opening files with an
//!   application's handler, and the system's opener.
//! - `skwir-dialogs` ([`on_dialogs`]): the system's dialogs, modal there
//!   until the user closes them, so that the shell's thread serves on
//!   meanwhile; started with the first. Its apartment lives on too: the
//!   Open with dialog may open the file chosen there, by DDE.
//!
//! Wine runs both (`the_shells_thread_serves_every_call_in_order`,
//! `the_shell_serves_on_while_a_dialog_is_open`).

use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};

use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, TranslateMessage,
};

/// `call` on the shell's thread, after those asked before it, and its
/// answer; in place when asked there (from a call). `None` where the
/// thread could not start, or the call panicked. Waits: call from a
/// worker.
pub(crate) fn on_shell<T: Send + 'static>(call: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    on(&SHELL, "skwir-shell", None, call)
}

/// `call` on the shell's thread, as [`on_shell`], its answer waited for
/// `limit` at most: `None` past it, the call made there still, in its
/// turn, its answer dropped. For what is asked again later (the Recent
/// folder's shortcuts), behind a file being opened that holds the thread.
pub(crate) fn on_shell_within<T: Send + 'static>(
    limit: std::time::Duration,
    call: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    on(&SHELL, "skwir-shell", Some(limit), call)
}

/// `call` on the dialogs' thread, as [`on_shell`]: a dialog of the
/// system's, modal there until the user closes it, while the shell's
/// thread serves on.
pub(crate) fn on_dialogs<T: Send + 'static>(
    call: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    on(&DIALOGS, "skwir-dialogs", None, call)
}

/// What the shell refused, made plain on its thread: its code and its
/// text, nothing of COM's (an error object belongs to its apartment).
#[derive(Debug)]
struct Refused {
    code: i32,
    text: String,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({:#010X})", self.text, self.code)
    }
}

impl std::error::Error for Refused {}

/// `error` as [`Refused`]. On the thread that called.
pub(crate) fn plain(error: &::windows::core::Error) -> anyhow::Error {
    Refused {
        code: error.code().0,
        text: error.message().trim_end().to_owned(),
    }
    .into()
}

/// Why nothing was asked of the shell: COM did not start for it.
pub(crate) fn no_shell() -> anyhow::Error {
    skwir_core::words!(
        apps_windows_no_shell = "Windows' shell did not answer",
        note = "Why a file could not be opened, an application asked to open one, or Windows' Open with dialog shown: the system's shell (COM) did not start."
    )
    .into()
}

/// A call to make on an apartment's thread.
type Call = Box<dyn FnOnce() + Send>;

/// The calls waiting for an apartment's thread, in order.
struct Queue {
    calls: parking_lot::Mutex<VecDeque<Call>>,
    /// An event set as a call is queued: the thread waits on it and on
    /// its messages at once, and a call queued while a dialog's loop
    /// handed its messages on is not missed.
    queued: isize,
}

impl Queue {
    fn push(&self, call: Call) {
        self.calls.lock().push_back(call);
        // SAFETY: the queue's event, made with it and never closed.
        unsafe { SetEvent(self.queued as HANDLE) };
    }

    fn pop(&self) -> Option<Call> {
        self.calls.lock().pop_front()
    }
}

/// An apartment's thread, once started: its queue, and which thread it
/// is.
struct Apartment {
    queue: Arc<Queue>,
    thread: std::thread::ThreadId,
}

/// Each started the first time it is asked; `None` where it could not
/// start (COM refused).
static SHELL: OnceLock<Option<Apartment>> = OnceLock::new();
static DIALOGS: OnceLock<Option<Apartment>> = OnceLock::new();

/// `call` on `apartment`'s thread, `name`d as it starts, after those
/// asked before it, and its answer, waited for `limit` at most where one
/// is given; in place when asked there.
fn on<T: Send + 'static>(
    apartment: &OnceLock<Option<Apartment>>,
    name: &'static str,
    limit: Option<std::time::Duration>,
    call: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let apartment = apartment.get_or_init(|| start(name)).as_ref()?;
    if std::thread::current().id() == apartment.thread {
        return Some(call());
    }
    let (answer, answered) = std::sync::mpsc::sync_channel(1);
    apartment.queue.push(Box::new(move || {
        let _ = answer.send(call());
    }));
    match limit {
        Some(limit) => answered.recv_timeout(limit).ok(),
        None => answered.recv().ok(),
    }
}

/// Start an apartment's thread, and wait until COM started there.
fn start(name: &'static str) -> Option<Apartment> {
    // SAFETY: no attributes nor name: an event that resets itself once
    // waited on, not set, kept for the program's life.
    let queued = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
    if queued.is_null() {
        return None;
    }
    let queue = Arc::new(Queue {
        calls: parking_lot::Mutex::default(),
        queued: queued as isize,
    });
    let (ready, started) = std::sync::mpsc::sync_channel(1);
    let serving = Arc::clone(&queue);
    let thread = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || serve(&serving, &ready))
        .ok()?;
    started.recv().ok().filter(|&up| up)?;
    Some(Apartment {
        queue,
        thread: thread.thread().id(),
    })
}

/// An apartment's thread: COM in a single-threaded apartment, for good;
/// each call as it comes, in order; and the thread's messages handed on
/// meanwhile, as the shell's objects ask of their apartment.
fn serve(queue: &Queue, ready: &std::sync::mpsc::SyncSender<bool>) {
    // SAFETY: COM started on this thread, never ended: the thread serves
    // for the program's life.
    let up = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let _ = ready.send(up);
    if !up {
        return;
    }
    let queued = queue.queued as HANDLE;
    let mut message = MSG::default();
    loop {
        while let Some(call) = queue.pop() {
            // A call that panics ends alone: its asker hears nothing, and
            // the thread serves on.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(call));
        }
        // SAFETY: this thread's own queue, read into a message it owns
        // and handed back as the system asks.
        unsafe {
            while PeekMessageW(&raw mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
        // SAFETY: the queue's event, alive for good; woken by a call, or
        // by a message for a window of this thread's (a handler's).
        unsafe {
            MsgWaitForMultipleObjectsEx(
                1,
                &raw const queued,
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            )
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One thread serves every call to the shell, in order, whoever asks,
    /// for good: a call that panics ends alone, and one made from a call
    /// runs in place. Wine runs it.
    #[test]
    fn the_shells_thread_serves_every_call_in_order() {
        let thread = || std::thread::current().id();
        let first = on_shell(thread).expect("COM starts");
        let served = parking_lot::Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for asker in 0..4 {
                let served = &served;
                scope.spawn(move || {
                    for call in 0..8 {
                        let (on, order) = on_shell(move || (thread(), (asker, call))).unwrap();
                        assert_eq!(on, first);
                        served.lock().push(order);
                    }
                });
            }
        });
        let served = served.into_inner();
        assert_eq!(served.len(), 32);
        for asker in 0..4 {
            let calls: Vec<usize> = served
                .iter()
                .filter(|(of, _)| *of == asker)
                .map(|&(_, call)| call)
                .collect();
            assert_eq!(calls, (0..8).collect::<Vec<_>>(), "each asker's in order");
        }
        assert_eq!(on_shell(|| -> u8 { panic!("a call that fails") }), None);
        assert_eq!(on_shell(thread), Some(first), "served on after a panic");
        assert_eq!(
            on_shell(move || on_shell(thread)),
            Some(Some(first)),
            "a call's own call runs in place"
        );
        assert_ne!(first, thread(), "never the asker's");
    }

    /// A dialog modal on its thread until the user closes it (here, a
    /// call waiting to be let go) holds no call to the shell: those asked
    /// meanwhile are answered, on the shell's thread. Wine runs it.
    #[test]
    fn the_shell_serves_on_while_a_dialog_is_open() {
        let thread = || std::thread::current().id();
        let (close, closed) = std::sync::mpsc::channel::<()>();
        let (shown, showing) = std::sync::mpsc::channel();
        let dialog = std::thread::spawn(move || {
            on_dialogs(move || {
                let _ = shown.send(thread());
                let _ = closed.recv();
                thread()
            })
        });
        let dialogs = showing
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the dialog is shown");
        let shell = on_shell(thread).expect("the shell answers while the dialog is open");
        assert_ne!(shell, dialogs, "two threads");
        close.send(()).unwrap();
        assert_eq!(dialog.join().unwrap(), Some(dialogs));
        assert_eq!(on_dialogs(thread), Some(dialogs), "its thread serves on");
    }
}
