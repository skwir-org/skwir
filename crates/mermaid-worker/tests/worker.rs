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
    // Each says what it is drawn on: its own theme's ground where that
    // theme is of the other kind than the window, else the page.
    let on = |source: &str, page: Option<[u8; 3]>, dark: bool| {
        let mut input = serde_json::json!({
            "config": site,
            "dark": dark,
            "diagrams": [{ "source": source }],
        });
        if let Some(page) = page {
            input["page"] = serde_json::json!(page);
        }
        let output = run(&serde_json::to_vec(&input).unwrap());
        let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        answer["diagrams"][0]["ground"].clone()
    };
    let dark = format!("%%{{init: {{'theme': 'dark'}}}}%%\n{plain}");
    let (light_page, dark_page) = ([250, 250, 250], [38, 38, 38]);
    let json = |color: [u8; 3]| serde_json::json!(color);
    assert_eq!(on(&own, Some(dark_page), true), json([255, 255, 255]));
    assert_eq!(on(&own, Some(light_page), false), json(light_page));
    assert_eq!(on(&dark, Some(light_page), false), json([51, 51, 51]));
    assert_eq!(on(&dark, Some(dark_page), true), json(dark_page));
    assert_eq!(on(plain, Some(dark_page), true), json(dark_page));
    // Without a page, a theme of its own on its ground, the others on
    // nothing said.
    assert_eq!(on(&own, None, false), json([255, 255, 255]));
    assert!(on(plain, None, false).is_null());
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

/// A diagram of each kind a page is likely to hold, with words on shapes,
/// on lines and on the page.
const KINDS: [&str; 12] = [
    "flowchart LR\n  A[Start] -->|label| B{Choice}\n  B -- yes --> C[One]\n  B -- no --> D((Two))\n  classDef pale fill:#f4f4f4,color:#dddddd\n  class D pale\n",
    "sequenceDiagram\n  Ann->>Ben: Hello\n  loop Every minute\n    Ben->>Ben: Think\n  end\n  Note right of Ben: A note\n  Ben-->>Ann: Fine\n",
    "classDiagram\n  Animal <|-- Duck : is\n  class Duck {\n    +String beak\n    +swim()\n  }\n",
    "stateDiagram-v2\n  [*] --> Still\n  Still --> Moving : push\n  Moving --> [*]\n",
    "gantt\n  dateFormat YYYY-MM-DD\n  section Work\n  Done task :done, a1, 2024-01-01, 2d\n  Active task :active, a2, after a1, 3d\n  Critical :crit, a3, after a2, 2d\n  Later :a4, after a3, 2d\n",
    "pie title Pets\n  \"Dogs\" : 60\n  \"Cats\" : 30\n  \"Fish\" : 10\n",
    "gitGraph\n  commit\n  branch develop\n  checkout develop\n  commit\n  checkout main\n  merge develop\n",
    "journey\n  title A day\n  section Morning\n    Wake up: 3: Me\n    Coffee: 5: Me, Cat\n",
    "C4Context\n  title A system\n  Person(user, \"User\", \"Someone\")\n  System(sys, \"System\", \"Does things\")\n  System_Ext(mail, \"Mail\", \"Sends mail\")\n  Rel(user, sys, \"Uses\")\n  Rel(sys, mail, \"Sends\", \"SMTP\")\n",
    "erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  ORDER ||--|{ LINE : contains\n",
    "mindmap\n  root((Root))\n    One\n      Leaf\n    Two\n",
    "timeline\n  title History\n  2020 : First\n  2021 : Second : Third\n",
];

/// What every word of a diagram is drawn in, read against the pixels
/// behind it once its words are taken out: at least APCA's Lc 60, as the
/// helper aims (a little less here, for the pixels a word's edge blends),
/// or the best black or white reach where neither reaches it, whatever
/// the theme, the page, or the author's colors (one flowchart's node
/// asks for pale words on a pale fill).
#[test]
fn every_word_reads_on_the_page_whatever_colors_it() {
    let Some((family, file)) = a_font() else {
        eprintln!("no font found: what words are drawn on is not read");
        return;
    };
    let looks = [
        (
            "light",
            serde_json::json!({ "theme": "default" }),
            [250, 250, 250],
            false,
        ),
        (
            "dark",
            serde_json::json!({ "theme": "dark" }),
            [38, 38, 38],
            true,
        ),
        (
            "faint",
            // A site's colors that read poorly: words and lines near the
            // page they are drawn on.
            serde_json::json!({ "theme": "base", "themeVariables": {
                "darkMode": true, "background": "#262626", "primaryColor": "#303030",
                "primaryTextColor": "#4a4a4a", "textColor": "#454545",
                "lineColor": "#363636", "secondaryColor": "#2b2b2b", "tertiaryColor": "#2e2e2e",
            }}),
            [38, 38, 38],
            true,
        ),
    ];
    let mut faint = Vec::new();
    let mut words = 0;
    for (look, config, page, dark) in looks {
        let (read, below) = words_below(&family, &file, look, &config, page, dark, false, 60.);
        words += read;
        faint.extend(below);
    }
    assert!(words > 100, "only {words} words read");
    assert!(faint.is_empty(), "{faint:#?}");
}

