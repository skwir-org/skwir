//! The desktop's style as skwir wears it (ADR-071): what
//! `skwir_platform::desktop_style` reads, followed on a thread of its own
//! from the start (`start`) and kept in the cache, so the next start draws
//! its first frame with what was read last rather than flashing from
//! skwir's colors to the desktop's. The theme asks `colors` and `fonts`
//! each time it is resolved, and the shell resolves it again when
//! `revision` moves: a change of the desktop's accent or of its fonts
//! shows at once (ADR-073).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use gpui::{Hsla, Rgba};
use skwir_core::App;
use skwir_core::settings::Settings;
use skwir_core::words;
use skwir_core::words::Words;
use skwir_platform::desktop_style::{DesktopStyle, Read, Scheme};

use crate::palettes::{self, Palette};
use crate::settings::{COLORS_FROM_KEY, DESKTOP_COLORS_KEY};
use crate::theme::{Base, Contrast, Desktop, Schemes};

/// What the desktop said last, or when skwir last ran.
static SAID: RwLock<Option<DesktopStyle>> = RwLock::new(None);
/// Moves each time what the desktop says changes.
static REVISION: AtomicU64 = AtomicU64::new(0);

/// Where what the desktop said is kept for the next start.
const KEPT: &[u8] = b"desktop-style";

/// Take what the desktop said when skwir last ran, then follow what it
/// says: the first answer, and each change, wake the window.
pub fn start(app: &Arc<App>) {
    use skwir_platform::desktop_style::{COLORS, FONTS};
    if !COLORS && !FONTS {
        return;
    }
    take_kept(app);
    // Not followed (macOS), read as it is read again: in turn.
    if !skwir_platform::desktop_style::FOLLOWED {
        read_again(app);
        return;
    }
    let weak = Arc::downgrade(app);
    skwir_platform::desktop_style::follow(
        move |style| {
            if let Some(app) = weak.upgrade() {
                said_now(&app, style, None);
            }
        },
        app.lifetime().child(),
    );
}

/// What the desktop said when skwir last ran, from the cache: what the
/// first frame wears, its look included (`appearance`), until it says it
/// again.
fn take_kept(app: &App) {
    if let Some(kept) = app
        .cache
        .namespace("ui")
        .ours()
        .get(KEPT)
        .and_then(|bytes| serde_json::from_slice::<DesktopStyle>(&bytes).ok())
    {
        set(kept);
    }
}

/// The readings asked (`read_again`), and the last one worn: one asked
/// earlier that ends later is not worn over it.
static ASKED: AtomicU64 = AtomicU64::new(0);
static WORN: AtomicU64 = AtomicU64::new(0);

/// Wear what the system says now when it differs from what was said, and
/// keep it for the next start (a reading that says the same writes
/// nothing). `asked`: the reading's turn, where readings may overlap
/// (`read_again`); a follower's come in turn. What a portal silent at the
/// reading left unread stays as it was said, the look kept from the last
/// run included (`DesktopStyle::over`).
fn said_now(app: &App, style: DesktopStyle, asked: Option<u64>) {
    if let Some(asked) = asked
        && WORN.fetch_max(asked, Ordering::AcqRel) > asked
    {
        return;
    }
    let heard = !style.portal_unread;
    let style = style.over(said().as_ref());
    let bytes = serde_json::to_vec(&style);
    if keep(style, heard) {
        if let Ok(bytes) = bytes {
            let _ = app.cache.namespace("ui").ours().put(KEPT, &bytes);
        }
        app.wake();
    }
}

/// Read what the system says again, where it is not followed
/// (`desktop_style::FOLLOWED`: macOS, which tells only `AppKit`'s own
/// windows): when the window's look changes or it is activated, on a
/// worker.
pub fn read_again(app: &Arc<App>) {
    use skwir_platform::desktop_style::{COLORS, FOLLOWED};
    if FOLLOWED || !COLORS {
        return;
    }
    let weak = Arc::downgrade(app);
    let asked = ASKED.fetch_add(1, Ordering::AcqRel) + 1;
    app.scheduler.spawn(
        skwir_core::scheduler::Priority::Normal,
        "desktop-style",
        app.lifetime().child(),
        move || {
            let style = skwir_platform::desktop_style::read();
            if let Some(app) = weak.upgrade() {
                said_now(&app, style, Some(asked));
            }
        },
    );
}

/// Keep `style`; whether it differs from what was kept.
fn set(style: DesktopStyle) -> bool {
    keep(style, false)
}

/// Keep `style`, read by a reading that `heard` the portal: a look it says
/// anew is then the newest answer, over gpui's (`look_for`).
/// Whether it differs from what was kept.
fn keep(style: DesktopStyle, heard: bool) -> bool {
    // The desktop's 12- or 24-hour switch, which every date said follows
    // (core's, as it is for the plugins' dates too).
    skwir_core::locale::set_hours(style.hours);
    let mut said = SAID
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if said.as_ref() == Some(&style) {
        return false;
    }
    if heard && said.as_ref().map(|said| said.dark) != Some(style.dark) {
        // Before the revision moves, so the theme resolved for it takes it.
        GPUI_SAID
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .newer = false;
    }
    *said = Some(style);
    REVISION.fetch_add(1, Ordering::Release);
    true
}

fn said() -> Option<DesktopStyle> {
    SAID.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Moves each time what the desktop says changes: the theme is resolved
/// again (`Shell::sync`).
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}

/// What the look takes from the desktop: the scheme `ui.colors_from`
/// chooses (Automatic's, GTK's or Qt's) and the accent, or the palette it
/// chooses (`palettes.rs`, worn whatever the desktop says); more contrast
/// whenever it asks for it, which is a need, not a style. An accent the
/// system names (the portal's) replaces a scheme's, whose selection is
/// then derived from it, unless it is the scheme's own said again
/// (Plasma's portal), or one kept (`Scheme::accent_kept`): the user's,
/// named in a sheet of their own over the theme (GTK 3's `gtk.css`), as
/// GTK's applications keep it, or the one a desktop wrote for its
/// applications (its colors file); a look without a scheme wears the system's
/// accent, else the scheme's (ADR-071, point 4). A palette keeps its own
/// accent.
pub fn colors(settings: &Settings) -> Desktop {
    colors_of(ColorSource::chosen(settings), said().as_ref())
}

/// What the look takes from `source`, as the desktop said last.
pub fn colors_for(source: ColorSource) -> Desktop {
    colors_of(source, said().as_ref())
}

