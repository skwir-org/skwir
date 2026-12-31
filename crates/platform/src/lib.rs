//! skwir platform adapters.
//!
//! Every module exposes one cross-platform API. Linux has real
//! implementations; other targets get stubs that return nothing, so the crate
//! builds everywhere and Phase 5 fills them in.
//!
//! - [`mime`]: type detection by name (no I/O) or by content.
//! - [`about`]: the system's name for itself, and where skwir's licences are installed.
//! - [`access`]: what the system adds to a file's mode (access lists, capabilities, a security label).
//! - [`bat`]: where bat, the pager, keeps the themes its user added.
//! - [`calendar`]: the user's time zone and first weekday, for dates people read.
//! - [`desktop`]: what the desktop is told while long actions run: notices, progress, sleep and
//!   the session's end held off, the presence of a Skwir finishing without its window.
//! - [`handover`]: a later launch handed to a Skwir finishing without its window.
//! - [`icons`]: XDG icon theme lookup with caching.
//! - [`idle`]: whether the user is away from the session, for what runs without a window.
//! - [`picture`]: picture files decoded and sized the way their EXIF Orientation turns them.
//! - [`thumbnails`]: the freedesktop thumbnail cache: lookup, load, store.
//! - [`thumb_providers`]: thumbnail providers for the core service: cache, image decoder, external thumbnailers.
//! - [`magick`]: `ImageMagick`, isolated, for the pictures nothing else draws.
//! - [`places`]: home, XDG user dirs, GTK bookmarks, mounted volumes.
//! - [`open`]: open with the default application, open a terminal.
//! - [`apps`]: the desktop's applications, what opens which type, launching one.
//! - [`file`]: opening the user's files for reading without blocking on a FIFO.
//! - [`uri`]: `file://` URIs escaped as the desktop escapes them.
//! - [`links`]: addresses and paths found in plain text, and the files they name.
//! - [`process`]: bounded tool runs, and children started without waiting on them.
//! - `embed` (its feature): the static embedding model of a search by meaning, read in process.
//! - `packs` (its feature): model packs found, verified, removed and, with `http`, fetched.

// Tests run from a console: no console window to keep away.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod about;
pub mod access;
#[cfg(test)]
mod any_input;
pub mod ark;
pub mod askpass;
pub mod bat;
#[cfg(target_os = "linux")]
pub mod bus;
pub mod calendar;
mod carried;
pub mod channel;
pub mod chooser;
pub mod desktop;
#[cfg(target_os = "linux")]
mod desktop_colors;
#[cfg(target_os = "linux")]
mod desktop_settings;
pub mod desktop_style;
// What Windows says of removing a drive a folder watch is on (ADR-149,
// 16): what it decides is compiled and tested everywhere, its window is
// Windows' alone.
#[cfg_attr(not(windows), allow(dead_code))]
mod devices;
pub mod diagram;
#[cfg(target_os = "linux")]
pub mod display;
pub mod document;
#[cfg(feature = "embed")]
pub mod embed;
#[cfg(any(target_os = "macos", windows, test))]
pub mod encrypted_volumes;
pub mod exec;
pub mod exif;
pub mod facts;
pub mod file;
pub mod file_manager;
pub mod file_reference;
pub mod filesystem;
#[cfg(any(target_os = "macos", test))]
mod finder_favorites;
pub mod finder_tags;
pub mod folder_names;
pub mod fonts;
pub mod git;
pub mod grammars;
#[cfg(target_os = "linux")]
mod gtk_theme;
pub mod handover;
pub mod heif;
pub mod highlight;
#[cfg(feature = "http")]
pub mod http;
#[cfg(target_os = "linux")]
mod icon_theme;
pub mod icons;
pub mod idle;
mod jxl;
#[cfg(target_os = "linux")]
mod kde_scheme;
pub mod keyfile;
mod line_channel;
pub mod links;
pub mod locale;
pub mod machine;
pub mod magick;
pub mod math;
pub mod media;
pub mod media_job;
pub mod mime;
pub mod model;
pub mod mp4;
pub mod network;
#[cfg(target_os = "linux")]
mod omarchy;
pub mod open;
pub mod os_release;
pub mod package;
pub mod packaged;
#[cfg(feature = "packs")]
pub mod packs;
pub mod pandoc;
pub mod picture;
pub mod places;
mod png_rows;
#[cfg(target_os = "linux")]
pub mod portals;
pub mod preview;
pub mod print;
pub mod print_job;
pub mod process;
pub mod program;
#[cfg(target_os = "linux")]
mod qt_palette;
#[cfg(windows)]
mod quick_access;
pub mod raw;
pub mod recent;
pub mod rendering;
pub mod sandbox;
pub mod service_entry;
pub mod shell_environment;
#[cfg(any(windows, test))]
mod shell_link;
pub mod shrink_job;
mod system_fonts;
pub mod system_icons;
#[cfg(any(windows, target_os = "macos", test))]
pub mod system_index;
pub mod system_thumbs;
// Which terminal a free desktop's user chose (#60).
#[cfg(target_os = "linux")]
mod terminals;
pub mod thumb_providers;
pub mod thumbnails;
mod tiff_chunks;
pub mod trash;
pub mod tree_sitter;
pub mod uri;
pub mod users;
#[cfg(windows)]
pub mod windows;
pub use skwir_core::xdg;

pub mod inspection;
/// Every preview bound in one place (see `inspection::limits`).
pub use inspection::limits;

pub mod passphrases;
pub mod rich_preview;
pub mod secrets;
pub mod shares;
pub mod text_rows;

pub mod apps;
pub mod archive;
pub mod convert_job;
pub mod copy_work;