/// Where the desktop asks for more contrast (`more`), the helper makes
/// words read at Lc 75: a site's faint colors on a dark page, which
/// reach Lc 60 without it, reach 75 with it.
#[test]
fn more_contrast_raises_what_words_read_at() {
    let Some((family, file)) = a_font() else {
        eprintln!("no font found: what words are drawn on is not read");
        return;
    };
    let config = serde_json::json!({ "theme": "base", "themeVariables": {
        "darkMode": true, "background": "#262626", "primaryColor": "#303030",
        "primaryTextColor": "#4a4a4a", "textColor": "#454545", "lineColor": "#363636",
    }});
    let page = [38, 38, 38];
    let (_, usual) = words_below(&family, &file, "usual", &config, page, true, false, 75.);
    assert!(!usual.is_empty(), "every word already read at Lc 75");
    let (read, below) = words_below(&family, &file, "more", &config, page, true, true, 75.);
    assert!(read > 10, "only {read} words read");
    assert!(below.is_empty(), "{below:#?}");
}

/// The words of `KINDS` drawn in `config` on `page` that read below
/// `floor` (a little less, for the pixels a word's edge blends, or the
/// best black or white reach where neither reaches it), and how many
/// were read. Each kind is a batch of its own: the helper gives a batch
/// its time (`DEADLINE`), which a test of colors run under load must
/// not share among twelve diagrams.
#[allow(
    clippy::too_many_arguments,
    reason = "a look's parts, named at the call"
)]
fn words_below(
    family: &str,
    file: &std::path::Path,
    look: &str,
    config: &serde_json::Value,
    page: [u8; 3],
    dark: bool,
    more: bool,
    floor: f64,
) -> (usize, Vec<String>) {
    let mut faint = Vec::new();
    let mut words = 0;
    for source in KINDS {
        let input = serde_json::json!({
            "family": family, "fonts": [file], "config": config,
            "page": page, "dark": dark, "more": more,
            "diagrams": [{ "source": source }],
        });
        let output = run(&serde_json::to_vec(&input).unwrap());
        let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let drawn = &answer["diagrams"][0];
        let kind = source.split_whitespace().next().unwrap();
        let svg = drawn["svg"]
            .as_str()
            .unwrap_or_else(|| panic!("{look} {kind}: {drawn}"));
        for (id, contrast, best) in read_against_what_is_behind(svg, page) {
            words += 1;
            if contrast < floor.min(best) - 2. {
                faint.push(format!("{look} {kind} {id}: Lc {contrast:.1}"));
            }
        }
    }
    (words, faint)
}

/// Each word of `svg` (a group of outlines a text became, named by the
/// helper), its color's APCA contrast against the pixels behind it on
/// `page`, and the best black or white would reach there.
fn read_against_what_is_behind(svg: &str, page: [u8; 3]) -> Vec<(String, f64, f64)> {
    // Drawn three times larger, so that a letter's stem has pixels its
    // color covers whole.
    const SCALE: f32 = 3.;
    let document = resvg::usvg::roxmltree::Document::parse(svg).unwrap();
    let words: Vec<_> = document
        .descendants()
        .filter(|node| {
            node.has_tag_name("g")
                && node
                    .attribute("id")
                    .is_some_and(|id| id.starts_with("skwir-legible-"))
        })
        .collect();
    // The diagram without its words: what they are drawn on.
    let mut under = svg.to_owned();
    for word in words.iter().rev() {
        under.replace_range(word.range(), "");
    }
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &options).unwrap();
    let size = tree.size().to_int_size().scale_by(SCALE).unwrap();
    let draw = |tree: &resvg::usvg::Tree| {
        let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
        pixmap.fill(resvg::tiny_skia::Color::from_rgba8(
            page[0], page[1], page[2], 255,
        ));
        resvg::render(
            tree,
            resvg::tiny_skia::Transform::from_scale(SCALE, SCALE),
            &mut pixmap.as_mut(),
        );
        pixmap
    };
    let behind = draw(&resvg::usvg::Tree::from_str(&under, &options).unwrap());
    // With its words: their colors as drawn, whatever filters the groups
    // around them apply.
    let whole = draw(&tree);
    let rgb =
        |pixel: resvg::tiny_skia::PremultipliedColorU8| [pixel.red(), pixel.green(), pixel.blue()];
    words
        .iter()
        .filter_map(|word| {
            let id = word.attribute("id")?;
            let bounds = tree.node_by_id(id)?.abs_bounding_box();
            let (left, top) = (bounds.left() * SCALE, bounds.top() * SCALE);
            let (right, bottom) = (bounds.right() * SCALE, bounds.bottom() * SCALE);
            let mut grounds: Vec<(f64, [u8; 3])> = Vec::new();
            let mut drawn: Vec<[u8; 3]> = Vec::new();
            for y in (top.max(0.) as u32)..(bottom.min(size.height() as f32) as u32) {
                for x in (left.max(0.) as u32)..(right.min(size.width() as f32) as u32) {
                    let ground = rgb(behind.pixel(x, y)?);
                    grounds.push((luminance(ground), ground));
                    // The word alone, its blended edge included: what
                    // else crosses its box (a border, a grid line) is
                    // the same in both drawings.
                    let pixel = rgb(whole.pixel(x, y)?);
                    if pixel != ground {
                        drawn.push(pixel);
                    }
                }
            }
            if grounds.is_empty() {
                return None;
            }
            grounds.sort_by(|a, b| a.0.total_cmp(&b.0));
            let ground = grounds[grounds.len() / 2].1;
            // The word's color: its pixel farthest from its ground; one
            // drawn nowhere reads not at all.
            let Some(color) = drawn.into_iter().max_by(|a, b| {
                (luminance(*a) - luminance(ground))
                    .abs()
                    .total_cmp(&(luminance(*b) - luminance(ground)).abs())
            }) else {
                return Some((id.to_owned(), 0., 100.));
            };
            let best = apca([0; 3], ground).abs().max(apca([255; 3], ground).abs());
            Some((id.to_owned(), apca(color, ground).abs(), best))
        })
        .collect()
}