/// What the look takes from `source`, the desktop having said `said`.
pub fn colors_of(source: ColorSource, said: Option<&DesktopStyle>) -> Desktop {
    let contrast = if said.is_some_and(|said| said.more_contrast) {
        Contrast::More
    } else {
        Contrast::Normal
    };
    let said = match source {
        ColorSource::Palette(palette) => return palette.desktop(contrast),
        _ => match said {
            Some(said) => said,
            None => {
                return Desktop {
                    contrast,
                    ..Desktop::default()
                };
            }
        },
    };
    let chosen = match source {
        ColorSource::Automatic | ColorSource::Palette(_) => said.schemes.clone(),
        ColorSource::Gtk => said
            .gtk_colors
            .clone()
            .map(|c| c.schemes)
            .unwrap_or_default(),
        ColorSource::Qt => said
            .qt_colors
            .clone()
            .map(|c| c.schemes)
            .unwrap_or_default(),
    };
    let scheme = |scheme: Option<&Scheme>| {
        let scheme = scheme?;
        let mut base = base(scheme);
        let its_own = scheme.accent.map(eight_bit);
        // An accent the user named in a sheet of their own, or the desktop
        // wrote for its applications, is kept.
        let system = said.accent.filter(|_| !scheme.accent_kept);
        if let Some(accent) = system.filter(|a| Some(eight_bit(*a)) != its_own) {
            base.accent = hsla(accent);
            base.accent_ink = None;
            base.selection = None;
        }
        Some(base)
    };
    let schemes = Schemes {
        light: scheme(chosen.light.as_ref()),
        dark: scheme(chosen.dark.as_ref()),
    };
    let schemes_accent = |kept_only: bool| {
        [&chosen.light, &chosen.dark]
            .into_iter()
            .flatten()
            .filter(|scheme| scheme.accent_kept || !kept_only)
            .find_map(|scheme| scheme.accent)
    };
    let accent = schemes_accent(true)
        .or(said.accent)
        .or_else(|| schemes_accent(false));
    Desktop {
        accent: accent.map(hsla),
        contrast,
        schemes,
    }
}

/// The code theme the palette chosen publishes for the look `dark`
/// names, which code is drawn in while the Reading page says Default.
pub fn palette_code(settings: &Settings, dark: bool) -> Option<&'static str> {
    match ColorSource::chosen(settings) {
        ColorSource::Palette(palette) => palette.code(dark),
        _ => None,
    }
}

/// Where the colors are read (`ui.colors_from`, ADR-071): the desktop's
/// own then GTK's then Qt's (Automatic), GTK's or Qt's alone where they
/// are read apart, or one of Skwir's palettes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSource {
    Automatic,
    Gtk,
    Qt,
    Palette(&'static Palette),
}

impl ColorSource {
    /// What Colors from chooses, or the palette its list shows before it
    /// is taken (`settings::previewed`); a toolkit this system does not
    /// read apart (a settings file brought from Linux), or a palette no
    /// longer offered, is Automatic.
    pub fn chosen(settings: &Settings) -> Self {
        let toolkits = skwir_platform::desktop_style::TOOLKITS;
        let shown = crate::settings::previewed(settings, COLORS_FROM_KEY)
            .or_else(|| settings.get::<String>(COLORS_FROM_KEY));
        match shown.as_deref() {
            Some("gtk") if toolkits => ColorSource::Gtk,
            Some("qt") if toolkits => ColorSource::Qt,
            Some(id) => palettes::by_id(id).map_or(ColorSource::Automatic, ColorSource::Palette),
            None => ColorSource::Automatic,
        }
    }

    /// Its value of `ui.colors_from`.
    pub fn value(self) -> &'static str {
        match self {
            ColorSource::Automatic => "auto",
            ColorSource::Gtk => "gtk",
            ColorSource::Qt => "qt",
            ColorSource::Palette(palette) => palette.id,
        }
    }

    /// The choices this system offers, in their order: Automatic, GTK and
    /// Qt where they are read apart, then the palettes. The toolkits are
    /// named as they name themselves.
    pub fn choices() -> Vec<(ColorSource, Words)> {
        let mut choices = vec![(ColorSource::Automatic, crate::settings::automatic())];
        if skwir_platform::desktop_style::TOOLKITS {
            choices.extend([
                (ColorSource::Gtk, Words::as_written("GTK")),
                (ColorSource::Qt, Words::as_written("Qt")),
            ]);
        }
        choices.extend(
            palettes::PALETTES
                .iter()
                .map(|palette| (ColorSource::Palette(palette), palette.name())),
        );
        choices
    }
}

fn hsla([r, g, b]: [f32; 3]) -> Hsla {
    Hsla::from(Rgba { r, g, b, a: 1. })
}

/// `color` as the eight bits a channel a desktop writes it in: what two
/// sayings of one color are compared by.
fn eight_bit(color: [f32; 3]) -> [f32; 3] {
    color.map(|c| (c * 255.).round() / 255.)
}

/// A desktop's scheme as the base of a look; skwir's own outcomes where it
/// names none. The ink on its accent is what it names apart (a desktop's
/// colors file's `accent_text`), else, where its selection is its accent (GTK's accent is its
/// `theme_selected_bg_color`, Plasma's its selection's ground unless it
/// names one, the same color at eight bits a channel), the desktop has said
/// which ink goes on its accent: its selection's text (`Base::accent_ink`).
fn base(scheme: &Scheme) -> Base {
    let own = Base::own(scheme.is_dark());
    let accent_ink = scheme.accent_ink.map(hsla).or_else(|| {
        scheme
            .selection
            .filter(|(ground, _)| Some(eight_bit(*ground)) == scheme.accent.map(eight_bit))
            .map(|(_, ink)| hsla(ink))
    });
    Base {
        dark: scheme.is_dark(),
        bg: hsla(scheme.bg),
        surface: hsla(scheme.surface),
        text: hsla(scheme.text),
        text_muted: scheme.text_muted.map(hsla),
        zebra: scheme.zebra.map(hsla),
        border: scheme.border.map(hsla),
        outline: scheme.outline.map(hsla),
        accent: scheme.accent.map_or(own.accent, hsla),
        accent_ink,
        selection: scheme.selection.map(|(bg, text)| (hsla(bg), hsla(text))),
        error: scheme.error.map_or(own.error, hsla),
        warning: scheme.warning.map_or(own.warning, hsla),
        success: scheme.success.map_or(own.success, hsla),
        terminal: scheme.terminal.map(|colors| colors.map(hsla)),
        sidebar: scheme.sidebar.map(hsla),
    }
}

/// The families the desktop names for its fonts, as read last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fonts {
    pub interface: Option<String>,
    pub document: Option<String>,
    pub monospace: Option<String>,
}

/// What a font that says Automatic takes from the desktop (`fonts.rs`):
/// its fonts as Fonts from reads them (`ui.fonts_from`), nothing for
/// Skwir's own.
pub fn fonts(settings: &Settings) -> Fonts {
    chosen(settings)
        .map(|chosen| Fonts {
            interface: chosen.interface,
            document: chosen.document,
            monospace: chosen.monospace,
        })
        .unwrap_or_default()
}

/// Where the fonts a font setting's Automatic writes in, and their sizes,
/// are read (`ui.fonts_from`, ADR-117): Automatic (the desktop's own,
/// then GTK's, then Qt's; macOS's or Windows' own fonts), skwir's own, or
/// GTK's or Qt's alone where they are read apart
/// (`desktop_style::TOOLKITS`). The colors' are a `ColorSource`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Automatic,
    Own,
    Gtk,
    Qt,
}

