//! Playlists (M3U, PLS, XSPF, CUE) as a list of tracks. A track that is a
//! file on this machine opens in the panel as what it is, the player, and the
//! player's Previous and Next then walk the playlist. A playlist is read, not
//! obeyed: nothing is fetched, and a remote entry is only named.
mod parse;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use parse::Track;
use skwir_core::{
    App, CancelToken,
    inspection::{InspectRequest, Inspection, InspectionKind, Row},
    plugin::Plugin,
    preview::{Held, Member, PreviewProvider, PreviewRequest},
    words,
};
use skwir_platform::inspection::{self, limits, limits::Bounds};
use skwir_platform::preview::{self, PlaylistFormat};

pub struct PreviewPlugin;
impl Plugin for PreviewPlugin {
    fn id(&self) -> &'static str {
        "playlists"
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(playlists_plugin_title = "Playlists")
    }
    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            playlists_plugin_description = "List the tracks of M3U, PLS, XSPF and CUE files, and play the ones that are on this machine. Remote entries are named, never fetched"
        )
    }
    fn for_viewer(&self) -> bool {
        true
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Media)
    }
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read])
    }
    fn register(&self, app: &App) {
        app.previews.register(self.id(), Arc::new(Provider));
    }
}

/// Where a playlist's entry leads.
#[derive(Debug, PartialEq)]
enum Place {
    Local(PathBuf),
    Remote,
}

/// A location as playlists write them: a path next to the playlist, an
/// absolute one, a `file:` URL, sometimes with a Windows player's backslashes.
/// A `file:` URL naming another machine (`file://server/share/a.mp3`), or
/// anything with another scheme, is somewhere else. XSPF writes every
/// location as a URI, so a relative one there is escaped as a URI too.
fn place(base: &Path, location: &str, uri: bool) -> Place {
    let location = location.trim();
    if location.starts_with("file://") {
        return skwir_platform::uri::path_of(location).map_or(Place::Remote, Place::Local);
    }
    let scheme = location.split_once("://").is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+')
    });
    if scheme {
        return Place::Remote;
    }
    let location = if uri {
        percent_encoding::percent_decode_str(location)
            .decode_utf8_lossy()
            .into_owned()
    } else {
        location.replace('\\', "/")
    };
    // A share on another machine (`\\server\share\a.mp3`) is somewhere
    // else, as its `file:` URL is: on Windows, looking at it opens a
    // connection there, the user's credentials offered. One on the server
    // the playlist itself is on is beside it.
    if let Some(server) = server_of(&location)
        && server_of(&base.to_string_lossy().replace('\\', "/"))
            .is_none_or(|here| !here.eq_ignore_ascii_case(server))
    {
        return Place::Remote;
    }
    Place::Local(base.join(location))
}

/// The machine a network path names (`//server/share/…`), if it is one.
fn server_of(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("//")?;
    rest.split('/').next().filter(|server| !server.is_empty())
}

/// The playlist's tracks, the first its bounds' `blocks` of them, whether
/// there were more, and the encoding the text was read in.
struct Playlist {
    tracks: Vec<Track>,
    more: bool,
    encoding: inspection::Encoding,
    /// Locations are URIs (XSPF).
    uri: bool,
}
/// The format of the playlist `req` names, if it is one this reads.
fn format_of(req: &PreviewRequest) -> Option<PlaylistFormat> {
    preview::playlist(&req.entry.path, req.mime.as_deref())
        .filter(|format| *format != PlaylistFormat::Asx)
}

fn tracks(
    held: &Arc<Held>,
    format: PlaylistFormat,
    bounds: Bounds,
    cancel: &CancelToken,
) -> anyhow::Result<Playlist> {
    let (source, encoding) = inspection::read_text(held, bounds, cancel)?;
    let mut tracks = match format {
        PlaylistFormat::Pls => parse::pls(&source),
        PlaylistFormat::Xspf => parse::xspf(&source)?,
        PlaylistFormat::Cue => parse::cue(&source),
        PlaylistFormat::M3u | PlaylistFormat::Asx => parse::m3u(&source),
    };
    let more = tracks.len() > bounds.blocks();
    tracks.truncate(bounds.blocks());
    Ok(Playlist {
        tracks,
        more,
        encoding,
        uri: format == PlaylistFormat::Xspf,
    })
}

fn length(seconds: f64) -> String {
    let total = seconds.round() as u64;
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, total / 60 % 60, total % 60)
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

