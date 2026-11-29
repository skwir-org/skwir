//! A folder's `.directory` ([`FILE`]), as Dolphin keeps it: an INI file
//! whose `[Desktop Entry]` group names the folder's icon by `Icon=`, an
//! icon theme's name (`folder-cloud`) or a picture's path (ADR-156). No
//! freedesktop specification covers a folder's icon; KDE's file is the one
//! a folder carries with it (copied, synced, moved to another machine),
//! read without a daemon, and its other groups (Dolphin's view properties)
//! are another program's, kept as they are. This plugin alone reads and
//! writes it.

use std::path::{Path, PathBuf};

pub use skwir_core::folder_icon::FILE;

/// The most a `.directory` is read: Dolphin's hold a few lines.
pub const LIMIT: u64 = 64 * 1024;

/// The group that holds the icon.
const GROUP: &str = "[Desktop Entry]";

/// The icon `text`, a `.directory`'s, names: its `[Desktop Entry]` group's
/// `Icon`, or `Icon[$e]` (KDE's key whose value expands `$HOME` and `~`),
/// trimmed; `None` where it names none.
pub fn icon_in(text: &str) -> Option<String> {
    let mut in_group = false;
    let mut found = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_group = line == GROUP;
            continue;
        }
        if !in_group {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        let value = match key.trim() {
            "Icon" => value.to_owned(),
            "Icon[$e]" => expanded(value),
            _ => continue,
        };
        // The last one written wins, as KDE's reader has it.
        found = (!value.is_empty()).then_some(value);
    }
    found
}

/// `value` with a leading `~` or `$HOME` written as the home folder.
fn expanded(value: &str) -> String {
    let home = skwir_core::os_path::home().map(PathBuf::into_os_string);
    let rest = value
        .strip_prefix("$HOME")
        .or_else(|| value.strip_prefix('~'));
    match (home, rest) {
        (Some(home), Some(rest)) if rest.is_empty() || rest.starts_with('/') => {
            format!("{}{rest}", home.to_string_lossy())
        }
        _ => value.to_owned(),
    }
}

/// Whether a line is the key that names the icon.
fn is_icon_key(line: &str) -> bool {
    line.split_once('=')
        .is_some_and(|(key, _)| matches!(key.trim(), "Icon" | "Icon[$e]"))
}

/// `text`, a `.directory`'s (empty for none), with its icon set to `icon`,
/// or taken away for `None`: the `[Desktop Entry]` group's `Icon` keys
/// replaced by one, the group made at the top where there was none, and
/// dropped where taking the icon away leaves it empty. Every other line is
/// kept as it was, and the lines end as the file's did (`\r\n` where its
/// first line does). What comes back empty (nothing but white space) is
/// a file no longer needed.
pub fn with_icon(text: &str, icon: Option<&str>) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut group_at: Option<usize> = None;
    let mut in_group = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_group = trimmed == GROUP;
            if in_group && group_at.is_none() {
                group_at = Some(out.len());
            }
        } else if in_group && is_icon_key(trimmed) {
            continue;
        }
        out.push(line);
    }
    let line = icon.map(|icon| format!("Icon={icon}"));
    let mut lines: Vec<String> = out.into_iter().map(str::to_owned).collect();
    match (group_at, line) {
        (Some(at), Some(line)) => lines.insert(at + 1, line),
        (None, Some(line)) => {
            let mut head = vec![GROUP.to_owned(), line];
            if lines.iter().any(|l| !l.trim().is_empty()) {
                head.push(String::new());
            }
            lines.splice(0..0, head);
        }
        (Some(at), None) => {
            // The group's lines after its header, up to the next group.
            let end = lines[at + 1..]
                .iter()
                .position(|l| l.trim().starts_with('['))
                .map_or(lines.len(), |n| at + 1 + n);
            if lines[at + 1..end].iter().all(|l| l.trim().is_empty()) {
                lines.drain(at..end);
            }
        }
        (None, None) => {}
    }
    if lines.iter().all(|l| l.trim().is_empty()) {
        return String::new();
    }
    let end = if text.split('\n').next().is_some_and(|l| l.ends_with('\r')) {
        "\r\n"
    } else {
        "\n"
    };
    let mut written = lines.join(end);
    written.push_str(end);
    written
}

/// The icon `folder`'s `.directory` names, read from the disk: `None`
/// where it has none, or none that could be read. Reads a file: call it
/// from a worker.
pub fn read(folder: &Path) -> Option<String> {
    let text = skwir_core::fs::file::read_regular_text(&folder.join(FILE), LIMIT).ok()?;
    icon_in(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_dolphins_icon() {
        let text = "[Desktop Entry]\nIcon=folder-cloud\n\n[Dolphin]\nViewMode=1\n";
        assert_eq!(icon_in(text).as_deref(), Some("folder-cloud"));
        assert_eq!(icon_in("[Dolphin]\nIcon=no\n"), None, "another group's");
        assert_eq!(icon_in("[Desktop Entry]\nIcon=\n"), None, "empty");
        assert_eq!(
            icon_in("[Desktop Entry]\nIcon = /a b/c.svg \nIcon=folder-git\n").as_deref(),
            Some("folder-git"),
            "spaces kept inside, the last one wins"
        );
    }

    #[test]
    fn sets_the_icon_and_keeps_the_rest() {
        let dolphin = "[Dolphin]\nViewMode=1\n";
        let set = with_icon(dolphin, Some("folder-cloud"));
        assert_eq!(
            set,
            "[Desktop Entry]\nIcon=folder-cloud\n\n[Dolphin]\nViewMode=1\n"
        );
        assert_eq!(icon_in(&set).as_deref(), Some("folder-cloud"));
        let changed = with_icon(&set, Some("folder-git"));
        assert_eq!(icon_in(&changed).as_deref(), Some("folder-git"));
        assert_eq!(changed.matches("Icon=").count(), 1);
        // Taken away, what Dolphin wrote is all that is left.
        assert_eq!(with_icon(&changed, None).trim(), dolphin.trim());
    }

    #[test]
    fn a_file_of_the_icon_alone_comes_back_empty() {
        let made = with_icon("", Some("folder-music"));
        assert_eq!(made, "[Desktop Entry]\nIcon=folder-music\n");
        assert_eq!(with_icon(&made, None), "");
        assert_eq!(with_icon("", None), "");
    }

    #[test]
    fn keeps_windows_line_ends() {
        let text = "[Dolphin]\r\nViewMode=1\r\n";
        let set = with_icon(text, Some("folder-cloud"));
        assert_eq!(
            set,
            "[Desktop Entry]\r\nIcon=folder-cloud\r\n\r\n[Dolphin]\r\nViewMode=1\r\n"
        );
        assert_eq!(with_icon(&set, None), text);
    }

    #[test]
    fn keeps_the_groups_other_keys() {
        let text = "[Desktop Entry]\nIcon[$e]=~/i.svg\nName=x\n";
        let set = with_icon(text, Some("folder-red"));
        assert_eq!(set, "[Desktop Entry]\nIcon=folder-red\nName=x\n");
        assert_eq!(with_icon(&set, None), "[Desktop Entry]\nName=x\n");
    }
}