impl Source {
    /// The choices this system offers: GTK and Qt where they are read
    /// apart, named as they name themselves.
    pub fn choices() -> Vec<(&'static str, Words)> {
        let mut choices = vec![
            ("auto", crate::settings::automatic()),
            (
                OWN,
                words!(
                    style_own = "Skwir's own",
                    note = "A choice of Fonts from: skwir's own fonts, Inter and JetBrains Mono, rather than the desktop's."
                ),
            ),
        ];
        if skwir_platform::desktop_style::TOOLKITS {
            choices.extend([
                ("gtk", Words::as_written("GTK")),
                ("qt", Words::as_written("Qt")),
            ]);
        }
        choices
    }

    /// What the setting `key` chooses; a toolkit this system does not read
    /// apart (a settings file brought from Linux) is Automatic.
    pub fn chosen(settings: &Settings, key: &str) -> Self {
        let toolkits = skwir_platform::desktop_style::TOOLKITS;
        match settings.get::<String>(key).as_deref() {
            Some(OWN) => Source::Own,
            Some("gtk") if toolkits => Source::Gtk,
            Some("qt") if toolkits => Source::Qt,
            _ => Source::Automatic,
        }
    }

    /// What Fonts from chooses.
    pub fn of_fonts(settings: &Settings) -> Self {
        Self::chosen(settings, crate::settings::FONTS_FROM_KEY)
    }

    /// What the source's Automatic read, as its choices name it: GTK's
    /// (the portal's are GTK's), Qt's, or the desktop's own by its name
    /// (`Plasma`); empty when nothing was.
    pub fn now(from: Option<&Read>) -> String {
        match from {
            Some(Read::Portal | Read::Gtk(_)) => "gtk".to_owned(),
            Some(Read::Qt(_)) => "qt".to_owned(),
            Some(Read::Desktop(name)) => name.clone().into_owned(),
            None => String::new(),
        }
    }
}

/// `ui.fonts_from`'s value for skwir's own, and `ui.colors_from`'s for
/// the Skwir palette (`palettes::SKWIR`).
pub const OWN: &str = "skwir";

/// Before `ui.fonts_from` stood apart, Desktop colors turned off gave
/// skwir's own fonts too: someone who turned it off keeps them, as
/// `Settings::rename` moves a value (the file says it at the next save;
/// until then this is done again at each start, to the same effect).
/// Called before `ui.fonts_from` is declared, so only a value stored
/// counts.
pub fn keep_own_fonts(settings: &Settings) {
    if settings.get::<bool>(DESKTOP_COLORS_KEY) == Some(false)
        && settings.text(crate::settings::FONTS_FROM_KEY).is_none()
    {
        settings.set(crate::settings::FONTS_FROM_KEY, OWN.into());
    }
}

/// Colors from replaced the Desktop colors switch: someone who turned it
/// off keeps skwir's own colors (`keep_own_fonts` read it first, for the
/// fonts). The switch's key is then forgotten, and named Colors from's for
/// `Settings::check`; a value it held is not moved, being a switch's.
pub fn keep_own_colors(settings: &Settings) {
    if settings.get::<bool>(DESKTOP_COLORS_KEY) == Some(false)
        && settings.text(COLORS_FROM_KEY).is_none()
    {
        settings.set(COLORS_FROM_KEY, OWN.into());
    }
    if settings.text(DESKTOP_COLORS_KEY).is_some() {
        settings.unset(DESKTOP_COLORS_KEY);
    }
    settings.rename(DESKTOP_COLORS_KEY, COLORS_FROM_KEY);
}

/// gpui's look as it was last given to `look_for`, and whether it changed
/// since skwir's own reading last told the look: gpui's answer, then the
/// newer.
struct GpuiSaid {
    look: Option<gpui::WindowAppearance>,
    newer: bool,
}

static GPUI_SAID: std::sync::Mutex<GpuiSaid> = std::sync::Mutex::new(GpuiSaid {
    look: None,
    newer: false,
});

/// The look the system prefers, as the theme's Automatic follows it
/// (`look_for`), from the look gpui's platform reads now
/// (`App::window_appearance`): one source for every window and caller. A
/// window's `appearance` is gpui's copy of it, taken again on a task of its
/// own after the platform's changed, a task each window: for a moment a
/// window and the platform, or two windows, say two looks, which the record
/// of what gpui said last would take for two answers, the look turned back
/// and forth.
pub fn appearance(cx: &gpui::App) -> gpui::WindowAppearance {
    look_for(cx.window_appearance())
}

/// The look the system prefers, from the look gpui reads now, `read`. The
/// newest live answer says it: gpui's, once it changes from what it was
/// when last given here (gpui's own reading of the portal on Linux, or the
/// look changed; gpui telling it again unchanged, as Wayland's decorations
/// make it, tells nothing), or skwir's own reading of the portal
/// (`DesktopStyle::dark`, `keep`). Before either, what the desktop said
/// when skwir last ran, kept for the first frame: on Linux gpui says Light
/// until its reading answers, after the first frame, and the look kept is
/// what lets that frame be dark (ADR-071, 8, amended 2026-12-06). A guess
/// kept from a desktop since turned the other way lasts until either
/// answers; a reading that no longer follows pins nothing (amended
/// 2026-12-07). Where what is newest says no look, gpui's. Whatever Colors
/// from says: the look is not the desktop's colors.
fn look_for(read: gpui::WindowAppearance) -> gpui::WindowAppearance {
    let newer = {
        let mut told = GPUI_SAID
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if told.look.is_some_and(|look| look != read) {
            told.newer = true;
        }
        told.look = Some(read);
        told.newer
    };
    if newer {
        return read;
    }
    match said().and_then(|said| said.dark) {
        Some(true) => gpui::WindowAppearance::Dark,
        Some(false) => gpui::WindowAppearance::Light,
        None => read,
    }
}

/// Where the colors were read while Colors from is Automatic (`Plasma`,
/// `GTK`): what its Automatic comes to (`settings::show_resolved`).
pub fn colors_source() -> Option<Read> {
    said().and_then(|said| said.colors_from)
}

/// Where Fonts from's Automatic reads the fonts (`Plasma`, `GTK`),
/// whatever it chooses: what its Automatic comes to
/// (`settings::show_resolved`).
pub fn fonts_source() -> Option<Read> {
    read(Source::Automatic).and_then(|fonts| fonts.from)
}

/// The fonts the desktop names as the settings choose to read them, with
/// their sizes and where they were read: none for skwir's own.
fn chosen(settings: &Settings) -> Option<skwir_platform::desktop_style::Fonts> {
    read(Source::of_fonts(settings))
}

/// The fonts `source` names, with their sizes and where they were read:
/// none for skwir's own.
fn read(source: Source) -> Option<skwir_platform::desktop_style::Fonts> {
    let said = said()?;
    match source {
        Source::Own => None,
        Source::Automatic => Some(skwir_platform::desktop_style::Fonts {
            from: said.fonts_from,
            interface: said.font,
            document: said.document_font,
            monospace: said.monospace_font,
            interface_px: said.font_px,
            monospace_px: said.monospace_px,
        }),
        Source::Gtk => said.gtk,
        Source::Qt => said.qt,
    }
}

