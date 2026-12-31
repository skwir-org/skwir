//! Nonblocking playback sessions and the private media-worker protocol.
//! One acknowledged pixel slot and one latest UI update bound frame memory.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlaybackStatus {
    #[default]
    Paused,
    Playing,
    Ended,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Playback {
    pub status: PlaybackStatus,
    pub position: f64,
    pub duration: Option<f64>,
    pub volume: f64,
    pub muted: bool,
    pub rate: f64,
    pub audio_tracks: Vec<String>,
    pub subtitle_tracks: Vec<String>,
    pub audio: i32,
    pub subtitle: i32,
    pub seekable: bool,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    /// Levels of `SPECTRUM_BANDS` logarithmic bands, low to high, each 0..=1.
    #[serde(default)]
    pub spectrum: Vec<f32>,
    /// What the stream says about itself beyond title, artist and album
    /// (track, year, genre, codec, bitrate, sample rate, channels), as label
    /// and value, for the panel's Properties. Bounded by the worker.
    #[serde(default)]
    pub details: Vec<(String, String)>,
    /// Determined from decoded streams, since container MIME types may be ambiguous.
    #[serde(default)]
    pub audio_only: bool,
}
impl Playback {
    pub fn playing(&self) -> bool {
        self.status == PlaybackStatus::Playing
    }
    pub fn ended(&self) -> bool {
        self.status == PlaybackStatus::Ended
    }
}
impl Default for Playback {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Paused,
            position: 0.,
            duration: None,
            volume: 1.,
            muted: false,
            rate: 1.,
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            audio: -1,
            subtitle: -1,
            seekable: false,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            spectrum: Vec::new(),
            details: Vec::new(),
            audio_only: false,
        }
    }
}

/// Bands of the spectrum a player shows, and of FFT bins it is folded from.
pub const SPECTRUM_BANDS: usize = 32;
pub const SPECTRUM_BINS: u32 = 512;
/// The span shown: below is rumble, above is air hardly anyone hears.
const LOWEST_HZ: f32 = 40.;
const HIGHEST_HZ: f32 = 16_000.;
/// The quietest level drawn, and how much music thins out per octave: a
/// spectrum falls towards the treble, and drawn flat the top half would
/// never move. The tilt is the usual one of analysers.
const FLOOR_DB: f32 = -60.;
const TILT_DB_PER_OCTAVE: f32 = 3.;

/// Fold an FFT's linear bins (dB, 0 Hz to `rate / 2`) into `SPECTRUM_BANDS`
/// logarithmic ones, each 0..=1. Music is heard in octaves: in linear bands
/// of 700 Hz nearly all of it sits in the first five and the rest stay dark.
/// A band takes the loudest bin it covers; below a bin's width, where a band
/// covers none, it reads between the two bins around it.
pub fn log_bands(bins_db: &[f32], rate: u32) -> Vec<f32> {
    if bins_db.is_empty() || rate == 0 {
        return vec![0.; SPECTRUM_BANDS];
    }
    let width = rate as f32 / 2. / bins_db.len() as f32;
    let top = HIGHEST_HZ.min(rate as f32 / 2.);
    let edge =
        |band: usize| LOWEST_HZ * (top / LOWEST_HZ).powf(band as f32 / SPECTRUM_BANDS as f32);
    let level = |bin: usize| {
        let db = bins_db[bin.min(bins_db.len() - 1)];
        if db.is_finite() { db } else { FLOOR_DB }
    };
    (0..SPECTRUM_BANDS)
        .map(|band| {
            let (from, to) = (edge(band), edge(band + 1));
            let (first, last) = ((from / width) as usize, (to / width) as usize);
            let db = if last > first {
                (first..last).map(level).fold(FLOOR_DB, f32::max)
            } else {
                // Narrower than a bin: between the centres of its neighbours.
                let at = (f32::midpoint(from, to) / width - 0.5).max(0.);
                let (below, share) = (at as usize, at.fract());
                level(below) * (1. - share) + level(below + 1) * share
            };
            if db <= FLOOR_DB {
                // Silence is silence: the tilt lifts what is there, not the floor.
                return 0.;
            }
            let tilt = TILT_DB_PER_OCTAVE * ((from * to).sqrt() / 1000.).log2();
            ((db + tilt - FLOOR_DB) / -FLOOR_DB).clamp(0., 1.)
        })
        .collect()
}

