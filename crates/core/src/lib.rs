//! skwir core.
//!
//! Only what two plugins must agree on lives here:
//!
//! - [`entry`]: entries with stable identity and provenance-tagged metadata.
//! - [`location`]: locations, the `LocationProvider` trait, and streaming listings.
//! - [`fs`]: the built-in path provider (getdents streaming, lazy stat, watching).
//! - [`metadata`]: providers that fill entry fields during hydration;
//!   [`notes`]: a file's tags, rating and comment, and the stores that keep them.
//! - [`command`]: commands as data, the registry, and dispatch.
//! - [`op`]: operations with inverses, plans, the executor, and the undo journal.
//! - [`registry`]: views, panels, places, menus, keymap, settings schema;
//!   [`keymap`]: the user's key bindings, the keymap's last layer.
//! - [`plugin`]: the plugin lifecycle with runtime toggles.
//! - [`scheduler`]: the priority work queue with cancellation.
//! - [`cache`] and [`settings`]: the throwaway cache and namespaced settings.
//! - [`terminal`]: the screen a terminal shows and what it is sent (ADR-019).
//! - [`thumbs`]: the thumbnail service: providers, LRU of decoded images, viewport priority.
//! - [`workspace`]: panes, selection, focus; [`tabs`]: the tabs that group panes.
//! - [`system`]: the system's name, and what is not written for it yet (ADR-035);
//!   [`folders`]: skwir's own folders, where each system keeps them.
//! - [`collate`] and [`lru`]: the natural name order and the byte-budgeted LRU every cache shares.
//! - [`app`]: the object that ties them together and hosts the built-in commands.
//!
//! The crate is toolkit-agnostic and has no async runtime: work runs on the
//! scheduler's threads and results flow through channels.

// Tests run from a console: no console window to keep away.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

// The `words!` macro names `::skwir_core::words`, which core is too.
extern crate self as skwir_core;

/// A message of the crate it is written in, in English beside its id
/// (ADR-139, 2): see `words`.
pub use skwir_words_macros::words;

pub mod app;
pub mod cache;
pub mod cancel;
pub mod collate;
pub mod command;
pub mod companions;
pub mod convert;
pub mod coverage;
pub mod direction;
pub mod document;
pub mod entry;
pub mod environment;
pub mod exclusions;
pub mod fields;
pub mod folder_icon;
pub mod folder_names;
pub mod folders;
pub mod form;
mod found_tree;
pub mod fs;
pub mod games;
pub mod geo;
pub mod glyphs;
pub mod grouping;
pub mod harvest;
pub mod hashing;
pub mod hints;
pub mod jsonl;
pub mod keymap;
pub mod locale;
pub mod location;
pub mod locked;
pub mod lru;
pub mod map_points;
pub mod media;
pub mod metadata;
pub mod name_match;
pub mod names;
pub mod notes;
pub mod op;
pub mod orders;
pub mod os_path;
pub mod package;
pub mod pending;
pub mod permissions;
pub mod playing;
pub mod plugin;
pub mod preview;
pub mod print;
pub mod reading_progress;
pub mod reference;
pub mod registry;
pub mod remembered;
pub mod remotes;
pub mod roots;
pub mod scheduler;
pub mod scripts;
pub mod sealed;
pub mod sealed_choice;
pub mod secrets;
pub mod segment;
pub mod settings;
pub mod shrink;
pub mod stand_ins;
pub mod suggest;
pub mod syntax;
pub mod system;
pub mod tabs;
pub mod tag_labels;
pub mod tally;
pub mod task;
pub mod terminal;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod thumbs;
pub mod tiles;
pub mod vcs;
mod volumes;
pub mod walks;
pub mod words;
pub mod workspace;
pub mod xdg;

pub use app::App;
pub use cancel::CancelToken;
pub use entry::{
    Entry, EntryId, EntryKind, FileId, LinkTarget, Metadata, Provenance, Typed, Value,
};
pub use location::{
    Crumb, Depths, EmptyState, Failure, Listing, ListingError, ListingEvent, Location,
    LocationProvider, OpenLocation, QuickFilters, SortKey, SortSpec, Toggle, Tool, ToolPane, Trail,
    Verb, Verbs,
};
pub use op::{Operation, Plan};

/// The application id, from the project's domain (skwir.org): the window's
/// `app_id` and X11 class, the desktop entry's name (`org.skwir.skwir.desktop`),
/// which the media controls name, and the metainfo's id. The packages'
/// files (`tools/package`) spell it too.
pub const APP_ID: &str = "org.skwir.skwir";

pub mod inspection;
