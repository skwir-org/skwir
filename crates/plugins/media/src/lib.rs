//! Audio and video in the preview panel: one plugin, because both play in
//! the same player (the `GStreamer` worker, the panel's controls, the pin and
//! its dock), and its preferences are the player's, whatever plays.
//!
//! It registers two providers, one for audio (cover, spectrum, loudness)
//! and one for video (playback, or a still frame from `FFmpeg`), audio
//! covers as thumbnails where the desktop has no audio thumbnailer, and
//! declares every preference of the player. The shell reads the player's own
//! (`KEEP_PLAYING`, `AUTOPLAY`, `CONTINUE`); with the plugin off there is no
//! player, and nothing reads them.

use skwir_core::{
    App, command::Invocation, plugin::Plugin, registry::MenuItem, settings::SettingSpec, words,
    words::Words,
};
use skwir_platform::{
    media::ReplayGain,
    preview::{MediaPreviews, SharedTuning, VIDEO_PROVIDER},
};
use std::sync::Arc;

const ID: &str = "media";
pub const BACKEND: &str = "media.backend";
pub const REPLAY_GAIN: &str = "media.replay_gain";
pub const KEEP_PLAYING: &str = "media.keep_playing";
pub const AUTOPLAY: &str = "media.autoplay";
pub const CONTINUE: &str = "media.continue";

/// The audio provider's tuning, read when a track opens. A changed setting
/// is written here rather than re-registering the provider, which would
/// cancel every session it opened: the track playing, the one pinned.
#[derive(Default)]
pub struct PreviewPlugin {
    tuning: SharedTuning,
}

impl PreviewPlugin {
    fn read_tuning(&self, app: &App) {
        self.tuning.lock().replay_gain =
            ReplayGain::from_setting(&app.settings.get::<String>(REPLAY_GAIN).unwrap_or_default());
    }

    /// The video provider, with the engine the settings name.
    fn register_video(app: &App) {
        let backend = app
            .settings
            .get::<String>(BACKEND)
            .unwrap_or_else(|| "auto".into());
        app.previews.register(
            ID,
            Arc::new(MediaPreviews::new(app.cache.namespace(ID)).with_backend(backend)),
        );
    }
}

