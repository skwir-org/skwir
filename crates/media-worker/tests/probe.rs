//! `--probe`, what skwir's settings ask of a helper (`platform::process::probe`),
//! and `--build`, what skwir asks of one whose call failed
//! (`platform::process::explain`).

// Tests run from a console: no console window to keep away.
#![allow(clippy::disallowed_methods)]

use std::process::Command;

/// `GStreamer` without its playback plugins cannot play: the helper says so.
#[test]
fn without_its_plugins_it_says_it_does_not_work() {
    let empty = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_skwir-media-worker"))
        .arg("--probe")
        .env("GST_PLUGIN_SYSTEM_PATH_1_0", empty.path())
        .env("GST_PLUGIN_PATH_1_0", empty.path())
        .env("GST_REGISTRY_1_0", empty.path().join("registry.bin"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("playback plugins"), "{said}");
}

#[test]
fn asked_it_says_its_build_alone() {
    let output = Command::new(env!("CARGO_BIN_EXE_skwir-media-worker"))
        .arg("--build")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("{}\n", env!("SKWIR_BUILD"))
    );
}

/// Where `GStreamer` can play, the probe says which of its plugin sets
/// beyond base, good and libav are there, one line each, as the media
/// plugin reads them (ADR-041, amended 2026-11-28).
#[test]
fn the_probe_says_which_plugin_sets_are_there() {
    let probed = Command::new(env!("CARGO_BIN_EXE_skwir-media-worker"))
        .arg("--probe")
        .output()
        .unwrap();
    if !probed.status.success() {
        // No playback here at all: the probe says why on its error output,
        // and nothing on its standard one.
        assert!(probed.stdout.is_empty());
        return;
    }
    let said = String::from_utf8(probed.stdout).unwrap();
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 2, "{said}");
    for (line, set) in lines.iter().zip(["bad", "ugly"]) {
        assert!(
            *line == format!("set {set} yes") || *line == format!("set {set} no"),
            "{said}"
        );
    }
}
