// Tests run from a console: no console window to keep away.
#![allow(clippy::disallowed_methods)]
use std::io::Write;
use std::process::{Command, Stdio};

fn run(input: &[u8]) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_skwir-mermaid-worker"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A worker that refuses a long batch stops reading it: the rest of the
    // write meets a closed pipe, which is its answer, not a failure.
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

/// Each of `sources` drawn, with `fonts` of `family`, as the helper
/// answers.
fn draw(sources: &[&str], family: &str, fonts: &[std::path::PathBuf]) -> Vec<serde_json::Value> {
    draw_with(sources, family, fonts, &[])
}

/// `draw`, with `fallbacks` beside the family's fonts.
fn draw_with(
    sources: &[&str],
    family: &str,
    fonts: &[std::path::PathBuf],
    fallbacks: &[std::path::PathBuf],
) -> Vec<serde_json::Value> {
    draw_in(sources, family, fonts, fallbacks, &serde_json::json!({}))
}

/// `draw_with`, in Mermaid's configuration `config`.
fn draw_in(
    sources: &[&str],
    family: &str,
    fonts: &[std::path::PathBuf],
    fallbacks: &[std::path::PathBuf],
    config: &serde_json::Value,
) -> Vec<serde_json::Value> {
    let diagrams: Vec<_> = sources
        .iter()
        .map(|source| serde_json::json!({ "source": source }))
        .collect();
    let input = serde_json::json!({
        "family": family,
        "fonts": fonts,
        "fallbacks": fallbacks,
        "config": config,
        "diagrams": diagrams,
    });
    let output = run(&serde_json::to_vec(&input).unwrap());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    answer["diagrams"].as_array().unwrap().clone()
}

/// A font file of the system's sans-serif, as fontconfig names it, where
/// it does.
fn a_font() -> Option<(String, std::path::PathBuf)> {
    let output = Command::new("fc-match")
        .args(["-f", "%{family[0]}\n%{file}", "sans-serif"])
        .output()
        .ok()?;
    let said = String::from_utf8(output.stdout).ok()?;
    let (family, file) = said.split_once('\n')?;
    let file = std::fs::canonicalize(file).ok()?;
    Some((family.to_owned(), file))
}

#[test]
fn a_page_s_diagrams_are_drawn_each_or_refused_alone() {
    let drawn = draw(
        &[
            "flowchart LR\n  A[Read the file] --> B[Show it]\n",
            "not a diagram at all",
            "sequenceDiagram\n  A->>B: Hello\n",
        ],
        "sans-serif",
        &[],
    );
    assert_eq!(drawn.len(), 3);
    let svg = drawn[0]["svg"].as_str().unwrap();
    assert!(svg.starts_with("<svg"), "{}", &svg[..svg.len().min(80)]);
    // Without fonts, its words are SVG text, which resvg reads.
    assert!(svg.contains("Read the file"), "labels are SVG text");
    assert!(!svg.contains("<foreignObject"));
    assert!(drawn[0]["width"].as_f64().unwrap() > drawn[0]["height"].as_f64().unwrap());
    assert!(!drawn[1]["error"].as_str().unwrap().is_empty());
    assert!(drawn[2]["svg"].is_string());
}

/// With a font, each word is measured in it and drawn as its outlines:
/// a box holds its words whatever fonts draw the page.
#[test]
fn with_a_font_its_words_are_outlines() {
    let Some((family, file)) = a_font() else {
        eprintln!("skipped: no font named by fontconfig");
        return;
    };
    let drawn = draw(
        &["classDiagram\n  class Listing {\n    +String name\n  }\n"],
        &family,
        &[file],
    );
    let svg = drawn[0]["svg"].as_str().unwrap();
    assert!(!svg.contains("<text"), "its words are outlines: {svg}");
    assert!(svg.contains("<path"));
}

/// A fallback merman refuses (one refused fails every font it is handed
/// with) costs only itself: the other fonts are read again without it.
#[test]
fn a_fallback_refused_leaves_the_family_s_fonts() {
    let Some((family, file)) = a_font() else {
        eprintln!("skipped: no font named by fontconfig");
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let broken = folder.path().join("broken.ttf");
    std::fs::write(&broken, b"not a font at all").unwrap();
    let drawn = draw_with(
        &["flowchart LR\n  A[Read the file] --> B[Show it]\n"],
        &family,
        std::slice::from_ref(&file),
        &[broken.clone(), folder.path().join("gone.ttf")],
    );
    let svg = drawn[0]["svg"].as_str().unwrap();
    assert!(!svg.contains("<text"), "its words are outlines: {svg}");
    // A fallback read beside the refused one stays: the family itself
    // named again as one draws as much.
    let drawn = draw_with(
        &["flowchart LR\n  A[Read the file] --> B[Show it]\n"],
        &family,
        &[],
        &[broken, file],
    );
    let svg = drawn[0]["svg"].as_str().unwrap();
    assert!(!svg.contains("<text"), "the fallback kept: {svg}");
}

/// The site's theme colors a diagram, and what its author asks comes
/// first: a theme of its own, a class's colors.
#[test]
fn the_author_s_colors_come_before_the_site_s() {
    let fill = |source: &str, config: serde_json::Value| -> String {
        let drawn = draw_in(&[source], "", &[], &[], &config);
        drawn[0]["svg"].as_str().unwrap().to_ascii_lowercase()
    };
    let plain = "flowchart LR\n  A[One] --> B[Two]\n";
    let site = serde_json::json!({
        "theme": "base",
        "themeVariables": { "primaryColor": "#123456", "mainBkg": "#123456" },
    });
    assert!(fill(plain, site.clone()).contains("#123456"), "the site's");
    let own = format!("%%{{init: {{'theme': 'forest'}}}}%%\n{plain}");
    let drawn = fill(&own, site.clone());
    assert!(!drawn.contains("#123456"), "the author's theme: {drawn}");
    assert_eq!(
        draw_in(&[&own], "", &[], &[], &site)[0]["dark"],
        false,
        "says its theme is light"
    );
    let dark = format!("%%{{init: {{'theme': 'dark'}}}}%%\n{plain}");
    assert_eq!(draw_in(&[&dark], "", &[], &[], &site)[0]["dark"], true);
    assert!(
        draw_in(&[plain], "", &[], &[], &site)[0]
            .get("dark")
            .is_none()
    );
    let classed = format!("{plain}  classDef warm fill:#fedcba\n  class A warm\n");
    assert!(
        fill(&classed, site).contains("#fedcba"),
        "the author's class"
    );
}

#[test]
fn what_it_cannot_read_is_refused_with_a_reason() {
    let output = run(b"not a batch");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
    let long = "%% a comment\n".repeat(10_000);
    let drawn = draw(&[&long], "sans-serif", &[]);
    assert!(drawn[0]["error"].as_str().unwrap().contains("longer"));
}
