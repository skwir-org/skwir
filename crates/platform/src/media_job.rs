//! Sound and films converted by ffmpeg, where it is installed (Convert
//! To, ADR-179, 5): a stream the target holds as it is is copied (a film
//! in MKV put in MP4 loses nothing and takes seconds), any other encoded
//! once, at a quality kept for listening and watching. Run as the
//! previews run ffmpeg: isolated where the system isolates, and as the
//! desktop runs it on the same files otherwise.
use crate::process::{self, Follow, Progress};
use crate::sandbox::{self, Otherwise};
use crate::shrink_job::Copy;
use anyhow::{Context, Result, bail, ensure};
use parking_lot::Mutex;
use skwir_core::cancel::CancelToken;
use skwir_core::convert::{Format, Loss};
use skwir_core::words;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

/// How long ffmpeg may say nothing of how far it went, and take in all:
/// a long film encoded on a slow machine. It says nothing while it writes
/// an MP4's index at its start (`+faststart`), which rewrites the whole
/// copy: twenty gigabytes on a slow disk take minutes.
const STALL: Duration = Duration::from_mins(10);
const CEILING: Duration = Duration::from_hours(12);

/// How long ffmpeg and `ffprobe` may take to say what they are, or what a
/// file holds.
const ASKING: Duration = Duration::from_secs(30);

/// The installed ffmpeg, `ffprobe` beside it, and the encoders it has.
#[derive(Clone, Debug)]
pub struct Ffmpeg {
    path: PathBuf,
    probe: PathBuf,
    encoders: HashSet<String>,
}

fn known() -> &'static Mutex<HashMap<(PathBuf, SystemTime), HashSet<String>>> {
    static KNOWN: OnceLock<Mutex<HashMap<(PathBuf, SystemTime), HashSet<String>>>> =
        OnceLock::new();
    KNOWN.get_or_init(Mutex::default)
}

/// The encoders `ffmpeg -encoders` lists: a line ` A....D name  words`.
fn encoders_of(listed: &str) -> HashSet<String> {
    listed
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let flags = words.next()?;
            let name = words.next()?;
            // Its legend's lines (` V..... = Video`) name none.
            let named = name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
            (flags.len() == 6 && flags.starts_with(['A', 'V', 'S']) && named)
                .then(|| name.to_owned())
        })
        .collect()
}

impl Ffmpeg {
    /// ffmpeg and `ffprobe`, where both are installed, and the encoders it
    /// has, asked once a program: call from a worker.
    pub fn find() -> Option<Ffmpeg> {
        let path = process::required("ffmpeg").ok()?;
        let probe = process::required("ffprobe").ok()?;
        let modified = path.metadata().ok()?.modified().ok()?;
        let key = (path.clone(), modified);
        let kept = known().lock().get(&key).cloned();
        let encoders = if let Some(encoders) = kept {
            encoders
        } else {
            let listed = process::run(
                process::command(&path).args(["-hide_banner", "-encoders"]),
                &CancelToken::new(),
                ASKING,
            )
            .ok()?;
            let encoders = encoders_of(&String::from_utf8_lossy(&listed));
            known().lock().insert(key, encoders.clone());
            encoders
        };
        Some(Ffmpeg {
            path,
            probe,
            encoders,
        })
    }

    /// Whether it writes `to`, its encoders there.
    pub fn writes(&self, to: Format) -> bool {
        let has = |name: &str| self.encoders.contains(name);
        match to {
            Format::Mp3 => has("libmp3lame"),
            Format::Opus => has("libopus"),
            Format::Flac => has("flac"),
            Format::Wav => has("pcm_s16le") && has("pcm_s24le"),
            Format::M4a => has("aac"),
            Format::Mp4 => has("libx264") && has("aac"),
            Format::Webm => has("libvpx-vp9") && has("libopus"),
            _ => false,
        }
    }
}

/// What a sound or a film holds, as `ffprobe` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Streams {
    /// Its length, in microseconds, where it says one.
    pub length: Option<u64>,
    /// Its sound tracks' codecs, in order.
    pub sound: Vec<String>,
    /// Its picture's codec: a film's first, never a cover.
    pub picture: Option<String>,
    /// Whether it has a cover picture.
    pub cover: bool,
    /// How many subtitle tracks it has.
    pub subtitles: usize,
    /// The most bits a sample of its first sound track holds, where said.
    pub bits: u32,
}