fn declare(app: &App) {
    app.settings.declare(
        SettingSpec::toggle(
            KEEP_PLAYING,
            words!(
                media_keep_playing = "Keep playing while you browse",
                note = "A setting's title: whether what plays goes on when another file is selected."
            ),
            (
                words!(
                    media_keep_playing_description = "What you play goes on when you select another file, in a player at the foot of the preview."
                ),
                words!(
                    media_keep_playing_description_more = "Off, it stops when the selection moves.",
                    note = "What a setting's description says after its first sentence, in its tooltip."
                ),
            ),
            true,
        )
        .page(skwir_core::settings::page::MEDIA)
        .section(skwir_core::settings::section::PLAYBACK)
        .essential(),
    );
    app.settings.declare(
        SettingSpec::toggle(
            AUTOPLAY,
            words!(
                media_autoplay = "Play on selection",
                note = "A setting's title: whether audio and video start as soon as they are selected."
            ),
            words!(
                media_autoplay_description = "Start audio and video files as soon as they are selected, instead of waiting for Play.",
                note = "Play is the player's button."
            ),
            false,
        )
        .page(skwir_core::settings::page::MEDIA)
        .section(skwir_core::settings::section::PLAYBACK)
        .essential(),
    );
    app.settings.declare(
        SettingSpec::choice_words(
            CONTINUE,
            words!(
                media_continue = "When a track ends",
                note = "A setting's title: what the player does once what it plays ends."
            ),
            words!(
                media_continue_description = "Stop, go on with the next file of the same kind in the folder (or the playlist), or with one of them at random.",
                note = "The setting's three choices: Stop, Play next, Shuffle."
            ),
            "off",
            vec![
                (
                    "off",
                    words!(
                        media_continue_stop = "Stop",
                        note = "A choice of the When a track ends setting: the player stops."
                    ),
                ),
                (
                    "next",
                    words!(
                        media_continue_next = "Play next",
                        note = "A choice of the When a track ends setting: the next file of the same kind plays."
                    ),
                ),
                (
                    "shuffle",
                    words!(
                        media_continue_shuffle = "Shuffle",
                        note = "A choice of the When a track ends setting: a file of the same kind, chosen at random, plays."
                    ),
                ),
            ],
        )
        .page(skwir_core::settings::page::MEDIA)
        .section(skwir_core::settings::section::PLAYBACK)
        .essential(),
    );
    app.settings.declare(
        SettingSpec::choice_words(
            REPLAY_GAIN,
            words!(
                media_replay_gain = "Even out loudness",
                note = "A setting's title: whether tracks are played louder or quieter so that they sound equally loud (ReplayGain)."
            ),
            (
                words!(
                    media_replay_gain_description = "Use the ReplayGain values in a track's tags so that songs mastered at different levels sound equally loud.",
                    note = "ReplayGain is a standard's name; Per album is one of the setting's choices."
                ),
                words!(
                    media_replay_gain_description_more = "Per album keeps an album's own quiet and loud songs as they are. Tracks without the tags play unchanged; it applies from the next track.",
                    note = "ReplayGain is a standard's name; Per album is one of the setting's choices."
                ),
            ),
            "off",
            vec![
                (
                    "off",
                    words!(
                        media_replay_gain_off = "Off",
                        note = "A choice of the Even out loudness setting: tracks play as they are."
                    ),
                ),
                (
                    "track",
                    words!(
                        media_replay_gain_track = "Per track",
                        note = "A choice of the Even out loudness setting: each track evened out on its own."
                    ),
                ),
                (
                    "album",
                    words!(
                        media_replay_gain_album = "Per album",
                        note = "A choice of the Even out loudness setting: each album evened out as a whole."
                    ),
                ),
            ],
        )
        .page(skwir_core::settings::page::MEDIA)
        .section(skwir_core::settings::section::AUDIO),
    );
    app.settings.declare(
        SettingSpec::choice_words(
            BACKEND,
            words!(
                media_video_engine = "Video engine",
                note = "A setting's title: what plays videos, or shows a still frame of them."
            ),
            (
                words!(
                    media_video_engine_description = "Automatic plays with GStreamer and falls back to a still frame from FFmpeg.",
                    note = "Automatic is the setting's first choice; GStreamer and FFmpeg are programs' names; the media worker is Skwir's helper program that plays."
                ),
                words!(
                    media_video_engine_description_more = "Playback needs the media worker and GStreamer plugins.",
                    note = "Automatic is the setting's first choice; GStreamer and FFmpeg are programs' names; the media worker is Skwir's helper program that plays."
                ),
            ),
            "auto",
            vec![
                (
                    "auto",
                    words!(
                        media_video_engine_auto = "Automatic",
                        note = "A choice of the Video engine setting: GStreamer where it works, else still frames."
                    ),
                ),
                ("gstreamer", Words::as_written("GStreamer")),
                (
                    "stills",
                    words!(
                        media_video_engine_stills = "Still frames",
                        note = "A choice of the Video engine setting: a still frame of the video, made by FFmpeg, instead of playing it."
                    ),
                ),
            ],
        )
        // What Automatic gives, once the settings probed what it needs.
        .tries(&[
            ("gstreamer", skwir_platform::media::WORKER.executable),
            ("stills", "ffmpeg"),
        ])
        .page(skwir_core::settings::page::MEDIA)
        .section(skwir_core::settings::section::VIDEO),
    );
}