struct Provider;
impl PreviewProvider for Provider {
    fn id(&self) -> &'static str {
        "playlists"
    }
    fn accepts(&self, req: &PreviewRequest) -> bool {
        format_of(req).is_some()
    }
    fn extract(
        &self,
        req: &PreviewRequest,
        _view: &InspectRequest,
        target: &str,
        _into: &Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Member>> {
        let Some(format) = format_of(req) else {
            return Ok(None);
        };
        let held = req.held()?;
        let base = held.path().parent().unwrap_or(Path::new("."));
        // The track as a row showed it, within whatever bounds it was
        // shown (Full preview's lists past the quick ones). Nothing is
        // written: the track is a file of its own.
        let list = tracks(&held, format, Bounds::WHOLE, cancel)?;
        let track = list
            .tracks
            .get(target.parse::<usize>()?)
            .ok_or_else(|| {
                anyhow::anyhow!(words!(
                    playlists_no_such_track = "No such track",
                    note = "An error: the track a row of a playlist's preview named is not in the playlist."
                ))
            })?;
        let Place::Local(file) = place(base, &track.location, list.uri) else {
            anyhow::bail!(words!(
                playlists_track_remote =
                    "This track is not on this machine; previews fetch nothing",
                note = "An error: a track of a playlist is somewhere else (a server, a stream), which the preview does not fetch."
            ))
        };
        anyhow::ensure!(
            file.is_file(),
            words!(
                playlists_track_missing = "{ $path } is missing",
                path = file.display().to_string(),
                note = "An error: the file a playlist names is not there. The path is the file's whole path."
            )
        );
        Ok(Some(Member {
            name: file.file_name().map_or_else(
                || track.location.clone(),
                |name| name.to_string_lossy().into_owned(),
            ),
            path: file,
            // The track is a file of its own; the playlist only names it.
            own_file: true,
        }))
    }
    fn inspect(
        &self,
        req: &PreviewRequest,
        view: &InspectRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Inspection>> {
        // The source is the shared code view (the worker's fallback).
        if view.source {
            return Ok(None);
        }
        let Some(format) = format_of(req) else {
            return Ok(None);
        };
        let held = req.held()?;
        let base = held.path().parent().unwrap_or(Path::new("."));
        let bounds = Bounds::of(view);
        let list = tracks(&held, format, bounds, cancel)?;
        let mut rows = Vec::with_capacity(list.tracks.len());
        let (mut total, mut missing, mut remote) = (0., 0, 0);
        // Said once, for every track they are said of.
        let elsewhere = words!(
            playlists_row_remote = "remote",
            note = "The last cell of a playlist's track that is somewhere else (a server, a stream), never fetched. In lower case."
        )
        .say();
        let gone = words!(
            playlists_row_missing = "missing",
            note = "The last cell of a playlist's track whose file is not there. In lower case."
        )
        .say();
        for (index, track) in list.tracks.iter().enumerate() {
            inspection::check(cancel)?;
            let place = place(base, &track.location, list.uri);
            let here = matches!(&place, Place::Local(file) if file.is_file());
            let note = match (&place, here) {
                (Place::Remote, _) => {
                    remote += 1;
                    elsewhere.clone()
                }
                (Place::Local(_), false) => {
                    missing += 1;
                    gone.clone()
                }
                (Place::Local(_), true) => String::new(),
            };
            let title = if track.title.is_empty() {
                Path::new(&track.location.replace('\\', "/"))
                    .file_stem()
                    .map_or_else(
                        || track.location.clone(),
                        |stem| stem.to_string_lossy().into_owned(),
                    )
            } else {
                track.title.clone()
            };
            total += track.seconds.unwrap_or(0.);
            rows.push(Row {
                cells: vec![
                    (index + 1).to_string(),
                    title.chars().take(limits::TABLE_CELL).collect(),
                    track.artist.chars().take(limits::TABLE_CELL).collect(),
                    track.seconds.map(length).unwrap_or_default(),
                    note,
                ],
                // Only what can be shown is a way in.
                target: here.then(|| index.to_string()),
                ..Row::default()
            });
        }
        let details = inspection::details([
            (
                words!(
                    playlists_detail_tracks = "Tracks",
                    note = "A label in the preview's Properties: how many tracks the playlist has."
                ),
                if list.more {
                    Some(
                        words!(
                            playlists_tracks_more = "{ $count ->
                               *[other] more than { $count }
                            }",
                            count = rows.len(),
                            note = "The value beside Tracks in the preview's Properties, for a playlist read only as far as its first tracks: more than that many."
                        )
                        .say(),
                    )
                } else {
                    inspection::count(rows.len())
                },
            ),
            (
                words!(
                    playlists_detail_length = "Total length",
                    note = "A label in the preview's Properties: how long the playlist's tracks play, together."
                ),
                (total > 0.).then(|| length(total)),
            ),
            (
                words!(
                    playlists_detail_missing = "Missing",
                    note = "A label in the preview's Properties: how many of the playlist's tracks are files that are not there."
                ),
                inspection::count(missing),
            ),
            (
                words!(
                    playlists_detail_remote = "Remote",
                    note = "A label in the preview's Properties: how many of the playlist's tracks are somewhere else (a server, a stream)."
                ),
                inspection::count(remote),
            ),
        ]);
        let notices = [
            list.encoding.notice(),
            list.more.then(|| {
                words!(
                    playlists_first_tracks = "{ $count ->
                        [1] Only the first track is shown · Source shows the rest
                       *[other] Only the first { $count } tracks are shown · Source shows the rest
                    }",
                    count = bounds.blocks(),
                    note = "A note under a playlist's preview that shows only its first tracks. Source is the preview's button that shows the file as text."
                )
            }),
            (remote > 0).then(|| {
                words!(
                    playlists_remote_named = "Remote entries are named, never fetched",
                    note = "A note under a playlist's preview: its tracks that are somewhere else (a server, a stream) are listed, not fetched."
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        Ok(Some(Inspection {
            kind: InspectionKind::Table,
            title: words!(
                playlists_title = "{ $count ->
                    [one] Playlist · { $count } track
                   *[other] Playlist · { $count } tracks
                }",
                count = rows.len(),
                note = "The title of a playlist's preview, with how many tracks it lists."
            ),
            columns: vec![
                words!(
                    playlists_column_number = "#",
                    note = "A column's header in a playlist's preview: the track's number in the playlist."
                ),
                words!(
                    playlists_column_title = "Title",
                    note = "A column's header in a playlist's preview: the track's title."
                ),
                words!(
                    playlists_column_artist = "Artist",
                    note = "A column's header in a playlist's preview: who performs the track."
                ),
                words!(
                    playlists_column_length = "Length",
                    note = "A column's header in a playlist's preview: how long the track plays."
                ),
                skwir_core::words::Words::default(),
            ],
            rows,
            details,
            source_available: true,
            notices,
            whole_available: list.more && bounds.cut(),
            ..Inspection::default()
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Unix's paths.
    #[cfg(unix)]
    #[test]
    fn a_location_is_a_file_here_or_somewhere_else() {
        let base = Path::new("/music/lists");
        let place = |base, location| place(base, location, false);
        assert_eq!(
            place(base, "a/b.mp3"),
            Place::Local("/music/lists/a/b.mp3".into())
        );
        assert_eq!(
            place(base, "..\\other\\c.flac"),
            Place::Local("/music/lists/../other/c.flac".into())
        );
        assert_eq!(place(base, "/abs/d.ogg"), Place::Local("/abs/d.ogg".into()));
        assert_eq!(
            place(base, "file:///music/it's%20a%20caf%C3%A9.mp3"),
            Place::Local("/music/it's a café.mp3".into())
        );
        assert_eq!(place(base, "https://example.invalid/stream"), Place::Remote);
        assert_eq!(place(base, "mms://example.invalid/x"), Place::Remote);
        // A drive letter is not a scheme worth fetching, and there is no `//`.
        assert!(matches!(place(base, "C:\\Music\\e.mp3"), Place::Local(_)));
        // A share on another machine is not a path on this one, however
        // it is written; on the playlist's own server, it is beside it.
        assert_eq!(place(base, "file://server/share/a.mp3"), Place::Remote);
        assert_eq!(place(base, "\\\\server\\share\\a.mp3"), Place::Remote);
        assert_eq!(place(base, "//server/share/a.mp3"), Place::Remote);
        assert!(matches!(
            place(Path::new("//Server/music"), "\\\\server\\share\\a.mp3"),
            Place::Local(_)
        ));
        assert_eq!(
            place(base, "file://localhost/abs/f.ogg"),
            Place::Local("/abs/f.ogg".into())
        );
        // XSPF locations are URIs, relative ones included; an M3U's are paths.
        assert_eq!(
            super::place(base, "sub/caf%C3%A9%20b.ogg", true),
            Place::Local("/music/lists/sub/caf\u{e9} b.ogg".into())
        );
        assert_eq!(
            place(base, "100%25 mix.mp3"),
            Place::Local("/music/lists/100%25 mix.mp3".into())
        );
    }

    /// Read from what the preview holds (ADR-101), for a path that leads
    /// nowhere.
    #[test]
    fn a_marked_legacy_or_long_playlist_is_read_whole_and_said() {
        let dir = tempfile::tempdir().unwrap();
        let read_as = |name: &str, bytes: &[u8], view: &InspectRequest| {
            let list = dir.path().join("gone").join(name);
            let request = PreviewRequest::holding(list, bytes, Some("audio/x-mpegurl"));
            Provider
                .inspect(&request, view, &CancelToken::new())
                .unwrap()
                .unwrap()
        };
        let read = |name: &str, bytes: &[u8]| read_as(name, bytes, &InspectRequest::default());
        // A byte order mark does not become a track named `#EXTM3U`.
        let data = read("marked.m3u8", "\u{feff}#EXTM3U\none.mp3\n".as_bytes());
        assert_eq!(data.rows.len(), 1);
        assert_eq!(data.rows[0].cells[1], "one");
        // Classic M3U is in the system code page.
        let data = read("legacy.m3u", b"#EXTINF:10,Caf\xe9 - Song\nx.mp3\n");
        assert_eq!(data.rows[0].cells[2], "Caf\u{e9}");
        let notice =
            |data: &Inspection| data.notice().map(|said| said.english()).unwrap_or_default();
        assert_eq!(notice(&data), "Read as Windows-1252");
        // A playlist longer than the bound shows its start and says so.
        let data = read("long.m3u", "a.mp3\n".repeat(limits::BLOCKS + 5).as_bytes());
        assert_eq!(data.rows.len(), limits::BLOCKS);
        assert!(
            notice(&data).starts_with("Only the first 2,000 tracks are shown"),
            "{}",
            notice(&data)
        );
        assert_eq!(data.details[0].value, "more than 2,000");
        assert!(data.whole_available, "Full preview shows the rest");
        let whole = InspectRequest {
            whole: true,
            ..InspectRequest::default()
        };
        let data = read_as(
            "long.m3u",
            "a.mp3\n".repeat(limits::BLOCKS + 5).as_bytes(),
            &whole,
        );
        assert_eq!(data.rows.len(), limits::BLOCKS + 5);
        assert!(!data.whole_available && data.notices.is_empty());
    }

    // Types from the free desktops' database (step E, ADR-035).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_playlist_lists_its_tracks_and_opens_only_what_is_here() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("music")).unwrap();
        std::fs::write(
            dir.path().join("music/it's a café.mp3"),
            b"not really audio",
        )
        .unwrap();
        // The playlist is what the preview holds (ADR-101), never read
        // from its path, where nothing is: its tracks are beside it.
        let request = PreviewRequest::holding(
            dir.path().join("mix.m3u8"),
            "#EXTM3U\n#EXTINF:75,Someone - A Song\nmusic/it's a café.mp3\ngone.mp3\nhttps://example.invalid/radio\n".as_bytes(),
            None,
        );
        let cancel = CancelToken::new();
        let data = Provider
            .inspect(&request, &InspectRequest::default(), &cancel)
            .unwrap()
            .unwrap();
        let cells: Vec<_> = data.rows.iter().map(|row| row.cells.join("|")).collect();
        assert_eq!(
            cells,
            [
                "1|A Song|Someone|1:15|",
                "2|gone|||missing",
                "3|radio|||remote"
            ]
        );
        let targets: Vec<_> = data.rows.iter().map(|row| row.target.as_deref()).collect();
        assert_eq!(targets, [Some("0"), None, None]);
        assert!(!data.notices.is_empty());

        let member = Provider
            .extract(
                &request,
                &InspectRequest::default(),
                "0",
                dir.path(),
                &cancel,
            )
            .unwrap()
            .unwrap();
        assert_eq!(member.name, "it's a café.mp3");
        assert!(member.own_file && member.path.ends_with("music/it's a café.mp3"));
        assert!(
            Provider
                .extract(
                    &request,
                    &InspectRequest::default(),
                    "1",
                    dir.path(),
                    &cancel
                )
                .is_err(),
            "missing"
        );
        assert!(
            Provider
                .extract(
                    &request,
                    &InspectRequest::default(),
                    "2",
                    dir.path(),
                    &cancel
                )
                .is_err(),
            "remote"
        );
    }
}