/// APCA's lightness contrast of `text` on `ground` (draft 0.0.98G-4g).
fn apca(text: [u8; 3], ground: [u8; 3]) -> f64 {
    let screen = |color: [u8; 3]| {
        let [r, g, b] = color.map(|c| (f64::from(c) / 255.).powf(2.4));
        let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
        if y < 0.022 {
            y + (0.022 - y).powf(1.414)
        } else {
            y
        }
    };
    let (t, g) = (screen(text), screen(ground));
    if (g - t).abs() < 0.000_5 {
        return 0.;
    }
    if g > t {
        let s = (g.powf(0.56) - t.powf(0.57)) * 1.14;
        if s < 0.1 { 0. } else { (s - 0.027) * 100. }
    } else {
        let s = (g.powf(0.65) - t.powf(0.62)) * 1.14;
        if s > -0.1 { 0. } else { (s + 0.027) * 100. }
    }
}

fn luminance(color: [u8; 3]) -> f64 {
    let linear = |c: u8| {
        let c = f64::from(c) / 255.;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color[0]) + 0.7152 * linear(color[1]) + 0.0722 * linear(color[2])
}

/// A dark theme's classes drawn in Mermaid's classic look, as Skwir asks
/// (`diagram::config`): borders of one color, dividers drawn, where
/// merman's newer look paints both along a gradient that a divider, a
/// line of no height, cannot be painted with. A diagram asking for that
/// look in its own configuration still has it.
#[test]
fn a_site_s_classic_look_gives_way_to_a_diagram_s_own() {
    let Some((family, file)) = a_font() else {
        eprintln!("no font found: what is drawn is not written out");
        return;
    };
    let class = "classDiagram\n  class Listing {\n    +String name\n    +read()\n  }\n";
    let own = format!("---\nconfig:\n  look: neo\n---\n{class}");
    let input = serde_json::json!({
        "family": family, "fonts": [file],
        "config": { "theme": "dark", "look": "classic" },
        "page": [38, 38, 38], "dark": true,
        "diagrams": [{ "source": class }, { "source": own }],
    });
    let output = run(&serde_json::to_vec(&input).unwrap());
    let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let svg = |k: usize| answer["diagrams"][k]["svg"].as_str().unwrap().to_owned();
    assert!(!svg(0).contains("linearGradient"), "{}", svg(0));
    assert!(svg(1).contains("linearGradient"), "the diagram's own look");
}

/// A Gantt chart's today is the time and zone Skwir names (ADR-017), not
/// the helper's: its marker where that instant falls among the dates as
/// the user's zone reads them.
#[test]
fn a_gantt_chart_s_today_is_the_user_s() {
    let source = "gantt\n  dateFormat YYYY-MM-DD\n  section A\n  First :a, 2026-01-10, 2d\n";
    // 2026-01-10 at 23:30 UTC: already the 11th, half past one, two hours east.
    let now: i64 = 1_768_087_800_000;
    let today = |offset: i32| -> f64 {
        let input = serde_json::json!({
            "config": { "theme": "default" },
            "now": now, "offset": offset,
            "diagrams": [{ "source": source }],
        });
        let output = run(&serde_json::to_vec(&input).unwrap());
        let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let svg = answer["diagrams"][0]["svg"].as_str().unwrap().to_owned();
        let at = svg.find(r#"class="today""#).expect(&svg);
        let line = &svg[svg[..at].rfind("<line").unwrap()..];
        let x1 = line.split("x1=\"").nth(1).unwrap();
        x1[..x1.find('"').unwrap()].parse().unwrap()
    };
    let (utc, east) = (today(0), today(120));
    // The task's bar spans its two days, from x 75 to 725: the instant
    // falls 23.5 hours into them in UTC, and 25.5 two hours east, whose
    // days begin two hours earlier.
    let at = |hours: f64| 75. + 650. * hours / 48.;
    assert!((utc - at(23.5)).abs() < 2., "{utc}");
    assert!((east - at(25.5)).abs() < 2., "{east}");
}
