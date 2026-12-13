//! SKWIR: how long another application takes to paste 100,000 files this
//! one put on a pasteboard (0100), said in the output (Skwir's ADR-062).
//! The reader is this program again, asked to read (`read <pasteboard>`),
//! while this one's main thread runs AppKit's loop, as an application's
//! does: a test of the library cannot, its main thread being the test
//! harness's. A pasteboard of its own: the user's is not touched.
//!
//! It timed the same files promised too (2026-12-13, GitHub's Mac runner):
//! put on the pasteboard in 1.7 s rather than 5.1 s, but not pasted within
//! 300 s, where made at once they were read in 10 s. A Mac's URLs are made
//! at once since. Measured beside, said and not checked: an item a file
//! promised for 100 and 1,000 files (how long each costs a paste, and how
//! many this program was asked for), and every path in one item, as the
//! deprecated `NSFilenamesPboardType` holds them, written at once and
//! promised whole, as a reader of URLs pastes them.

#[cfg(target_os = "macos")]
fn main() {
    macos::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::process::Stdio;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use gpui_macos::Pasteboard;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
    use objc2::{AnyThread as _, DefinedClass as _, MainThreadMarker, define_class, msg_send};
    #[expect(
        deprecated,
        reason = "measured beside the item a file it was deprecated for"
    )]
    use objc2_app_kit::NSFilenamesPboardType;
    use objc2_app_kit::{
        NSApplication, NSPasteboard, NSPasteboardItem, NSPasteboardItemDataProvider,
        NSPasteboardType, NSPasteboardTypeFileURL, NSPasteboardTypeOwner, NSPasteboardWriting,
    };
    use objc2_foundation::{
        NSArray, NSDate, NSDefaultRunLoopMode, NSObjectProtocol, NSRunLoop, NSString,
    };

    const FILES: usize = 100_000;

    /// How long the paste of the files as written now may take.
    const PATIENCE: Duration = Duration::from_secs(300);

    /// How long a paste measured beside may take.
    const TRYING: Duration = Duration::from_secs(120);

    /// How many times this program was asked for what it promised.
    static ASKED: AtomicUsize = AtomicUsize::new(0);

    pub fn main() {
        let args: Vec<String> = std::env::args().collect();
        if let [_, read, name] = args.as_slice()
            && read == "read"
        {
            read_as_another(name);
            return;
        }
        let mtm = MainThreadMarker::new().expect("a test of its own runs on the main thread");
        // An application, launched, as the one that copies is.
        let app = NSApplication::sharedApplication(mtm);
        app.finishLaunching();

        let pasteboard = Pasteboard::unique();
        let raw = NSPasteboard::pasteboardWithName(&NSString::from_str(&pasteboard.name()));

        // As Skwir copies: an item a file, each URL made at once.
        let paths = paths(FILES);
        let text = paths
            .iter()
            .map(|path| path.to_string_lossy())
            .collect::<Vec<_>>()
            .join("\n");
        let asked = Instant::now();
        pasteboard.write_files(&paths, &text);
        let written = asked.elapsed();
        let pasted = pasted_by_another(&pasteboard, PATIENCE);
        println!(
            "pasteboard: another application pasted {FILES} files put on the pasteboard \
             in {written:?}: {pasted}"
        );
        assert!(
            pasted.starts_with(&format!("{FILES} URLs")),
            "the paste did not read every file"
        );

        // An item a file, each URL promised.
        for files in [100, 1_000] {
            ASKED.store(0, Ordering::Relaxed);
            let asked = Instant::now();
            let provider = promise_items(&raw, files);
            let written = asked.elapsed();
            let pasted = pasted_by_another(&pasteboard, TRYING);
            println!(
                "pasteboard: an item a file promised, {files} files put on the pasteboard in \
                 {written:?}, {} asked for: {pasted}",
                ASKED.load(Ordering::Relaxed)
            );
            drop(provider);
        }

        // Every path in one item, as `NSFilenamesPboardType` holds them.
        let asked = Instant::now();
        let list = list_of(FILES);
        // SAFETY: a list of strings is the property list the type holds.
        unsafe {
            raw.declareTypes_owner(&filenames_type(), None);
            raw.setPropertyList_forType(&list, filenames());
        }
        let written = asked.elapsed();
        let pasted = pasted_by_another(&pasteboard, TRYING);
        println!(
            "pasteboard: {FILES} paths in one item, put on the pasteboard in {written:?}: \
             {pasted}"
        );

        // The same, promised whole: the list made once a reader asks.
        ASKED.store(0, Ordering::Relaxed);
        let asked = Instant::now();
        let owner = PathsOwner::new(FILES);
        let by: &AnyObject = &owner;
        // SAFETY: the owner answers `pasteboard:provideDataForType:`.
        unsafe { raw.declareTypes_owner(&filenames_type(), Some(by)) };
        let written = asked.elapsed();
        let pasted = pasted_by_another(&pasteboard, TRYING);
        println!(
            "pasteboard: {FILES} paths in one item promised whole, put on the pasteboard in \
             {written:?}, {} asked for: {pasted}",
            ASKED.load(Ordering::Relaxed)
        );
        drop(owner);
        pasteboard.clear();
    }

    fn paths(files: usize) -> Vec<PathBuf> {
        (0..files)
            .map(|n| PathBuf::from(format!("/data/many/file {n}.txt")))
            .collect()
    }

    /// The file URL of `paths(_)[n]`, as 0100 writes it.
    fn url(n: usize) -> String {
        format!("file:///data/many/file%20{n}.txt")
    }

    #[expect(
        deprecated,
        reason = "measured beside the item a file it was deprecated for"
    )]
    fn filenames() -> &'static NSPasteboardType {
        // SAFETY: a static AppKit defines.
        unsafe { NSFilenamesPboardType }
    }

    fn filenames_type() -> Retained<NSArray<NSPasteboardType>> {
        NSArray::from_slice(&[filenames()])
    }

    /// The paths of `files` files, a string each, in a list.
    fn list_of(files: usize) -> Retained<NSArray<NSString>> {
        let strings: Vec<Retained<NSString>> = paths(files)
            .iter()
            .map(|path| NSString::from_str(&path.to_string_lossy()))
            .collect();
        NSArray::from_retained_slice(&strings)
    }

    /// Puts an item for each of `files` files on `raw`, its URL promised.
    fn promise_items(raw: &NSPasteboard, files: usize) -> Retained<ItemUrls> {
        let provider = ItemUrls::new();
        let kinds = NSArray::from_slice(&[unsafe { NSPasteboardTypeFileURL }]);
        let by: &ProtocolObject<dyn NSPasteboardItemDataProvider> =
            ProtocolObject::from_ref(&*provider);
        let items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = (0..files)
            .map(|n| {
                let item = NSPasteboardItem::new();
                assert!(item.setDataProvider_forTypes(by, &kinds));
                provider
                    .ivars()
                    .borrow_mut()
                    .insert(Retained::as_ptr(&item).addr(), n);
                ProtocolObject::from_retained(item)
            })
            .collect();
        raw.clearContents();
        raw.writeObjects(&NSArray::from_retained_slice(&items));
        provider
    }

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements, and `ItemUrls`
        // does not implement `Drop`.
        /// Gives an item's file URL as a reader asks, by the item's address.
        #[unsafe(super(NSObject))]
        #[ivars = RefCell<HashMap<usize, usize>>]
        struct ItemUrls;

        unsafe impl NSObjectProtocol for ItemUrls {}

        unsafe impl NSPasteboardItemDataProvider for ItemUrls {
            #[unsafe(method(pasteboard:item:provideDataForType:))]
            fn provide(
                &self,
                _pasteboard: Option<&NSPasteboard>,
                item: &NSPasteboardItem,
                kind: &NSPasteboardType,
            ) {
                ASKED.fetch_add(1, Ordering::Relaxed);
                let n = self.ivars().borrow().get(&std::ptr::from_ref(item).addr()).copied();
                if let Some(n) = n {
                    item.setString_forType(&NSString::from_str(&url(n)), kind);
                }
            }
        }
    );

    impl ItemUrls {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(RefCell::default());
            unsafe { msg_send![super(this), init] }
        }
    }

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements, and
        // `PathsOwner` does not implement `Drop`.
        /// Gives the list of every path as a reader asks, once.
        #[unsafe(super(NSObject))]
        #[ivars = usize]
        struct PathsOwner;

        unsafe impl NSObjectProtocol for PathsOwner {}

        unsafe impl NSPasteboardTypeOwner for PathsOwner {
            #[unsafe(method(pasteboard:provideDataForType:))]
            fn provide(&self, sender: &NSPasteboard, kind: &NSPasteboardType) {
                ASKED.fetch_add(1, Ordering::Relaxed);
                let list = list_of(*self.ivars());
                let plist: &AnyObject = &list;
                // SAFETY: a list of strings is the property list the type
                // holds.
                unsafe { sender.setPropertyList_forType(plist, kind) };
            }
        }
    );

    impl PathsOwner {
        fn new(files: usize) -> Retained<Self> {
            let this = Self::alloc().set_ivars(files);
            unsafe { msg_send![super(this), init] }
        }
    }

    /// What another process says of pasting the files on `pasteboard`,
    /// this one running AppKit's loop meanwhile, for at most `patience`.
    fn pasted_by_another(pasteboard: &Pasteboard, patience: Duration) -> String {
        let me = std::env::current_exe().expect("this program");
        let mut reader = gpui_util::new_std_command(me)
            .args(["read", &pasteboard.name()])
            .stdout(Stdio::piped())
            .spawn()
            .expect("the reader started");
        let asked = Instant::now();
        let run_loop = NSRunLoop::currentRunLoop();
        loop {
            if let Some(status) = reader.try_wait().expect("the reader waited for") {
                let mut said = String::new();
                if let Some(mut out) = reader.stdout.take() {
                    use std::io::Read as _;
                    out.read_to_string(&mut said).expect("the reader's answer");
                }
                if !status.success() {
                    return format!("the reader failed ({status}): {}", said.trim());
                }
                return format!("{} (all told, {:?})", said.trim(), asked.elapsed());
            }
            if asked.elapsed() > patience {
                let _ = reader.kill();
                let _ = reader.wait();
                return format!("not pasted within {patience:?}");
            }
            let soon = NSDate::dateWithTimeIntervalSinceNow(0.05);
            // SAFETY: a static AppKit's Foundation defines.
            run_loop.runMode_beforeDate(unsafe { NSDefaultRunLoopMode }, &soon);
        }
    }

    /// The reader: the URLs on the pasteboard `name`, as an application
    /// pasting files reads them, how many and how long that took.
    fn read_as_another(name: &str) {
        let pasteboard = Pasteboard::named(name);
        let asked = Instant::now();
        let read = pasteboard.read_urls().len();
        let took = asked.elapsed();
        println!("{read} URLs read in {took:?}");
    }
}