/// `Streams` read from `ffprobe`'s JSON.
fn streams_of(said: &serde_json::Value) -> Streams {
    let mut streams = Streams {
        length: said["format"]["duration"]
            .as_str()
            .and_then(|seconds| seconds.parse::<f64>().ok())
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map(|seconds| {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a length positive and finite, in microseconds"
                )]
                let length = (seconds * 1e6) as u64;
                length
            }),
        ..Streams::default()
    };
    for stream in said["streams"].as_array().into_iter().flatten() {
        let codec = stream["codec_name"].as_str().unwrap_or_default().to_owned();
        let cover = stream["disposition"]["attached_pic"].as_u64() == Some(1);
        match stream["codec_type"].as_str() {
            Some("audio") => {
                if streams.sound.is_empty() {
                    streams.bits = stream["bits_per_raw_sample"]
                        .as_str()
                        .and_then(|bits| bits.parse().ok())
                        .unwrap_or(0);
                }
                streams.sound.push(codec);
            }
            Some("video") if cover => streams.cover = true,
            Some("video") if streams.picture.is_none() => streams.picture = Some(codec),
            Some("subtitle") => streams.subtitles += 1,
            _ => {}
        }
    }
    streams
}

/// What the file `input` holds, read by `ffprobe` in `work`.
///
/// # Errors
/// Where `ffprobe` cannot read it.
pub fn probe(ffmpeg: &Ffmpeg, input: &Path, work: &Path, cancel: &CancelToken) -> Result<Streams> {
    let mut run = sandbox::untrusted(&ffmpeg.probe, input, work, Otherwise::Run)?;
    run.command
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_type,codec_name,bits_per_raw_sample:stream_disposition=attached_pic",
            "-of",
            "json",
        ])
        .arg(&run.input);
    let said = process::run(&mut run.command, cancel, ASKING)?;
    let said: serde_json::Value = serde_json::from_slice(&said).context(words!(
        convert_media_unread = "ffmpeg could not read it",
        note = "Why a sound or a film was not converted: ffmpeg's tool that reads what it holds did not."
    ))?;
    Ok(streams_of(&said))
}

/// The arguments that make `to` of what `streams` holds, and what it
/// cannot keep.
fn arguments(streams: &Streams, to: Format) -> Result<(Vec<String>, Vec<Loss>)> {
    let mut args: Vec<&str> = Vec::new();
    let mut losses = Vec::new();
    ensure!(
        !streams.sound.is_empty() || to.is_film_target(),
        words!(
            convert_no_sound = "It has no sound",
            note = "Why a film was not converted to a sound format: it has no sound track."
        )
    );
    let copies = |codec: &Option<String>, these: &[&str]| {
        codec.as_deref().is_some_and(|codec| these.contains(&codec))
    };
    if to.is_sound_target() {
        // The first sound track alone; a song's cover where the format
        // keeps one, copied as it is.
        args.extend(["-map", "0:a:0", "-sn", "-dn"]);
        if streams.sound.len() > 1 {
            losses.push(Loss::Tracks);
        }
        let keeps_cover = matches!(to, Format::Mp3 | Format::Flac | Format::M4a);
        if streams.cover && streams.picture.is_none() {
            if keeps_cover {
                args.extend([
                    "-map",
                    "0:v:0",
                    "-c:v",
                    "copy",
                    "-disposition:v:0",
                    "attached_pic",
                ]);
            } else {
                losses.push(Loss::Cover);
            }
        }
        let first = streams.sound.first().map(String::as_str);
        let codec: &[&str] = match to {
            Format::Mp3 if first == Some("mp3") => &["-c:a", "copy"],
            Format::Mp3 => &["-c:a", "libmp3lame", "-q:a", "2"],
            Format::Opus if first == Some("opus") => &["-c:a", "copy"],
            Format::Opus => &["-c:a", "libopus", "-b:a", "160k"],
            Format::Flac => &["-c:a", "flac"],
            Format::Wav if streams.bits > 16 => &["-c:a", "pcm_s24le"],
            Format::Wav => &["-c:a", "pcm_s16le"],
            Format::M4a if first.is_some_and(|c| matches!(c, "aac" | "alac")) => &["-c:a", "copy"],
            Format::M4a => &["-c:a", "aac", "-b:a", "256k"],
            _ => bail!("ffmpeg does not write {} here.", to.name()),
        };
        args.extend(codec);
    } else {
        // Its picture and every sound track; a stream the format holds as
        // it is copied, any other encoded.
        args.extend(["-map", "0:v:0", "-map", "0:a?", "-dn"]);
        if streams.subtitles > 0 {
            losses.push(Loss::Subtitles);
        }
        args.push("-sn");
        let sounds = |these: &[&str]| streams.sound.iter().all(|c| these.contains(&c.as_str()));
        match to {
            Format::Mp4 => {
                if copies(&streams.picture, &["h264", "av1"]) {
                    args.extend(["-c:v", "copy"]);
                } else if copies(&streams.picture, &["hevc"]) {
                    args.extend(["-c:v", "copy", "-tag:v", "hvc1"]);
                } else {
                    args.extend(["-c:v", "libx264", "-crf", "20", "-preset", "medium"]);
                    // 4:2:0 needs even sides: a screen's recording of odd
                    // width loses its last column rather than fail.
                    args.extend(["-vf", "crop=trunc(iw/2)*2:trunc(ih/2)*2"]);
                    args.extend(["-pix_fmt", "yuv420p"]);
                }
                if sounds(&["aac", "mp3", "alac", "ac3", "eac3"]) {
                    args.extend(["-c:a", "copy"]);
                } else {
                    args.extend(["-c:a", "aac", "-b:a", "192k"]);
                }
            }
            Format::Webm => {
                if copies(&streams.picture, &["vp8", "vp9", "av1"]) {
                    args.extend(["-c:v", "copy"]);
                } else {
                    args.extend(["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0"]);
                    args.extend(["-row-mt", "1"]);
                }
                if sounds(&["opus", "vorbis"]) {
                    args.extend(["-c:a", "copy"]);
                } else {
                    args.extend(["-c:a", "libopus", "-b:a", "128k"]);
                }
            }
            _ => bail!("ffmpeg does not write {} here.", to.name()),
        }
    }
    if matches!(to, Format::Mp4 | Format::M4a) {
        // Playable while it downloads.
        args.extend(["-movflags", "+faststart"]);
    }
    Ok((args.into_iter().map(str::to_owned).collect(), losses))
}