/// What the desktop says of text sizes (ADR-117): the interface font's
/// size and the monospace font's, in pixels, and where they were read; and
/// its text scaling factor. Followed whatever fonts are chosen, as more
/// contrast is: how large text is written is a need, not a style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sizes {
    pub interface: Option<f32>,
    pub monospace: Option<f32>,
    pub from: Option<Read>,
    pub scaling: Option<f32>,
}

pub fn sizes(settings: &Settings) -> Sizes {
    let scaling = said()
        .and_then(|said| said.text_scaling)
        .map(|factor| factor as f32);
    // Skwir's own fonts are a look: written at the sizes Automatic reads.
    let fonts = read(match Source::of_fonts(settings) {
        Source::Own => Source::Automatic,
        source => source,
    });
    Sizes {
        interface: fonts.as_ref().and_then(|fonts| fonts.interface_px),
        monospace: fonts.as_ref().and_then(|fonts| fonts.monospace_px),
        // Where the interface's size was read: none when none was.
        from: fonts
            .filter(|fonts| fonts.interface_px.is_some())
            .and_then(|fonts| fonts.from),
        scaling,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use skwir_platform::desktop_style::TOOLKITS;

    fn app() -> (tempfile::TempDir, Arc<App>) {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        crate::settings::declare(&app);
        (tmp, app)
    }

    fn teal() -> DesktopStyle {
        DesktopStyle {
            accent: Some([0.1, 0.55, 0.5]),
            more_contrast: false,
            font: Some("Noto Sans".into()),
            document_font: Some("Noto Serif".into()),
            monospace_font: None,
            schemes: skwir_platform::desktop_style::Schemes::default(),
            ..DesktopStyle::default()
        }
    }

    fn channels(hex: u32) -> [f32; 3] {
        [16, 8, 0].map(|shift| f32::from(((hex >> shift) & 0xff) as u8) / 255.)
    }

    /// Breeze Light's colors, as `kdeglobals` names them.
    fn breeze() -> Scheme {
        Scheme {
            bg: channels(0xffffff),
            surface: channels(0xeff0f1),
            text: channels(0x232629),
            text_muted: Some(channels(0x707d8a)),
            zebra: Some(channels(0xf7f7f7)),
            border: None,
            outline: None,
            accent: Some(channels(0x3daee9)),
            selection: Some((channels(0x3daee9), channels(0xffffff))),
            error: Some(channels(0xda4453)),
            warning: Some(channels(0xf67400)),
            success: Some(channels(0x27ae60)),
            sidebar: None,
            accent_kept: false,
            accent_ink: None,
            terminal: None,
        }
    }

    fn with_scheme(light: Option<Scheme>, dark: Option<Scheme>) -> DesktopStyle {
        DesktopStyle {
            accent: None,
            schemes: skwir_platform::desktop_style::Schemes { light, dark },
            ..teal()
        }
    }

    /// A desktop colors file's `border` is a line drawn to be seen, 3:1
    /// (Mandara's `outline`): the lines between areas and a card's edge are
    /// made from it, as faint as Skwir's own, not drawn in it.
    #[test]
    fn a_line_drawn_to_be_seen_makes_lines_as_faint_as_skwir_s() {
        let ratio = crate::color::ratio;
        let scheme = Scheme {
            bg: channels(0xf3f8f8),
            surface: channels(0xe1eded),
            text: channels(0x0c2130),
            sidebar: Some(channels(0xeaf2f2)),
            border: None,
            outline: Some(channels(0x7e8e92)),
            ..breeze()
        };
        let own = Theme::derive(
            &base(&Scheme {
                outline: None,
                ..scheme.clone()
            }),
            Contrast::Normal,
        );
        let mut theme = Theme::derive(&base(&scheme), Contrast::Normal);
        let (outline, bg) = (hsla(channels(0x7e8e92)), theme.bg);
        assert!(ratio(outline, bg) > 3.);
        assert!((ratio(theme.border, bg) - ratio(own.border, bg)).abs() < 0.01);
        assert!(ratio(theme.border, bg) < 1.6, "as faint as Skwir's own");
        theme.as_cards();
        let edge = theme.card_edge.expect("outlined as cards");
        assert!(ratio(edge, theme.frame) < 1.6, "a card's edge faint too");
        // A field's edge is the outline as the desktop drew it, to be
        // seen; Skwir's own look draws its fields' edges in its lines.
        assert_eq!(theme.control_edge, outline);
        assert_eq!(own.control_edge, own.border);
        // More contrast asks for lines that are seen: the outline, guarded.
        let more = Theme::derive(&base(&scheme), Contrast::More);
        assert!(ratio(more.border, more.bg) >= 3.);
        assert!(ratio(more.control_edge, more.bg) >= 3.);
        // From the outline, moved as little as needed to read on the
        // chrome too.
        assert!(ratio(more.border, more.surface) >= 3. && ratio(more.border, more.bg) < 4.);
        // A dark look's alike: Omarchy's Tokyo Night, its `muted` 1.91:1.
        let night = Scheme {
            bg: channels(0x1a1b26),
            surface: channels(0x13141c),
            text: channels(0xa9b1d6),
            sidebar: None,
            border: None,
            outline: Some(channels(0x414868)),
            ..breeze()
        };
        let own_night = Theme::derive(
            &base(&Scheme {
                outline: None,
                ..night.clone()
            }),
            Contrast::Normal,
        );
        let theme_night = Theme::derive(&base(&night), Contrast::Normal);
        assert!(
            (ratio(theme_night.border, theme_night.bg) - ratio(own_night.border, own_night.bg))
                .abs()
                < 0.01
        );
        assert!(
            crate::color::luminance(theme_night.border) > crate::color::luminance(theme_night.bg)
        );
        // A faint line a desktop names as such stays as it is.
        let faint = Scheme {
            border: Some(channels(0xe4eaea)),
            ..scheme
        };
        assert_eq!(base(&faint).border, Some(hsla(channels(0xe4eaea))));
    }

    #[test]
    fn a_scheme_fills_its_look_its_contrast_guarded() {
        let (_tmp, app) = app();
        set(with_scheme(Some(breeze()), None));
        let desktop = colors(&app.settings);
        let theme = Theme::of(false, desktop);
        let scheme = breeze();
        assert_eq!(theme.bg, hsla(scheme.bg));
        assert_eq!(theme.surface, hsla(scheme.surface));
        assert_eq!(theme.text, hsla(scheme.text));
        assert_eq!(theme.zebra, hsla(scheme.zebra.unwrap()));
        // Breeze's selection, white on its blue, reads at 2.4:1: the fill
        // gives way, its text staying white (ADR-071, point 5). Its muted
        // text, its warning, its accent likewise.
        let ratio = crate::color::ratio;
        assert!(ratio(theme.selection_text, theme.selection_bg) >= 4.5);
        assert_eq!(theme.selection_text, gpui::white());
        for (name, fg) in [
            ("text", theme.text),
            ("text_muted", theme.text_muted),
            ("warning", theme.warning),
            ("error", theme.error),
            ("success", theme.success),
        ] {
            for ground in [theme.bg, theme.surface] {
                assert!(ratio(fg, ground) >= 4.5, "{name}");
            }
        }
        assert!(ratio(theme.accent, theme.bg) >= 3.);
        // What no scheme says is derived from it; what no desktop changes
        // is kept.
        assert_ne!(theme.hover, Theme::light().hover);
        assert_eq!(theme.tags, Theme::light().tags);

        // More contrast asked: the stricter guard on the same scheme.
        set(DesktopStyle {
            more_contrast: true,
            ..with_scheme(Some(breeze()), None)
        });
        let theme = Theme::of(false, colors(&app.settings));
        assert!(ratio(theme.text_muted, theme.surface) >= 7.);

        // Skwir's own: its colors, but for the contrast asked.
        set(with_scheme(Some(breeze()), None));
        app.settings.set(COLORS_FROM_KEY, OWN.into());
        assert_eq!(Theme::of(false, colors(&app.settings)), Theme::light());
    }

    #[test]
    fn a_scheme_is_its_look_s_and_automatic_takes_it() {
        use gpui::WindowAppearance::{Dark, Light};
        let (_tmp, app) = app();
        set(with_scheme(Some(breeze()), None));
        let desktop = colors(&app.settings);
        // The dark look forced: skwir's dark palette, wearing the scheme's
        // accent.
        let dark = Theme::of(true, desktop);
        assert_eq!(dark.bg, Theme::dark().bg);
        assert_ne!(dark.accent, Theme::dark().accent);
        assert_eq!(desktop.accent, Some(hsla(breeze().accent.unwrap())));
        // The other look drawn from this one (code kept in it) is that.
        assert_eq!(Theme::of(false, desktop).in_look(true).bg, dark.bg);

        // Automatic: the scheme's look, whatever the appearance says,
        // while it has one look's; the appearance when it has both.
        assert!(!Theme::look(None, &desktop, Dark));
        assert!(Theme::look(Some("dark"), &desktop, Light));
        let night = Scheme {
            bg: channels(0x141618),
            surface: channels(0x202326),
            text: channels(0xfcfcfc),
            ..breeze()
        };
        set(with_scheme(None, Some(night.clone())));
        assert!(Theme::look(Some("auto"), &colors(&app.settings), Light));
        set(with_scheme(Some(breeze()), Some(night.clone())));
        let both = colors(&app.settings);
        assert!(Theme::look(None, &both, Dark));
        assert!(!Theme::look(None, &both, Light));
        assert_eq!(Theme::of(true, both).bg, hsla(night.bg));
    }

    #[test]
    fn the_look_the_desktop_said_last_is_the_first_frame_s() {
        use gpui::WindowAppearance::{Dark, Light};
        let (_tmp, app) = app();
        // Nothing said yet: the window's appearance, as gpui reads it.
        assert_eq!(look_for(Light), Light);
        // Said dark when skwir last ran: dark from the first frame, though
        // gpui says Light until its own reading of the portal answers.
        let bytes = serde_json::to_vec(&DesktopStyle {
            dark: Some(true),
            ..DesktopStyle::default()
        })
        .unwrap();
        app.cache.namespace("ui").ours().put(KEPT, &bytes).unwrap();
        take_kept(&app);
        assert_eq!(look_for(Light), Dark);
        assert!(Theme::look(None, &colors(&app.settings), look_for(Light)));
        // Whatever Colors from says: the look is not the desktop's colors.
        app.settings.set(COLORS_FROM_KEY, OWN.into());
        assert!(Theme::look(None, &colors(&app.settings), look_for(Light)));
        // Then light read.
        said_now(
            &app,
            DesktopStyle {
                dark: Some(false),
                ..DesktopStyle::default()
            },
            None,
        );
        assert_eq!(look_for(Light), Light);
    }

    /// The look kept from the last run is a guess for the first frames:
    /// the newest live answer wins, the window's as gpui reads it (its look
    /// changing) or skwir's own reading saying a look anew, so a guess gone
    /// stale lasts until either answers, and a reading that stops following
    /// pins nothing.
    #[test]
    fn the_newest_answer_says_the_look() {
        use gpui::WindowAppearance::{Dark, Light};
        let (_tmp, app) = app();
        let look = |dark| DesktopStyle {
            dark,
            ..DesktopStyle::default()
        };
        // Dark when skwir last ran, light since: the window opens Light, as
        // gpui's does before its own reading, and the guess is worn.
        let bytes = serde_json::to_vec(&look(Some(true))).unwrap();
        app.cache.namespace("ui").ours().put(KEPT, &bytes).unwrap();
        take_kept(&app);
        assert_eq!(look_for(Light), Dark);
        // gpui's reading answers Light, as the window opened: nothing new.
        assert_eq!(look_for(Light), Dark);
        // Skwir's own reading says light: the guess ends.
        said_now(&app, look(Some(false)), None);
        assert_eq!(look_for(Light), Light);
        // The desktop turns dark, gpui telling it first: dark, and told
        // again unchanged (Wayland's decorations), dark still.
        assert_eq!(look_for(Dark), Dark);
        assert_eq!(look_for(Dark), Dark);
        // A reading begun before, of the fonts, says no look anew.
        said_now(
            &app,
            DesktopStyle {
                font: Some("Noto Sans".into()),
                ..look(Some(false))
            },
            None,
        );
        assert_eq!(look_for(Dark), Dark);
        // Skwir's reading says light anew: the newest, over the window's.
        said_now(&app, look(Some(true)), None);
        said_now(&app, look(Some(false)), None);
        assert_eq!(look_for(Dark), Light);
        // It reads no more; the window turns light, then dark: followed.
        assert_eq!(look_for(Light), Light);
        assert_eq!(look_for(Dark), Dark);
        // A reading that says no preference leaves the look to the window.
        said_now(&app, look(None), None);
        assert_eq!(look_for(Dark), Dark);
        assert_eq!(look_for(Light), Light);
    }

    /// A guess the window's first answer contradicts gives way to it: kept
    /// light, the window opening Light, then gpui's reading saying Dark.
    #[test]
    fn the_window_s_answer_ends_the_guess() {
        use gpui::WindowAppearance::{Dark, Light};
        let (_tmp, app) = app();
        let bytes = serde_json::to_vec(&DesktopStyle {
            dark: Some(false),
            ..DesktopStyle::default()
        })
        .unwrap();
        app.cache.namespace("ui").ours().put(KEPT, &bytes).unwrap();
        take_kept(&app);
        assert_eq!(look_for(Light), Light);
        assert_eq!(look_for(Dark), Dark);
        assert_eq!(look_for(Dark), Dark);
    }

    /// A reading that found the portal silent (at a login where it starts
    /// late) leaves what the portal alone says as it was said: the look
    /// kept from the last run, its accent and its contrast stay, and nothing
    /// changes, until a reading hears it.
    #[test]
    fn a_silent_portal_leaves_the_look_kept() {
        use gpui::WindowAppearance::{Dark, Light};
        let (_tmp, app) = app();
        let kept = DesktopStyle {
            dark: Some(true),
            more_contrast: true,
            ..teal()
        };
        let bytes = serde_json::to_vec(&kept).unwrap();
        app.cache.namespace("ui").ours().put(KEPT, &bytes).unwrap();
        take_kept(&app);
        assert_eq!(look_for(Light), Dark);
        let before = revision();
        said_now(
            &app,
            DesktopStyle {
                accent: None,
                more_contrast: false,
                dark: None,
                portal_unread: true,
                ..teal()
            },
            None,
        );
        assert_eq!(revision(), before, "nothing changed");
        assert_eq!(look_for(Light), Dark);
        let desktop = colors(&app.settings);
        assert_eq!(desktop.contrast, Contrast::More);
        assert_eq!(desktop.accent, teal().accent.map(hsla));
        // Heard at last: light.
        said_now(
            &app,
            DesktopStyle {
                dark: Some(false),
                ..teal()
            },
            None,
        );
        assert_eq!(look_for(Light), Light);
        assert_eq!(colors(&app.settings).contrast, Contrast::Normal);
    }

    #[test]
    fn the_system_s_accent_replaces_a_scheme_s_unless_it_is_the_same() {
        let (_tmp, app) = app();
        // Plasma's portal says the scheme's own accent: the scheme's
        // selection is kept.
        set(DesktopStyle {
            accent: breeze().accent,
            ..with_scheme(Some(breeze()), None)
        });
        let kept = colors(&app.settings).schemes.light.unwrap();
        assert!(kept.selection.is_some());
        // Another accent: worn, the selection derived from it.
        set(DesktopStyle {
            accent: Some([0.9, 0.3, 0.1]),
            ..with_scheme(Some(breeze()), None)
        });
        let desktop = colors(&app.settings);
        let replaced = desktop.schemes.light.unwrap();
        assert_eq!(replaced.accent, hsla([0.9, 0.3, 0.1]));
        assert_eq!(replaced.selection, None);
        assert_eq!(replaced.bg, hsla(breeze().bg), "the rest the scheme's");
        let theme = Theme::of(false, desktop);
        assert_ne!(theme.selection_bg, hsla(breeze().selection.unwrap().0));
    }

    /// An accent the user named in a sheet of their own over the theme is
    /// kept over the system's, with the scheme's selection, whether
    /// Automatic or GTK chose the scheme: as GTK's applications keep it.
    #[test]
    fn an_accent_the_user_named_is_kept_over_the_system_s() {
        use skwir_platform::desktop_style::{Colors, Schemes};
        let sheet = Scheme {
            accent: Some(channels(0x739fc9)),
            accent_kept: true,
            ..breeze()
        };
        let system = [0.9, 0.3, 0.1];
        let style = DesktopStyle {
            accent: Some(system),
            colors_from: Some(Read::gtk("GTK")),
            gtk_colors: Some(Colors {
                from: Some(Read::gtk("GTK")),
                schemes: Schemes {
                    light: Some(sheet.clone()),
                    dark: None,
                },
            }),
            qt_colors: None,
            ..with_scheme(Some(sheet), None)
        };
        for source in [ColorSource::Automatic, ColorSource::Gtk] {
            let desktop = colors_of(source, Some(&style));
            let kept = desktop.schemes.light.unwrap();
            assert_eq!(kept.accent, hsla(channels(0x739fc9)), "{source:?}");
            assert!(kept.selection.is_some(), "{source:?}: its own selection");
            assert_eq!(desktop.accent, Some(hsla(channels(0x739fc9))));
        }
        // Qt names none here: Skwir's colors wear the system's accent.
        let qt = colors_of(ColorSource::Qt, Some(&style));
        assert_eq!(qt.accent, Some(hsla(system)));
    }

    /// The colors a desktop writes for its applications (ADR-071, amended
    /// 2026-12-18) keep their accent over the system's, and the ink and
    /// terminal colors they name reach the look.
    #[test]
    fn a_desktop_s_colors_file_keeps_its_accent_ink_and_terminal() {
        let mut terminal = [channels(0x101010); 16];
        terminal[1] = channels(0xff8a80);
        let written = Scheme {
            accent: Some(channels(0xd4bbff)),
            accent_kept: true,
            accent_ink: Some(channels(0x3b2463)),
            terminal: Some(terminal),
            selection: None,
            ..breeze()
        };
        let style = DesktopStyle {
            accent: Some([0.9, 0.3, 0.1]),
            colors_from: Some(Read::desktop("Mandara")),
            ..with_scheme(Some(written), None)
        };
        let desktop = colors_of(ColorSource::Automatic, Some(&style));
        assert_eq!(desktop.accent, Some(hsla(channels(0xd4bbff))));
        let base = desktop.schemes.light.unwrap();
        assert_eq!(base.accent, hsla(channels(0xd4bbff)));
        assert_eq!(base.accent_ink, Some(hsla(channels(0x3b2463))));
        assert_eq!(
            base.terminal.map(|colors| colors[1]),
            Some(hsla(channels(0xff8a80)))
        );
        assert_eq!(base.selection, None, "derived from the accent");
    }

    /// Where a scheme's selection is its accent (Breeze's), the ink it
    /// names on the selection is the accent's too, and the two are drawn as
    /// one, white on the blue as Plasma draws them; an accent of its own
    /// (`AccentColor`), or the system's in its place, names none.
    #[test]
    fn a_selection_that_is_the_accent_lends_it_its_ink() {
        let (_tmp, app) = app();
        set(with_scheme(Some(breeze()), None));
        let desktop = colors(&app.settings);
        assert_eq!(
            desktop.schemes.light.and_then(|base| base.accent_ink),
            Some(gpui::white())
        );
        let theme = Theme::of(false, desktop);
        assert_eq!(theme.on_accent, gpui::white());
        assert_eq!(
            (theme.selection_bg, theme.selection_text),
            (theme.accent, theme.on_accent)
        );
        let own = Scheme {
            accent: Some(channels(0xe93d58)),
            ..breeze()
        };
        set(with_scheme(Some(own), None));
        let base = colors(&app.settings).schemes.light.unwrap();
        assert_eq!(base.accent_ink, None);
        set(DesktopStyle {
            accent: Some([0.9, 0.3, 0.1]),
            ..with_scheme(Some(breeze()), None)
        });
        let base = colors(&app.settings).schemes.light.unwrap();
        assert_eq!((base.accent_ink, base.selection), (None, None));
    }

    #[test]
    fn the_look_wears_the_desktop_s_accent_while_desktop_colors_is_on() {
        let (_tmp, app) = app();
        assert_eq!(
            colors(&app.settings),
            Desktop::default(),
            "nothing said yet"
        );
        let before = revision();
        assert!(set(teal()));
        assert!(!set(teal()), "the same again is no change");
        assert_eq!(revision(), before + 1);

        let accent = colors(&app.settings).accent.expect("the desktop's accent");
        let theme = Theme::of(false, colors(&app.settings));
        assert_eq!(theme.desktop.accent, Some(accent));
        assert_ne!(theme.accent, Theme::light().accent);
        // Its marks and its selection follow it; the tags keep theirs.
        assert_eq!(theme.band, theme.accent.opacity(0.14));
        assert_eq!(theme.term, theme.accent.opacity(0.18));
        assert_eq!(theme.tags, Theme::light().tags);
        // The other look, for code kept in it, wears it too.
        assert_eq!(theme.in_look(true).desktop, theme.desktop);

        app.settings.set(COLORS_FROM_KEY, OWN.into());
        assert_eq!(colors(&app.settings), Desktop::default());
        assert_eq!(Theme::of(false, colors(&app.settings)), Theme::light());
    }

    #[test]
    fn more_contrast_is_followed_whatever_the_colors_are_from() {
        let (_tmp, app) = app();
        app.settings.set(COLORS_FROM_KEY, OWN.into());
        set(DesktopStyle {
            more_contrast: true,
            ..teal()
        });
        let desktop = colors(&app.settings);
        assert_eq!(desktop.accent, None);
        assert_eq!(desktop.contrast, Contrast::More);
        let theme = Theme::of(false, desktop);
        assert!(crate::color::ratio(theme.text_muted, theme.bg) >= 7.);
    }

    #[test]
    fn the_desktop_s_fonts_are_lent_unless_skwir_s_own_are_chosen() {
        let (_tmp, app) = app();
        assert_eq!(fonts(&app.settings), Fonts::default(), "nothing said yet");
        set(teal());
        let lent = Fonts {
            interface: Some("Noto Sans".into()),
            document: Some("Noto Serif".into()),
            monospace: None,
        };
        assert_eq!(fonts(&app.settings), lent);
        // Colors from is the colors alone (ADR-117).
        app.settings.set(COLORS_FROM_KEY, OWN.into());
        assert_eq!(fonts(&app.settings), lent);
        app.settings
            .set(crate::settings::FONTS_FROM_KEY, OWN.into());
        assert_eq!(fonts(&app.settings), Fonts::default(), "skwir's own");
    }

    #[test]
    fn the_fonts_are_choices_of_their_own_not_under_the_colors_switch() {
        let (_tmp, app) = app();
        for key in [
            crate::settings::FONT_KEY,
            crate::settings::READING_FONT_KEY,
            crate::settings::CODE_FONT_KEY,
        ] {
            let spec = app.settings.spec(key).unwrap();
            assert_eq!(
                spec.kind,
                skwir_core::settings::SettingKind::Choice,
                "{key}"
            );
            assert!(spec.under.is_empty(), "{key}");
            assert!(!spec.restart_required, "{key}: a change shows at once");
            assert_eq!(
                spec.default,
                toml::Value::String(crate::settings::FONT_AUTO.into())
            );
        }
    }

    #[test]
    fn fonts_and_their_sizes_are_read_where_the_user_chose() {
        use skwir_platform::desktop_style::Fonts as Said;
        let (_tmp, app) = app();
        let px = |points: f32| points * 96. / 72.;
        set(DesktopStyle {
            font: Some("Noto Sans".into()),
            font_px: Some(px(10.)),
            fonts_from: Some(Read::gtk("GTK")),
            gtk: Some(Said {
                from: Some(Read::gtk("GTK")),
                interface: Some("Noto Sans".into()),
                interface_px: Some(px(10.)),
                ..Said::default()
            }),
            qt: Some(Said {
                from: Some(Read::qt("Qt (qt6ct)")),
                interface: Some("DejaVu Sans".into()),
                interface_px: Some(px(9.)),
                monospace: Some("Hack".into()),
                monospace_px: Some(px(10.)),
                ..Said::default()
            }),
            text_scaling: Some(1.25),
            ..DesktopStyle::default()
        });
        let choose = |value: &str| {
            app.settings
                .set(crate::settings::FONTS_FROM_KEY, value.into());
        };
        // Automatic: what the desktop's settings name first.
        assert_eq!(fonts(&app.settings).interface.as_deref(), Some("Noto Sans"));
        let automatic = sizes(&app.settings);
        assert_eq!(automatic.interface, Some(px(10.)));
        assert_eq!(automatic.from, Some(Read::gtk("GTK")));
        assert_eq!(automatic.scaling, Some(1.25));
        // Qt's alone, families and sizes, where the toolkits are read
        // apart; elsewhere Qt chosen (a file brought from Linux) is
        // Automatic.
        choose("qt");
        let qt_s = if TOOLKITS { "DejaVu Sans" } else { "Noto Sans" };
        assert_eq!(fonts(&app.settings).interface.as_deref(), Some(qt_s));
        if TOOLKITS {
            assert_eq!(fonts(&app.settings).monospace.as_deref(), Some("Hack"));
            let qt = sizes(&app.settings);
            assert_eq!((qt.interface, qt.monospace), (Some(px(9.)), Some(px(10.))));
            assert_eq!(qt.from, Some(Read::qt("Qt (qt6ct)")));
        } else {
            assert_eq!(sizes(&app.settings), automatic);
        }
        // Skwir's own colors are the colors alone: the fonts stay Qt's.
        app.settings.set(COLORS_FROM_KEY, OWN.into());
        assert_eq!(fonts(&app.settings).interface.as_deref(), Some(qt_s));
        // Skwir's own: its fonts, at the sizes Automatic reads, the
        // scaling followed too.
        choose(OWN);
        assert_eq!(fonts(&app.settings).interface, None);
        assert_eq!(sizes(&app.settings), automatic);
    }

    #[test]
    fn desktop_colors_turned_off_before_keeps_skwir_s_fonts() {
        use crate::settings::FONTS_FROM_KEY;
        // As a file of 0.3.0 says it, before the settings are declared.
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        app.settings
            .set(DESKTOP_COLORS_KEY, toml::Value::Boolean(false));
        keep_own_fonts(&app.settings);
        assert_eq!(Source::of_fonts(&app.settings), Source::Own);
        // Chosen since, it is never moved again: GTK's where the toolkits
        // are read apart, Automatic elsewhere (a file brought from Linux).
        app.settings.set(FONTS_FROM_KEY, "gtk".into());
        keep_own_fonts(&app.settings);
        assert_eq!(app.settings.text(FONTS_FROM_KEY).as_deref(), Some("gtk"));
        let gtk = if TOOLKITS {
            Source::Gtk
        } else {
            Source::Automatic
        };
        assert_eq!(Source::of_fonts(&app.settings), gtk);
        // Desktop colors left on: nothing moves.
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        keep_own_fonts(&app.settings);
        assert_eq!(app.settings.text(FONTS_FROM_KEY), None);
    }

    #[test]
    fn desktop_colors_turned_off_before_keeps_skwir_s_colors() {
        // As a file of 0.3.0 says it, before the settings are declared.
        let file = |desktop_colors: bool| {
            let tmp = tempfile::tempdir().unwrap();
            let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
            app.settings
                .set(DESKTOP_COLORS_KEY, toml::Value::Boolean(desktop_colors));
            keep_own_fonts(&app.settings);
            keep_own_colors(&app.settings);
            (tmp, app)
        };
        let (_tmp, off) = file(false);
        assert_eq!(
            ColorSource::chosen(&off.settings),
            ColorSource::Palette(palettes::SKWIR)
        );
        assert_eq!(Source::of_fonts(&off.settings), Source::Own);
        assert_eq!(off.settings.text(DESKTOP_COLORS_KEY), None, "forgotten");
        // Left on: Automatic, the switch forgotten, nothing moved into
        // Colors from.
        let (_tmp, on) = file(true);
        assert_eq!(on.settings.text(COLORS_FROM_KEY), None);
        assert_eq!(on.settings.text(DESKTOP_COLORS_KEY), None);
        // Chosen since, it is never moved again: Qt's where the toolkits
        // are read apart, Automatic elsewhere (a file brought from Linux).
        off.settings.set(COLORS_FROM_KEY, "qt".into());
        keep_own_colors(&off.settings);
        assert_eq!(off.settings.text(COLORS_FROM_KEY).as_deref(), Some("qt"));
        let qt = if TOOLKITS {
            ColorSource::Qt
        } else {
            ColorSource::Automatic
        };
        assert_eq!(ColorSource::chosen(&off.settings), qt);
    }

    /// Readings that overlap (macOS's, asked again at each activation) are
    /// worn in the order they were asked; what is worn is kept for the
    /// next start.
    #[test]
    fn a_reading_asked_earlier_and_ending_later_is_not_worn() {
        let (_tmp, app) = app();
        let accent = |a: f32| DesktopStyle {
            accent: Some([a, 0.5, 0.5]),
            ..DesktopStyle::default()
        };
        let before = revision();
        said_now(&app, accent(0.2), Some(2));
        assert!(revision() > before);
        said_now(&app, accent(0.1), Some(1));
        assert_eq!(said().and_then(|said| said.accent), Some([0.2, 0.5, 0.5]));
        let kept = app.cache.namespace("ui").ours().get(KEPT).expect("kept");
        let kept: DesktopStyle = serde_json::from_slice(&kept).unwrap();
        assert_eq!(kept.accent, Some([0.2, 0.5, 0.5]));
        // A follower's, in turn.
        said_now(&app, accent(0.3), None);
        assert_eq!(said().and_then(|said| said.accent), Some([0.3, 0.5, 0.5]));
    }

    #[test]
    fn a_palette_is_worn_whatever_the_desktop_says_with_its_own_accent() {
        let (_tmp, app) = app();
        app.settings.set(COLORS_FROM_KEY, "nord".into());
        let nord = palettes::by_id("nord").unwrap();
        // Nothing said: macOS, Windows, or before the desktop answers.
        let desktop = colors(&app.settings);
        assert_eq!(desktop.schemes.dark, nord.base(true));
        assert_eq!(Theme::of(true, desktop).bg, nord.base(true).unwrap().bg);
        // A scheme and an accent said: neither is worn; more contrast is.
        set(DesktopStyle {
            accent: Some([0.9, 0.3, 0.1]),
            more_contrast: true,
            ..with_scheme(Some(breeze()), None)
        });
        let desktop = colors(&app.settings);
        assert_eq!(desktop.schemes.light, nord.base(false));
        assert_eq!(desktop.contrast, Contrast::More);
        assert_eq!(desktop.accent, nord.base(false).map(|base| base.accent));
        // Its code theme is Default's while it is worn.
        assert_eq!(palette_code(&app.settings, true), Some("Nord"));
        app.settings.set(COLORS_FROM_KEY, "auto".into());
        assert_eq!(palette_code(&app.settings, true), None);
    }

    #[test]
    fn a_palette_of_one_look_takes_it_and_lends_its_accent_to_the_other() {
        use crate::palettes::Look;
        use gpui::WindowAppearance::Light;
        static NIGHT: Palette = Palette {
            id: "night",
            name: || skwir_core::words::Words::as_written("Night"),
            by: None,
            light: None,
            dark: Some(Look {
                bg: 0x101018,
                surface: 0x18181f,
                text: 0xe8e8f0,
                muted: None,
                accent: 0xc080ff,
                selection: None,
                error: 0xff6b6b,
                warning: 0xf2b84b,
                success: 0x6fcf7f,
                terminal: None,
                code: Some("Dracula"),
            }),
        };
        let desktop = colors_of(ColorSource::Palette(&NIGHT), None);
        assert!(Theme::look(None, &desktop, Light), "Automatic turns dark");
        assert!(!Theme::look(Some("light"), &desktop, Light));
        // Light forced: Skwir's light look, wearing the palette's accent.
        let light = Theme::of(false, desktop);
        assert_eq!(light.bg, Theme::light().bg);
        assert_ne!(light.accent, Theme::light().accent);
        assert_eq!(light.terminal, Theme::light().terminal);
        assert_eq!(NIGHT.code(false), None);
    }

    #[test]
    fn colors_from_offers_the_palettes_and_forgets_one_no_longer_offered() {
        let (_tmp, app) = app();
        let values: Vec<_> = ColorSource::choices()
            .into_iter()
            .map(|(source, _)| source.value())
            .collect();
        assert_eq!(values[0], "auto");
        for palette in &palettes::PALETTES {
            assert!(values.contains(&palette.id), "{}", palette.id);
        }
        let spec = app.settings.spec(COLORS_FROM_KEY).expect("declared");
        assert_eq!(spec.constraints.choices, values);
        app.settings.set(COLORS_FROM_KEY, "gone".into());
        assert_eq!(ColorSource::chosen(&app.settings), ColorSource::Automatic);
        app.settings.set(COLORS_FROM_KEY, OWN.into());
        assert_eq!(
            ColorSource::chosen(&app.settings),
            ColorSource::Palette(palettes::SKWIR)
        );
    }

    #[test]
    fn gtk_s_or_qt_s_colors_are_worn_when_chosen() {
        use skwir_platform::desktop_style::Colors;
        let (_tmp, app) = app();
        let night = Scheme {
            bg: channels(0x202020),
            surface: channels(0x303030),
            text: channels(0xf0f0f0),
            ..breeze()
        };
        set(DesktopStyle {
            colors_from: Some(Read::desktop("Plasma")),
            gtk_colors: Some(Colors {
                from: Some(Read::gtk("GTK")),
                schemes: skwir_platform::desktop_style::Schemes {
                    light: None,
                    dark: Some(night.clone()),
                },
            }),
            qt_colors: None,
            ..with_scheme(Some(breeze()), None)
        });
        let automatic = colors(&app.settings);
        assert!(automatic.schemes.light.is_some(), "Automatic's");
        app.settings.set(COLORS_FROM_KEY, "gtk".into());
        let gtk = colors(&app.settings);
        if TOOLKITS {
            assert!(gtk.schemes.light.is_none() && gtk.schemes.dark.is_some());
        } else {
            // Not read apart here (a file brought from Linux): Automatic.
            assert_eq!(gtk, automatic);
        }
        // Qt names none: skwir's colors, with the accent its scheme had not.
        app.settings.set(COLORS_FROM_KEY, "qt".into());
        if TOOLKITS {
            assert!(colors(&app.settings).schemes.light.is_none());
        } else {
            assert_eq!(colors(&app.settings), automatic);
        }
        assert_eq!(colors_source(), Some(Read::desktop("Plasma")));
        assert_eq!(Source::now(Some(&Read::desktop("Plasma"))), "Plasma");
        assert_eq!(Source::now(Some(&Read::qt("Qt (qt6ct)"))), "qt");
        assert_eq!(Source::now(Some(&Read::Portal)), "gtk");
        assert_eq!(Source::now(Some(&Read::gtk("GTK (GSettings)"))), "gtk");
    }
}