/// Loudness is heard roughly as the cube of amplitude: a volume control set
/// to half should sound half as loud, not four fifths. This is the amplitude
/// for a control at `position` (0..=1), the "cubic" scale of `GStreamer`.
pub fn amplitude(position: f64) -> f64 {
    position.clamp(0., 1.).powi(3)
}

/// Where a volume control stands for `amplitude`, as the sound server
/// gives it back (a stream's volume as the desktop restored it, or as its
/// mixer moved it): the inverse of [`amplitude`], past full counted full.
pub fn position(amplitude: f64) -> f64 {
    amplitude.clamp(0., 1.).cbrt()
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub enum Control {
    Play(bool),
    Seek(f64),
    /// Where the volume control stands, 0..=1: perceptual, see [`amplitude`].
    Volume(f64),
    Mute(bool),
    Rate(f64),
    Audio(i32),
    Subtitle(i32),
    /// Whether the player sends the frames it decodes: none while the
    /// window is not shown, where nothing would draw them (a film playing
    /// on another workspace). It decodes on, the sound and the position
    /// with it; shown again, the frame of now comes.
    Frames(bool),
}
/// How fast a track may play, 1 as recorded: what the player offers and
/// what MPRIS says it can.
pub const RATES: std::ops::RangeInclusive<f64> = 0.25..=3.;

impl Control {
    pub fn valid(&self) -> bool {
        match self {
            Self::Seek(v) => v.is_finite() && *v >= 0.,
            Self::Volume(v) => v.is_finite() && (0. ..=1.).contains(v),
            Self::Rate(v) => v.is_finite() && RATES.contains(v),
            Self::Audio(v) => *v >= 0,
            Self::Subtitle(v) => *v >= -1,
            Self::Play(_) | Self::Mute(_) | Self::Frames(_) => true,
        }
    }
}

pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// How its bytes lie: BGRA, or the decoder's planes where the window
    /// converts them (ADR-180); ready to draw, never converted on the
    /// window's thread.
    pub layout: Layout,
    pub bytes: Vec<u8>,
}

/// What the window a film is shown in draws its frames from (ADR-180):
/// BGRA always, the decoder's planes (NV12) where its renderer converts
/// them to RGB.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Accepts {
    pub planar: bool,
}

/// How a frame's bytes lie (ADR-180).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// Packed BGRA, four bytes a pixel, rows without padding.
    #[default]
    Bgra,
    /// NV12 as the decoder made it: the luma, a byte a pixel, then the
    /// chroma at half the width and half the height (rounded up), its blue
    /// and red samples interleaved; rows without padding.
    Nv12 {
        matrix: Matrix,
        /// Samples span 0 to 255, not 16 to 235 (240 for the chroma).
        full_range: bool,
    },
}