/// What ffmpeg's `-progress` line says, all its standard output: how
/// far it went by `out_time_us=<microseconds>` of `length`; the line
/// ending each report (`progress=continue`, twice a second) says that it
/// goes, of no length (`Went(0, 0)`, which moves no bar), so a film whose
/// length is not known is not taken for stalled; nothing else.
fn progress_of(line: &[u8], length: Option<u64>) -> Progress {
    if line.starts_with(b"progress=") {
        return Progress::Went(0, 0);
    }
    let done = line
        .strip_prefix(b"out_time_us=")
        .and_then(|done| std::str::from_utf8(done).ok()?.trim().parse().ok());
    match (done, length) {
        (Some(done), Some(length)) => Progress::Went(done, length),
        _ => Progress::Nothing,
    }
}

/// A copy of the sound or film `input`, holding `streams`, as `to`, made
/// by `ffmpeg` in `work`, a folder the caller made and removes, followed
/// by `follow` as it goes: the copy, opened as what it is, never through
/// a link, and what it could not keep.
///
/// # Errors
/// Where ffmpeg fails, or wrote nothing.
pub fn by_ffmpeg(
    ffmpeg: &Ffmpeg,
    input: &Path,
    streams: &Streams,
    to: Format,
    work: &Path,
    cancel: &CancelToken,
    follow: &Follow<'_>,
) -> Result<(Copy, Vec<Loss>)> {
    let (args, losses) = arguments(streams, to)?;
    let name = format!("copy.{}", to.extension());
    let mut run = sandbox::untrusted(&ffmpeg.path, input, work, Otherwise::Run)?;
    run.command
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-nostats"])
        .args(["-progress", "pipe:1", "-y", "-i"])
        .arg(&run.input)
        .args(&args)
        .arg(run.work.join(&name));
    let length = streams.length;
    let finished =
        process::run_saying_progress(&mut run.command, cancel, STALL, CEILING, follow, &|line| {
            progress_of(line, length)
        })?;
    // What it left of a copy it could not end (a disk full, a stream the
    // format refuses) is no copy.
    if !finished.status.success() {
        let said = finished.stderr.lines().next().unwrap_or_default().trim();
        bail!(words!(
            convert_media_failed = "ffmpeg could not make the copy ({ $status }): { $said }",
            status = finished.status.to_string(),
            said = said,
            note = "Why a sound or a film was not converted: ffmpeg, which converts it, failed. status: how it ended, as the system says; said: the first line it wrote of why."
        ));
    }
    let path = work.join(name);
    let file = skwir_core::fs::file::open_regular_unfollowed(&path).context(words!(
        convert_media_none = "ffmpeg made no copy",
        note = "Why a sound or a film was not converted: ffmpeg, which converts it, wrote nothing."
    ))?;
    let size = file.metadata()?.len();
    ensure!(
        size > 0,
        words!(
            convert_media_empty = "ffmpeg made an empty copy",
            note = "Why a sound or a film was not converted: what ffmpeg wrote is empty."
        )
    );
    Ok((Copy { path, file, size }, losses))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_encoders_are_read_from_its_list() {
        let listed = "Encoders:\n V..... = Video\n ------\n V....D libx264              libx264 H.264\n A....D aac                  AAC (Advanced Audio Coding)\n";
        let encoders = encoders_of(listed);
        assert!(encoders.contains("libx264") && encoders.contains("aac"));
        assert!(!encoders.contains("="), "{encoders:?}");
    }

    fn streams(json: &str) -> Streams {
        streams_of(&serde_json::from_str(json).unwrap())
    }

    #[test]
    fn what_a_file_holds_is_read_from_ffprobe() {
        let song = streams(
            r#"{"streams":[{"codec_type":"audio","codec_name":"flac","bits_per_raw_sample":"24"},{"codec_type":"video","codec_name":"mjpeg","disposition":{"attached_pic":1}}],"format":{"duration":"2.500000"}}"#,
        );
        assert_eq!(song.length, Some(2_500_000));
        assert_eq!((song.sound.len(), song.bits, song.cover), (1, 24, true));
        assert_eq!(song.picture, None, "a cover is no film");
        let (args, losses) = arguments(&song, Format::Opus).unwrap();
        assert_eq!(losses, [Loss::Cover]);
        assert!(args.windows(2).any(|w| w == ["-c:a", "libopus"]));
        let (args, losses) = arguments(&song, Format::Wav).unwrap();
        assert_eq!(losses, [Loss::Cover], "a WAV keeps none");
        assert!(
            args.windows(2).any(|w| w == ["-c:a", "pcm_s24le"]),
            "its 24 bits"
        );
        let (args, _) = arguments(&song, Format::Mp3).unwrap();
        assert!(
            args.windows(2)
                .any(|w| w == ["-disposition:v:0", "attached_pic"])
        );
    }

    #[test]
    fn a_film_s_streams_are_copied_where_the_format_holds_them() {
        let film = streams(
            r#"{"streams":[{"codec_type":"video","codec_name":"h264"},{"codec_type":"audio","codec_name":"aac"},{"codec_type":"audio","codec_name":"ac3"},{"codec_type":"subtitle","codec_name":"subrip"}],"format":{"duration":"60"}}"#,
        );
        let (args, losses) = arguments(&film, Format::Mp4).unwrap();
        assert_eq!(losses, [Loss::Subtitles]);
        assert!(args.windows(2).any(|w| w == ["-c:v", "copy"]));
        assert!(args.windows(2).any(|w| w == ["-c:a", "copy"]));
        let (args, _) = arguments(&film, Format::Webm).unwrap();
        assert!(args.windows(2).any(|w| w == ["-c:v", "libvpx-vp9"]));
        assert!(args.windows(2).any(|w| w == ["-c:a", "libopus"]));
        let (_, losses) = arguments(&film, Format::Mp3).unwrap();
        assert_eq!(losses, [Loss::Tracks], "its first sound track alone");
        let silent = streams(r#"{"streams":[{"codec_type":"video","codec_name":"vp9"}]}"#);
        assert!(arguments(&silent, Format::Mp3).is_err());
        assert!(arguments(&silent, Format::Webm).is_ok());
    }

    #[test]
    fn its_progress_is_its_time_of_the_length() {
        assert_eq!(
            progress_of(b"out_time_us=1500000", Some(3_000_000)),
            Progress::Went(1_500_000, 3_000_000)
        );
        assert_eq!(progress_of(b"out_time_us=N/A", Some(3)), Progress::Nothing);
        assert_eq!(
            progress_of(b"frame=12", Some(3)),
            Progress::Nothing,
            "never kept"
        );
        assert_eq!(progress_of(b"out_time_us=1", None), Progress::Nothing);
        // Its report's end says it goes, length known or not.
        assert_eq!(
            progress_of(b"progress=continue", None),
            Progress::Went(0, 0)
        );
        assert_eq!(progress_of(b"progress=end", Some(3)), Progress::Went(0, 0));
    }
}