impl Plugin for PreviewPlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(media_plugin_title = "Audio and video")
    }
    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            media_plugin_description = "Play audio and video files in the preview panel: audio with its cover and a spectrum, video with a still frame when playback is unavailable"
        )
    }
    fn for_viewer(&self) -> bool {
        true
    }

    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Media)
    }
    fn on_settings_changed(&self, app: &App, keys: &[String]) {
        if keys.iter().any(|key| key == REPLAY_GAIN) {
            self.read_tuning(app);
        }
        // The engine is the video provider's: audio playing goes on.
        if keys.iter().any(|key| key == BACKEND) {
            app.previews.unregister(ID, VIDEO_PROVIDER);
            Self::register_video(app);
        }
    }
    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        use skwir_core::plugin::Requirement;
        use skwir_platform::media::WORKER;
        // One `--probe` a pass, for the helper and the plugin sets it says
        // are there (ADR-041, amended 2026-11-28).
        let said: Arc<std::sync::OnceLock<Option<String>>> = Arc::default();
        let probe = move || said.get_or_init(|| WORKER.works_saying()).clone();
        // Listed only where the helper works: without it, nothing is known
        // of the sets (`Requirement::within`).
        let set = |name: &str, set: &'static str, purpose: skwir_core::words::Words| {
            let probe = probe.clone();
            Requirement::new(name, purpose, move || {
                probe()
                    .is_some_and(|said| said.lines().any(|line| line == format!("set {set} yes")))
            })
            .within(WORKER.executable)
        };
        vec![
            Requirement::new(WORKER.executable, words!(
                media_requirement_worker = "Audio and video playback",
                note = "What stops working without the media helper (GStreamer), in the settings' list of what a plugin needs."
            ), {
                let probe = probe.clone();
                move || probe().is_some()
            })
            .helper(),
            set(
                "gst-plugins-bad",
                "bad",
                words!(
                    media_requirement_bad = "More formats: MPEG-TS from cameras and recordings, AV1 and others",
                    note = "What stops playing without GStreamer's plugin set called bad, in the settings' list of what a plugin needs."
                ),
            ),
            set(
                "gst-plugins-ugly",
                "ugly",
                words!(
                    media_requirement_ugly = "More formats: Windows Media (WMV, ASF) and others",
                    note = "What stops playing without GStreamer's plugin set called ugly, in the settings' list of what a plugin needs."
                ),
            ),
            Requirement::program(
                "ffmpeg",
                words!(
                    media_requirement_ffmpeg = "Still frames when playback is unavailable",
                    note = "What stops working without FFmpeg, in the settings' list of what a plugin needs."
                ),
            ),
        ]
    }
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read, Capability::Programs])
    }
    fn register(&self, app: &App) {
        declare(app);
        self.read_tuning(app);
        app.previews.register(
            ID,
            Arc::new(
                MediaPreviews::new(app.cache.namespace(ID))
                    .audio()
                    .with_backend("gstreamer".into())
                    .with_tuning(Arc::clone(&self.tuning)),
            ),
        );
        Self::register_video(app);
        app.thumbnails
            .register(ID, Arc::new(skwir_platform::thumb_providers::AudioCovers));
        // Play, after Open With, which stays beside the default Open (its
        // row stands at its first application's, 5, else at Other
        // Application…'s, 8), and before Open Terminal Here (10): music,
        // however many (a playlist filed as audio gives its tracks), in
        // the player at the panel's foot; a film alone, in the quick
        // preview. The shell carries it out.
        for when in ["selection kind:audio", "single kind:video"] {
            app.registry.menus.add(
                ID,
                MenuItem {
                    menu: "context".into(),
                    title: words!(
                        media_play = "Play",
                        note = "A context menu's item: plays the music selected, or the video, in the preview."
                    ),
                    command: Invocation::new("ui.media_play"),
                    when: Some(when.into()),
                    order: 9,
                    icon: Some("play".into()),
                    submenu: None,
                    checked: None,
                    choice: None,
                    color: None,
                    same: None,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use skwir_platform::preview::AUDIO_PROVIDER;

    fn app() -> (tempfile::TempDir, Arc<App>, Arc<PreviewPlugin>) {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(dir.path().join("state"))).unwrap();
        let plugin = Arc::new(PreviewPlugin::default());
        app.plugins.add(plugin.clone(), &app);
        (dir, app, plugin)
    }

    #[test]
    fn a_new_loudness_setting_keeps_the_providers_and_reaches_the_next_track() {
        let (_dir, app, plugin) = app();
        let revision = app.previews.revision();
        app.settings
            .set(REPLAY_GAIN, toml::Value::String("album".into()));
        plugin.on_settings_changed(&app, &[REPLAY_GAIN.into()]);
        assert_eq!(
            app.previews.revision(),
            revision,
            "the providers, and the sessions they opened, stay"
        );
        assert_eq!(plugin.tuning.lock().replay_gain, ReplayGain::Album);
    }

    #[test]
    fn a_new_video_engine_leaves_the_audio_provider_alone() {
        let (_dir, app, plugin) = app();
        let before = app.previews.ids();
        assert!(before.contains(&AUDIO_PROVIDER) && before.contains(&VIDEO_PROVIDER));
        app.settings
            .set(BACKEND, toml::Value::String("stills".into()));
        plugin.on_settings_changed(&app, &[BACKEND.into()]);
        let mut after = app.previews.ids();
        after.sort_unstable();
        let mut expected = before;
        expected.sort_unstable();
        assert_eq!(
            after, expected,
            "one video provider again, beside the audio one"
        );
    }

    #[test]
    fn a_player_preference_refreshes_no_provider() {
        let (_dir, app, plugin) = app();
        let revision = app.previews.revision();
        plugin.on_settings_changed(&app, &[KEEP_PLAYING.into(), CONTINUE.into()]);
        assert_eq!(app.previews.revision(), revision);
    }
}