/// The matrix a frame in planes is converted to RGB with, as its stream
/// says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Matrix {
    Bt601,
    #[default]
    Bt709,
    Bt2020,
}
#[derive(Default)]
pub struct Update {
    pub state: Option<Playback>,
    pub frame: Option<Frame>,
    /// The session moved on to the file queued with `play_next`.
    pub advanced: Option<std::path::PathBuf>,
    /// A control the player could not carry out (for example seeking a
    /// non-seekable stream), said where it is shown. Transient: the session
    /// stays usable and a `state` with the same generation restores the
    /// actual playback state.
    pub notice: Option<crate::words::Words>,
    /// Fatal: the session has ended and its controls must be withdrawn.
    /// Why, said where it is shown.
    pub error: Option<crate::words::Words>,
    /// The session let go of its file for a plan that takes it away
    /// (`fs::kept_open`, ADR-136), and has ended: the plan's end, told to
    /// its observers by this id, says where the file went.
    pub taken: Option<crate::op::PlanId>,
}
impl Update {
    pub fn is_empty(&self) -> bool {
        self.state.is_none()
            && self.frame.is_none()
            && self.advanced.is_none()
            && self.notice.is_none()
            && self.error.is_none()
            && self.taken.is_none()
    }
}
pub trait MediaSession: Send + Sync {
    /// Enqueue only; never wait for a decoder or pipe on the UI thread.
    fn control(&self, command: Control) -> anyhow::Result<()>;
    /// The file to go on with when this one ends, without a gap: the engine
    /// pre-rolls it and switches at the sample boundary. `None` forgets it.
    /// A session that cannot do this says so; the caller then opens the next
    /// track itself when the end is reported.
    fn play_next(&self, _path: Option<std::path::PathBuf>) -> anyhow::Result<()> {
        anyhow::bail!("this session plays one file")
    }
    /// Take the latest update, discarding intermediate frames on the producer.
    fn take_update(&self) -> Update;
    /// A frame's buffer (`Frame::bytes`) the window no longer draws, for the
    /// next frame to be read into: a session that reads frames keeps a few,
    /// one that does not lets it go.
    fn recycle(&self, _bytes: Vec<u8>) {}
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    Control {
        generation: u64,
        command: Control,
    },
    /// See `MediaSession::play_next`.
    Next {
        path: Option<std::path::PathBuf>,
    },
    Consumed,
}
#[derive(Debug, Serialize, Deserialize)]
pub enum Reply {
    Ready,
    State {
        generation: u64,
        playback: Playback,
    },
    Frame {
        generation: u64,
        width: u32,
        height: u32,
        /// How its bytes lie in the slot; BGRA from a worker that does not
        /// say.
        #[serde(default)]
        layout: Layout,
        /// Stream time and pipeline position at delivery, for clock-lateness checks.
        seconds: Option<f64>,
        clock: Option<f64>,
        dropped: Option<u64>,
    },
    /// A control failed; playback continues and a `State` follows.
    Rejected {
        generation: u64,
        message: String,
    },
    /// The queued file was handed over, its stream about to follow the
    /// one playing: open from now on, beside it (ADR-136).
    Handing {
        path: std::path::PathBuf,
    },
    /// The queued file has taken over; the state that follows is its.
    Advanced {
        path: std::path::PathBuf,
    },
    /// The runtime is missing. Fatal after `Ready`.
    Unavailable(String),
    /// `GStreamer` lacks a plugin to play the file: what, as it describes
    /// each. Fatal: an `Error` follows.
    Missing {
        what: Vec<String>,
        /// The `GStreamer` is the one a package carries beside the helper
        /// (Windows, macOS, the `AppImage`, the tarball), to which the user
        /// adds nothing; false from a helper that does not say.
        #[serde(default)]
        carried: bool,
    },
    /// Fatal: the worker is exiting.
    Error(String),
}
pub const MAX_SIDE: u32 = 1920;
pub const MAX_MESSAGE: usize = 64 * 1024;
/// The slot a frame is written into, as large as the largest frame
/// (`frame_bytes` of `MAX_SIDE` in BGRA). Named as before a frame could be
/// in planes: a helper of another build finds it, and films play on while
/// a package is updated.
pub const PIXELS_FILE: &str = "video.bgra";
/// The worker is given what the window draws (`Accepts`): set to `1`, it
/// hands over the decoder's planes (ADR-180).
pub const PLANAR_VARIABLE: &str = "SKWIR_MEDIA_PLANAR";
pub fn frame_bytes(width: u32, height: u32, layout: Layout) -> anyhow::Result<usize> {
    anyhow::ensure!(
        width > 0 && height > 0 && width <= MAX_SIDE && height <= MAX_SIDE,
        "invalid video frame dimensions"
    );
    let (width, height) = (width as usize, height as usize);
    Ok(match layout {
        Layout::Bgra => width * height * 4,
        Layout::Nv12 { .. } => width * height + width.div_ceil(2) * height.div_ceil(2) * 2,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A helper of the build before 0.12 plays: it finds the slot by its
    /// name, and its frames, which say no layout, are BGRA.
    #[test]
    fn a_worker_of_the_build_before_is_understood() {
        assert_eq!(PIXELS_FILE, "video.bgra");
        let mut frame = serde_json::to_value(Reply::Frame {
            generation: 1,
            width: 4,
            height: 2,
            layout: Layout::Nv12 {
                matrix: Matrix::Bt601,
                full_range: false,
            },
            seconds: Some(0.5),
            clock: None,
            dropped: None,
        })
        .unwrap();
        frame["Frame"].as_object_mut().unwrap().remove("layout");
        assert!(matches!(
            serde_json::from_value(frame).unwrap(),
            Reply::Frame {
                layout: Layout::Bgra,
                width: 4,
                ..
            }
        ));
    }

    /// A spectrum that is silent except for one tone.
    fn tone(hz: f32, rate: u32) -> Vec<f32> {
        let mut bins = vec![-80.; SPECTRUM_BINS as usize];
        let width = rate as f32 / 2. / bins.len() as f32;
        bins[(hz / width) as usize] = -6.;
        bins
    }

    fn loudest(bands: &[f32]) -> usize {
        (0..bands.len())
            .max_by(|a, b| bands[*a].total_cmp(&bands[*b]))
            .unwrap()
    }

    #[test]
    fn music_spreads_over_the_ring_instead_of_its_first_bands() {
        let rate = 44_100;
        // Octaves are evenly spaced: 110, 440, 1760 and 7040 Hz land a quarter
        // of the ring apart, where linear bands would put three in band 0..2.
        let bands: Vec<usize> = [110., 440., 1760., 7040.]
            .into_iter()
            .map(|hz| loudest(&log_bands(&tone(hz, rate), rate)))
            .collect();
        assert!(
            bands.windows(2).all(|pair| pair[1] > pair[0] + 5),
            "{bands:?}"
        );
        assert!(bands[0] >= 3 && bands[3] <= 29, "{bands:?}");
        // A bass note between two bins still shows, in a band narrower than a bin.
        let bass = log_bands(&tone(60., rate), rate);
        assert!(bass[..6].iter().any(|level| *level > 0.5), "{bass:?}");
        // Silence, garbage and nothing at all are all a still ring.
        assert!(
            log_bands(&vec![-90.; 512], rate)
                .iter()
                .all(|level| *level == 0.)
        );
        assert!(
            log_bands(&[f32::NAN; 512], rate)
                .iter()
                .all(|level| *level == 0.)
        );
        assert_eq!(log_bands(&[], rate).len(), SPECTRUM_BANDS);
    }

    #[test]
    fn half_the_control_sounds_like_half_the_volume() {
        assert!((amplitude(0.5) - 0.125).abs() < 1e-12);
        assert!((amplitude(1.) - 1.).abs() < 1e-12);
        assert!(amplitude(-3.) == 0. && (amplitude(7.) - 1.).abs() < 1e-12);
    }

    /// The control stands where the amplitude the server gives back puts
    /// it: the inverse of `amplitude`, an amplitude past full at full.
    #[test]
    fn a_volume_given_back_puts_the_control_where_it_was() {
        for position_set in [0., 0.25, 0.5, 0.8, 1.] {
            assert!((position(amplitude(position_set)) - position_set).abs() < 1e-12);
        }
        assert!((position(4.) - 1.).abs() < 1e-12, "past full");
        assert!(position(-1.).abs() < 1e-12, "below silence");
    }
}
