//! The file in which a folder keeps its own icon, as Dolphin keeps it
//! (ADR-156): the folder's `.directory`, an INI file whose `[Desktop
//! Entry]` group names the icon by `Icon=`. Its name is all two owners
//! share: the folder-icons plugin, which alone reads and writes it (its
//! icon answered through `App::fields` for `entry::keys::ICON`), and what
//! follows a folder's changes to ask again (the places, for the folders
//! the sidebar lists).

/// The file in a folder that names its icon.
pub const FILE: &str = ".directory";
