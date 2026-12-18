//! What the user chose on their desktop for how applications look
//! (ADR-071): an accent, a preference for more contrast, a color scheme,
//! the families of its fonts (the interface's, documents', monospace:
//! ADR-073), and the hours its clock writes, where it keeps them apart
//! from its locale (ADR-139, 10). Skwir's own controls wear them; it
//! never imitates a desktop's palette.
//!
//! On Linux the accent and the contrast are the settings portal's
//! (`org.freedesktop.appearance`, over D-Bus). The color scheme is
//! Plasma's (`kde_scheme`: `kdeglobals`, followed as Plasma replaces it)
//! on Plasma, LXQt's palette on LXQt, Omarchy's theme where Omarchy's
//! session runs (`omarchy`), elsewhere the GTK3 theme the desktop names
//! with the user's own GTK sheet over it (`gtk_theme`: what a desktop
//! shell writes there), then the scheme of the Qt platform theme
//! `QT_QPA_PLATFORMTHEME` names (`qt_palette`: qt5ct, qt6ct, qtengine,
//! hyprqt6engine; Plasma's, `kde`, reading `kdeglobals` as Plasma's own
//! applications do); each file read followed as it is written or replaced,
//! and what it names followed where it names it now. The fonts are read where the
//! desktop keeps them (`desktop_settings`: `GSettings`, `kdeglobals`,
//! xfconf, LXQt's `lxqt.conf`), then GTK's (`settings.ini`, then the
//! portal's `org.gnome.desktop.interface`, which it answers outside GNOME
//! too), then Qt's (the platform theme's `QT_QPA_PLATFORMTHEME` names,
//! as its colors); a fontconfig alias among them (`Monospace`) is the family
//! fontconfig matches it to (`fonts::unalias`). Each font's size is read
//! with its family, from the same settings, and GTK's and Qt's fonts are
//! also said apart, for the user to choose (ADR-117). The hours are
//! GNOME's clock format (the portal's `clock-format`), read where the
//! desktop keeps GNOME's interface settings, whose file managers follow
//! it: elsewhere the portal answers `GSettings`' default though nothing
//! there sets it, and the locale says the hours (Plasma writes its time
//! format into `LC_TIME`).
//!
//! On macOS the interface font is the system's (San Francisco) at 13 px,
//! as its controls are written, and its colors those `AppKit` draws its own
//! windows in (`NSColor`'s, each look's as its appearance resolves them:
//! the accent the user chose, which its lists' selection follows, and
//! Increase contrast's appearances when it is on), and the hours its
//! 24-hour switch forces (`AppleICUForce24HourTime`,
//! `AppleICUForce12HourTime`). `AppKit` tells only its own windows of a
//! change, so they are read again when the window's look changes or it is
//! activated (`FOLLOWED`). On Windows the family it writes messages in
//! (`Segoe UI`), the Text size chosen in its Accessibility settings, the
//! accent (`UISettings`) and a contrast theme's colors (`GetSysColor`),
//! followed in the registry (`windows::style`); the hours of the user's
//! short time (`LOCALE_SSHORTTIME`, as Explorer's lists write a time),
//! read with them, are not followed on their own (`Control
//! Panel\International` is not watched). Windows names no other
//! colors: its own applications' are their toolkit's, which Skwir does
//! not copy (ADR-071, point 2).

use skwir_core::CancelToken;

/// Whether this system's colors are read (its scheme, its accent):
/// Linux's desktops', macOS's, Windows' accent and contrast themes
/// (ADR-071).
pub const COLORS: bool = cfg!(any(target_os = "linux", target_os = "macos", windows));

/// Whether `follow` follows what the system says by itself; where not
/// (macOS, whose notices of its colors reach only `AppKit`'s own windows),
/// the window reads it again (`read`) when its look changes or it is
/// activated.
pub const FOLLOWED: bool = !cfg!(target_os = "macos");

/// Whether this system's fonts and their sizes are read (ADR-117): Linux's
/// desktops, macOS's interface font, Windows' and its Text size.
pub const FONTS: bool = cfg!(any(target_os = "linux", target_os = "macos", windows));

/// Whether GTK's and Qt's settings are read apart, for the user to choose
/// (`Fonts`, `DesktopStyle::gtk` and `qt`): where both toolkits set
/// applications up, the free systems'.
pub const TOOLKITS: bool = cfg!(target_os = "linux");

/// A color as sRGB channels from 0 to 1.
pub type Rgb = [f32; 3];

/// What the desktop says of how applications look; `Default` when it
/// says nothing.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DesktopStyle {
    /// The accent the system names (the portal's), apart from any scheme.
    pub accent: Option<Rgb>,
    /// The desktop asks for more contrast.
    pub more_contrast: bool,
    /// The interface font's family (`Noto Sans`), without its size or
    /// style.
    pub font: Option<String>,
    /// The family documents are read in (GNOME's `document-font-name`).
    #[serde(default)]
    pub document_font: Option<String>,
    /// The monospace font's family (`monospace-font-name`, Plasma's
    /// `fixed`).
    #[serde(default)]
    pub monospace_font: Option<String>,
    /// The colors of the scheme the user chose, a look's each.
    #[serde(default)]
    pub schemes: Schemes,
    /// The interface font's size and the monospace font's, in pixels, as
    /// the settings that name `font` and `monospace_font` say them, and
    /// which settings those are (ADR-117).
    #[serde(default)]
    pub font_px: Option<f32>,
    #[serde(default)]
    pub monospace_px: Option<f32>,
    #[serde(default)]
    pub fonts_from: Option<Read>,
    /// The fonts GTK's settings name, and Qt's, each apart: what the user
    /// may choose to follow instead (`Fonts from`, ADR-117).
    #[serde(default)]
    pub gtk: Option<Fonts>,
    #[serde(default)]
    pub qt: Option<Fonts>,
    /// Which settings named `schemes` (`Plasma`, `GNOME`, `GTK`, `Qt
    /// (qt6ct)`), and GTK's colors and Qt's, each apart: what the user may
    /// choose to follow instead (`Colors from`, ADR-071).
    #[serde(default)]
    pub colors_from: Option<Read>,
    #[serde(default)]
    pub gtk_colors: Option<Colors>,
    #[serde(default)]
    pub qt_colors: Option<Colors>,
    /// The desktop's text scaling factor (GNOME's Large Text), where it
    /// names one.
    #[serde(default)]
    pub text_scaling: Option<f64>,
    /// The hours its clock writes (GNOME's clock format, macOS's 24-hour
    /// switch, Windows' short time), where it says so apart from its
    /// locale: `None` where it says nothing, the dates' locale writing
    /// them its way (`skwir_core::locale::set_hours`).
    #[serde(default)]
    pub hours: Option<skwir_core::locale::Hours>,
    /// The look the desktop prefers, where it says one: the portal's
    /// `color-scheme` (1 dark, 2 light; 0, no preference, says none). It is
    /// the window system's own answer, which gpui learns on Linux only
    /// after a window's first frame: kept with the rest, it lets the next
    /// start draw its first frame in the look the desktop prefers (ADR-071,
    /// 8, amended 2026-12-06, issue #35). `None` on macOS and Windows,
    /// whose look gpui reads as the window opens.
    #[serde(default)]
    pub dark: Option<bool>,
    /// The portal did not answer in time: what it alone says (`accent`,
    /// `more_contrast`, `dark`) is unread, not unsaid. A reading that found
    /// it silent (at a login where it starts late) keeps what was said of
    /// those before (`over`) until one hears it, as one does once it starts
    /// (ADR-071, 8, amended 2026-12-07).
    #[serde(default)]
    pub portal_unread: bool,
}

impl DesktopStyle {
    /// This reading, what it left unread (`portal_unread`) as `before`
    /// said it, where anything was said before: a portal silent at a
    /// reading changes nothing it says, the look kept for the first frame
    /// included.
    #[must_use]
    pub fn over(self, before: Option<&DesktopStyle>) -> DesktopStyle {
        match before {
            Some(before) if self.portal_unread => DesktopStyle {
                accent: before.accent,
                more_contrast: before.more_contrast,
                dark: before.dark,
                portal_unread: before.portal_unread,
                ..self
            },
            _ => self,
        }
    }
}

/// The hours a time format of Windows writes (`HH:mm`, `h:mm tt`): its
/// first hour's letter, `H` for 24, `h` for 12, outside a quoted
/// literal; none where it writes no hour.
#[cfg(any(windows, test))]
fn hours_written(format: &str) -> Option<skwir_core::locale::Hours> {
    use skwir_core::locale::Hours;
    let mut quoted = false;
    for c in format.chars() {
        match c {
            '\'' => quoted = !quoted,
            'H' if !quoted => return Some(Hours::TwentyFour),
            'h' if !quoted => return Some(Hours::Twelve),
            _ => {}
        }
    }
    None
}

/// Where a style was read: the desktop portal (GTK's settings, as it says
/// them), a toolkit's settings, or a desktop's own, each but the portal
/// shown by its name (`GTK (GSettings)`, `Qt (qt6ct)`, `Plasma`, `macOS`).
/// What reads it asks its kind, never its words.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Read {
    Portal,
    Gtk(std::borrow::Cow<'static, str>),
    Qt(std::borrow::Cow<'static, str>),
    Desktop(std::borrow::Cow<'static, str>),
}

impl Read {
    /// GTK's settings, by the name shown.
    pub const fn gtk(name: &'static str) -> Read {
        Read::Gtk(std::borrow::Cow::Borrowed(name))
    }

    /// Qt's settings, by the name shown.
    pub const fn qt(name: &'static str) -> Read {
        Read::Qt(std::borrow::Cow::Borrowed(name))
    }

    /// A desktop's own, by its name.
    pub const fn desktop(name: &'static str) -> Read {
        Read::Desktop(std::borrow::Cow::Borrowed(name))
    }

    /// What it is called, said where it is shown: a name as written, the
    /// portal in words.
    pub fn words(&self) -> skwir_core::words::Words {
        match self {
            Read::Portal => skwir_core::words!(
                desktop_style_portal = "the portal",
                note = "Where the desktop's fonts were read: the desktop portal (xdg-desktop-portal), placed where a desktop's or a toolkit's name goes (sizes read from the portal)."
            ),
            Read::Gtk(name) | Read::Qt(name) | Read::Desktop(name) => {
                skwir_core::words::Words::as_written(name.clone())
            }
        }
    }

    /// Its name as written, for logs and tests; the portal's is
    /// `portal`.
    pub fn name(&self) -> &str {
        match self {
            Read::Portal => "portal",
            Read::Gtk(name) | Read::Qt(name) | Read::Desktop(name) => name,
        }
    }
}

/// The fonts one source names: their families, the interface's and the
/// monospace font's sizes in pixels, and which source it is (`GTK`,
/// the portal, `Qt (qt6ct)`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Fonts {
    pub from: Option<Read>,
    #[serde(default)]
    pub interface: Option<String>,
    #[serde(default)]
    pub document: Option<String>,
    #[serde(default)]
    pub monospace: Option<String>,
    #[serde(default)]
    pub interface_px: Option<f32>,
    #[serde(default)]
    pub monospace_px: Option<f32>,
}

/// The colors one source names (GTK's theme, Qt's scheme), and which
/// source it is.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Colors {
    pub from: Option<Read>,
    #[serde(default)]
    pub schemes: Schemes,
}

/// The colors a desktop's scheme names for the base of a look (ADR-071,
/// point 4): what is read on (`bg`, `text`), chrome (`surface`), and what
/// it says of the rest, each `None` it does not say derived from these. A
/// color with transparency is laid over `bg`, as it would be drawn.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Scheme {
    pub bg: Rgb,
    pub surface: Rgb,
    pub text: Rgb,
    #[serde(default)]
    pub text_muted: Option<Rgb>,
    #[serde(default)]
    pub zebra: Option<Rgb>,
    /// The lines between areas, as faint as the desktop draws them (GTK's
    /// `borders`, a Mac's separator).
    #[serde(default)]
    pub border: Option<Rgb>,
    /// A line drawn to be seen, near 3:1 on the ground (a field's edge, a
    /// terminal's bright black): a desktop colors file's `border`,
    /// Omarchy's `muted`. Where `border` is `None`, the lines between
    /// areas are made from it, its hue kept, as faint as the look's own.
    #[serde(default)]
    pub outline: Option<Rgb>,
    #[serde(default)]
    pub accent: Option<Rgb>,
    /// The selection's background and its text.
    #[serde(default)]
    pub selection: Option<(Rgb, Rgb)>,
    #[serde(default)]
    pub error: Option<Rgb>,
    #[serde(default)]
    pub warning: Option<Rgb>,
    #[serde(default)]
    pub success: Option<Rgb>,
    /// The sidebar's own ground, where the scheme names one apart from
    /// its window's (libadwaita's `sidebar_bg_color`): the window's frame
    /// under its cards where it lies under what is read (ADR-071, amended
    /// 2026-11-08; ADR-123). The chrome stays `surface`.
    #[serde(default)]
    pub sidebar: Option<Rgb>,
    /// Whether its accent is kept over the accent the system names: one
    /// the user named themselves, in a sheet of their own over the theme
    /// (GTK 3's `gtk.css`, `gtk_theme::UserSheet`), as GTK's applications
    /// keep it (ADR-071, point 4, amended 2026-12-10), or one the desktop
    /// wrote for its applications (`desktop_colors`, amended 2026-12-18).
    #[serde(default, alias = "accent_is_users")]
    pub accent_kept: bool,
    /// The ink drawn on its accent, where the scheme names it apart from
    /// a selection (`desktop_colors`' `accent_text`).
    #[serde(default)]
    pub accent_ink: Option<Rgb>,
    /// The sixteen colors a terminal's programs name, where the scheme
    /// names them (`desktop_colors`' `terminal`).
    #[serde(default)]
    pub terminal: Option<[Rgb; 16]>,
}

impl Scheme {
    /// Whether it is a dark look's: its text lighter than what it is read
    /// on.
    pub fn is_dark(&self) -> bool {
        luminance(self.bg) < luminance(self.text)
    }
}

/// The schemes a desktop names, one a look at most: Plasma's is one look's,
/// a GTK3 theme may have a dark variant beside it (`gtk-dark.css`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Schemes {
    #[serde(default)]
    pub light: Option<Scheme>,
    #[serde(default)]
    pub dark: Option<Scheme>,
}

impl Schemes {
    /// Keep `scheme` as its look's, unless that look has one already.
    pub fn add(&mut self, scheme: Scheme) {
        let slot = if scheme.is_dark() {
            &mut self.dark
        } else {
            &mut self.light
        };
        if slot.is_none() {
            *slot = Some(scheme);
        }
    }

    /// The scheme of the look `dark` names.
    pub fn of(&self, dark: bool) -> Option<&Scheme> {
        if dark {
            self.dark.as_ref()
        } else {
            self.light.as_ref()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.light.is_none() && self.dark.is_none()
    }
}

/// `color`'s relative luminance (WCAG 2).
fn luminance(color: Rgb) -> f32 {
    let linear = color.map(|c| {
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

/// `color` (with its opacity, from 0 to 1) laid over `ground`, as it is
/// drawn: mixed in sRGB.
pub fn over(color: [f32; 4], ground: Rgb) -> Rgb {
    let a = color[3].clamp(0., 1.);
    [0, 1, 2].map(|i| (color[i] * a + ground[i] * (1. - a)).clamp(0., 1.))
}

/// The colors `AppKit` draws its own windows in, as one appearance resolves
/// them, as sRGB with their opacity: a list's ground (`controlBackground`),
/// the window's (`windowBackground`), labels and secondary labels,
/// separators, the second of the alternating rows, the accent, the
/// selection (`selectedContentBackground`) and its text, and the system's
/// red, orange and green.
#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug)]
struct SystemColors {
    ground: [f32; 4],
    chrome: [f32; 4],
    text: [f32; 4],
    secondary_text: [f32; 4],
    separator: [f32; 4],
    alternate_row: Option<[f32; 4]>,
    accent: [f32; 4],
    selection: [f32; 4],
    selection_text: [f32; 4],
    red: [f32; 4],
    orange: [f32; 4],
    green: [f32; 4],
}

/// macOS's colors as the base of a look: its translucent labels and
/// lines laid over the ground, as they are drawn; the ground taken opaque.
#[cfg(any(target_os = "macos", test))]
fn system_scheme(colors: &SystemColors) -> Scheme {
    let bg = [colors.ground[0], colors.ground[1], colors.ground[2]];
    let on = |color: [f32; 4]| over(color, bg);
    let selection = on(colors.selection);
    Scheme {
        bg,
        surface: on(colors.chrome),
        text: on(colors.text),
        text_muted: Some(on(colors.secondary_text)),
        zebra: colors.alternate_row.map(on),
        border: Some(on(colors.separator)),
        outline: None,
        accent: Some(on(colors.accent)),
        selection: Some((selection, over(colors.selection_text, selection))),
        error: Some(on(colors.red)),
        warning: Some(on(colors.orange)),
        success: Some(on(colors.green)),
        sidebar: None,
        accent_kept: false,
        accent_ink: None,
        terminal: None,
    }
}

/// A Windows contrast theme as the base of a look (ADR-071, point 4), from
/// its system colors (`windows::style::contrast_colors`, `0x00BBGGRR`):
/// the window's ground and text, a button's face as the chrome, text
/// grayed, the highlight as the accent and the selection. Its outcomes
/// are derived: a contrast theme names none.
#[cfg(any(windows, test))]
fn contrast_scheme(
    [
        window,
        window_text,
        face,
        gray_text,
        highlight,
        highlight_text,
    ]: [u32; 6],
) -> Scheme {
    let rgb =
        |color: u32| [0, 8, 16].map(|shift| f32::from(((color >> shift) & 0xff) as u8) / 255.);
    Scheme {
        bg: rgb(window),
        surface: rgb(face),
        text: rgb(window_text),
        text_muted: Some(rgb(gray_text)),
        zebra: None,
        border: Some(rgb(window_text)),
        outline: None,
        accent: Some(rgb(highlight)),
        selection: Some((rgb(highlight), rgb(highlight_text))),
        error: None,
        warning: None,
        success: None,
        sidebar: None,
        accent_kept: false,
        accent_ink: None,
        terminal: None,
    }
}

/// What the desktop says now. It asks the session's bus and may run a
/// desktop's settings program: on a worker.
pub fn read() -> DesktopStyle {
    imp::read()
}

/// What the desktop says of its fonts alone (their families, sizes and
/// sources, GTK's and Qt's apart, the text scaling), its colors left
/// unread: for what writes in its fonts and wears none of its colors (a
/// print). On a worker, as `read`.
pub fn read_fonts() -> DesktopStyle {
    imp::read_fonts()
}

/// What the desktop says, then what it says each time it changes:
/// `changed` is called from a thread of its own, at once and on each
/// change, until `stop`. The session's bus ended (started again), what it
/// says is read again once it is back, and followed there. The thread
/// waits on the bus between changes, on a timer only to connect again
/// while the bus is gone.
pub fn follow(changed: impl FnMut(DesktopStyle) + Send + 'static, stop: CancelToken) {
    imp::follow(changed, stop);
}

/// The family of a font as Pango describes it (`Noto Sans Bold 10`,
/// `Cantarell, Noto Sans 11`): the first family named, without the size
/// or the style that follow it.
pub fn pango_family(description: &str) -> Option<String> {
    // Pango's words for a style, a weight, a stretch or a variant.
    const STYLE: &[&str] = &[
        "normal",
        "roman",
        "oblique",
        "italic",
        "small-caps",
        "all-small-caps",
        "petite-caps",
        "all-petite-caps",
        "unicase",
        "title-caps",
        "thin",
        "ultra-light",
        "extra-light",
        "light",
        "semi-light",
        "demi-light",
        "book",
        "regular",
        "medium",
        "semi-bold",
        "demi-bold",
        "bold",
        "ultra-bold",
        "extra-bold",
        "heavy",
        "black",
        "ultra-black",
        "extra-black",
        "ultra-heavy",
        "extra-heavy",
        "ultra-condensed",
        "extra-condensed",
        "condensed",
        "semi-condensed",
        "semi-expanded",
        "expanded",
        "extra-expanded",
        "ultra-expanded",
    ];
    let mut words: Vec<&str> = description.split_whitespace().collect();
    if words
        .last()
        .is_some_and(|w| w.trim_end_matches("px").parse::<f32>().is_ok())
    {
        words.pop();
    }
    while words
        .last()
        .is_some_and(|w| STYLE.contains(&w.to_ascii_lowercase().as_str()))
    {
        words.pop();
    }
    let families = words.join(" ");
    let first = families.split(',').next()?.trim();
    (!first.is_empty()).then(|| first.to_owned())
}

/// The size of a font as Pango describes it, in pixels: its last word,
/// in points (`Noto Sans 10`: 13.3 px at 96 dpi) or pixels (`Sans 12px`).
pub fn pango_size(description: &str) -> Option<f32> {
    let last = description.split_whitespace().last()?;
    let (number, pixels) = match last.strip_suffix("px") {
        Some(number) => (number, true),
        None => (last, false),
    };
    let size: f32 = number.parse().ok()?;
    (size > 0. && size.is_finite()).then(|| if pixels { size } else { points(size) })
}

/// A size in points, in pixels at 96 dpi: as the desktops draw it, before
/// the display's scale.
fn points(size: f32) -> f32 {
    size * 96. / 72.
}

/// A font as Qt writes it, unquoted; `None` for one an old qt5ct wrote
/// as Qt's binary form (`@Variant(…)`), which names nothing read here:
/// qt5ct writes it again as text when its fonts are next saved.
fn qt_written(font: &str) -> Option<&str> {
    let font = font.trim().trim_matches('"');
    (!font.starts_with("@Variant(")).then_some(font)
}

/// The family of a font as Qt writes it in `kdeglobals` (`Noto
/// Sans,10,-1,5,400,0,0,0,0,0`), quoted or not.
pub fn qt_family(font: &str) -> Option<String> {
    let family = qt_written(font)?.split(',').next()?.trim();
    (!family.is_empty()).then(|| family.to_owned())
}

/// The size of a font as Qt writes it, in pixels: its points (the second
/// field), else its pixels (the third) where the points say -1.
pub fn qt_size(font: &str) -> Option<f32> {
    let mut fields = qt_written(font)?.split(',').skip(1);
    let points_said: f32 = fields.next()?.trim().parse().ok()?;
    if points_said > 0. {
        return Some(points(points_said));
    }
    let pixels: f32 = fields.next()?.trim().parse().ok()?;
    (pixels > 0.).then_some(pixels)
}

/// The `Xft.dpi` X11's resources name (`xrdb -query`'s text).
#[cfg(any(target_os = "linux", test))]
fn xft_dpi(resources: &str) -> Option<f64> {
    resources.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        let dpi: f64 = (name.trim() == "Xft.dpi")
            .then(|| value.trim().parse().ok())
            .flatten()?;
        (dpi > 0. && dpi.is_finite()).then_some(dpi)
    })
}

/// Whether a window scaled by `dpi` / 96 is scaled by the text scaling
/// `factor` already: its scale the factor times a whole scale (1, 2), as
/// GNOME's settings daemon writes `Xft.dpi` (rounded to a whole dpi).
#[cfg(any(target_os = "linux", test))]
fn scales_text(dpi: f64, factor: f64) -> bool {
    let whole = dpi / 96. / factor;
    (factor - 1.).abs() > 0.01 && whole > 0.98 && (whole - whole.round()).abs() < 0.02
}

#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;

    use skwir_core::CancelToken;
    use skwir_core::locale::Hours;
    use zbus::blocking::Connection;
    use zbus::zvariant::{OwnedValue, Value};

    use super::{DesktopStyle, Schemes};
    use crate::desktop_settings::{self as desktop, Chosen, QtTheme};

    const DESTINATION: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const SETTINGS: &str = "org.freedesktop.portal.Settings";
    const APPEARANCE: &str = "org.freedesktop.appearance";
    /// The look the desktop prefers, of `APPEARANCE` (`DesktopStyle::dark`).
    const COLOR_SCHEME: &str = "color-scheme";
    const INTERFACE: &str = "org.gnome.desktop.interface";
    /// How long Plasma's writes of `kdeglobals` are let settle before it
    /// is read again: choosing a scheme writes it more than once.
    const SETTLE: Duration = Duration::from_millis(200);

    /// The portal asked on a connection of the reading's own
    /// (`Own::asking`).
    pub(super) fn read() -> DesktopStyle {
        read_from(TheDesktop.asking(None).as_ref(), &TheDesktop)
    }

    pub(super) fn read_fonts() -> DesktopStyle {
        read_parts(TheDesktop.asking(None).as_ref(), &TheDesktop, false)
    }

    pub(super) fn follow(changed: impl FnMut(DesktopStyle) + Send + 'static, stop: CancelToken) {
        let thread = std::thread::Builder::new()
            .name("skwir-desktop-style".into())
            .spawn(move || follow_on(crate::bus::session, Arc::new(TheDesktop), changed, &stop));
        if let Err(error) = thread {
            tracing::debug!("the desktop's style is not followed: {error}");
        }
    }

    /// The fonts a source names, each a family, the interface's and the
    /// monospace font's with their sizes in pixels, and the source.
    #[derive(Clone, Debug, Default)]
    pub(super) struct Named {
        pub(super) interface: Option<String>,
        pub(super) document: Option<String>,
        pub(super) monospace: Option<String>,
        pub(super) interface_px: Option<f32>,
        pub(super) monospace_px: Option<f32>,
        pub(super) from: Option<super::Read>,
    }

    impl Named {
        /// Each font as this names it, else as `other` does, a size with
        /// its family; the source the interface's.
        pub(super) fn or(self, other: Named) -> Named {
            let mut named = self;
            if named.interface.is_none() {
                named.interface = other.interface;
                named.interface_px = other.interface_px;
                named.from = other.from;
            }
            if named.document.is_none() {
                named.document = other.document;
            }
            if named.monospace.is_none() {
                named.monospace = other.monospace;
                named.monospace_px = other.monospace_px;
            }
            named
        }

        fn names_any(&self) -> bool {
            self.interface.is_some() || self.document.is_some() || self.monospace.is_some()
        }

        /// Apart, as the user may choose it: its families as fontconfig
        /// matches them.
        fn apart(&self) -> Option<super::Fonts> {
            self.names_any().then(|| super::Fonts {
                from: self.from.clone(),
                interface: self.interface.as_deref().map(crate::fonts::unalias),
                document: self.document.as_deref().map(crate::fonts::unalias),
                monospace: self.monospace.as_deref().map(crate::fonts::unalias),
                interface_px: self.interface_px,
                monospace_px: self.monospace_px,
            })
        }
    }

    /// The colors a source names, a look's each, and the source.
    #[derive(Clone, Debug, Default)]
    pub(super) struct Painted {
        pub(super) schemes: Schemes,
        pub(super) from: Option<super::Read>,
    }

    impl Painted {
        /// One scheme, said by `from`.
        pub(super) fn one(scheme: Option<super::Scheme>, from: super::Read) -> Painted {
            let mut schemes = Schemes::default();
            if let Some(scheme) = scheme {
                schemes.add(scheme);
            }
            Painted {
                schemes,
                from: Some(from),
            }
        }

        /// These colors where they name any, else `other`'s; none, from no
        /// source, when neither names any: a source that named nothing is
        /// never said to be where the colors come from.
        pub(super) fn or(self, other: Painted) -> Painted {
            match (self.schemes.is_empty(), other.schemes.is_empty()) {
                (false, _) => self,
                (true, false) => other,
                (true, true) => Painted::default(),
            }
        }

        /// Apart, as the user may choose it.
        fn apart(&self) -> Option<super::Colors> {
            (!self.schemes.is_empty()).then(|| super::Colors {
                from: self.from.clone(),
                schemes: self.schemes.clone(),
            })
        }
    }

    /// What the desktop's own settings and files say beside the portal,
    /// read again at each change.
    pub(super) trait Own: Send + Sync + 'static {
        /// The fonts its settings name.
        fn fonts(&self) -> Named;
        /// The fonts GTK's `settings.ini` names.
        fn gtk_fonts(&self) -> Named {
            Named::default()
        }
        /// The fonts Qt's applications are given where they are not the
        /// desktop's own (`qt_is_own`): the platform theme's
        /// (`desktop::qt_theme`).
        fn qt_fonts(&self) -> Named {
            Named::default()
        }
        /// Whether GTK's applications here draw through Wayland: there GTK
        /// takes its settings from the settings portal (else `GSettings`)
        /// before `settings.ini`, as GTK 3's and 4's Wayland backends do;
        /// on X11 without an XSETTINGS daemon, from `settings.ini`.
        fn wayland(&self) -> bool {
            std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty())
        }
        /// Whether the desktop keeps GNOME's interface settings (GNOME,
        /// Budgie, Pantheon), whose clock format (`clock-format`) its
        /// clock and its file manager follow. Elsewhere the portal's GTK
        /// backend answers it all the same, `GSettings`' default where
        /// nothing set it, and the hours are the locale's.
        fn keeps_gnome_clock(&self) -> bool {
            false
        }
        /// The connection a reading asks the portal on, `listened` being
        /// the one its changes are followed on: a test's portal there. The
        /// desktop's opens one of its own, with a call timeout, closed once
        /// the reading is done: the shared connection has none, and a call
        /// there to a portal that hangs waits for good (AGENTS.md).
        fn asking(&self, listened: Option<&Connection>) -> Option<Connection> {
            listened.cloned()
        }
        /// The `Xft.dpi` X11's resources named when this program started,
        /// which gpui's X11 backend takes as the window's scale (`Xft.dpi`
        /// / 96, read once at its start) unless `GPUI_X11_SCALE_FACTOR`
        /// names one; `None` on Wayland, where the compositor gives the
        /// scale, or where nothing names one.
        fn window_dpi(&self) -> Option<f64> {
            None
        }
        /// The colors the desktop wrote for its applications
        /// (`desktop_colors`): read first under Automatic, whatever the
        /// desktop the session names (Mandara runs over Plasma's window manager too).
        fn desktop_colors(&self) -> Painted {
            Painted::default()
        }
        /// The colors its own settings name: Plasma's scheme, LXQt's
        /// palette, the GTK3 theme GNOME's, MATE's, Cinnamon's or Xfce's
        /// settings name, read by `theme`, or Omarchy's theme.
        fn own_colors(&self, theme: &dyn Fn(&str) -> Schemes) -> Painted;
        /// The GTK3 theme GTK's own settings name (`settings.ini`, GTK 3's
        /// before GTK 4's, as the themes read are GTK 3's).
        fn gtk_theme(&self) -> Option<String> {
            None
        }
        /// The fonts GNOME's `GSettings` schema names (its defaults where
        /// unset), which GTK reads on Wayland when the portal names none.
        fn gsettings_fonts(&self) -> Named {
            Named::default()
        }
        /// The GTK theme GNOME's `GSettings` schema names, as the fonts.
        fn gsettings_theme(&self) -> Option<String> {
            None
        }
        /// The GTK3 theme `GTK_THEME` forces on GTK's applications.
        fn forced_gtk_theme(&self) -> Option<String> {
            desktop::forced_gtk_theme()
        }
        /// Whether Qt's applications are given the desktop's own fonts and
        /// colors (Plasma's, LXQt's): read once, as its own.
        fn qt_is_own(&self) -> bool {
            false
        }
        /// The colors Qt's applications are given elsewhere: the scheme of
        /// the platform theme `QT_QPA_PLATFORMTHEME` names, Plasma's
        /// where it names Plasma's (`kde`).
        fn qt_colors(&self) -> Painted {
            Painted::default()
        }
        /// The colors of the GTK3 theme `name` with the user's own sheet
        /// laid over it, or of that sheet alone where `name` names no
        /// theme read (`gtk_theme::schemes`).
        fn theme(&self, name: &str) -> Schemes {
            crate::gtk_theme::schemes(
                name,
                &crate::gtk_theme::folders(),
                crate::gtk_theme::UserSheet::this_user().as_ref(),
            )
        }
        /// The files it says a change in by writing or replacing them
        /// (Plasma's `kdeglobals`, LXQt's `lxqt.conf`, the Qt platform
        /// theme's settings and the scheme they name, GTK's `settings.ini`,
        /// the user's GTK sheets and what they import, the folder of
        /// Omarchy's theme), each followed in its folder: asked again
        /// before each reading, as what a file names may have moved.
        fn followed(&self) -> Vec<PathBuf>;
    }

    /// This session's desktop.
    struct TheDesktop;

    impl Own for TheDesktop {
        fn fonts(&self) -> Named {
            own_fonts()
        }

        fn keeps_gnome_clock(&self) -> bool {
            desktop::chosen() == Some(Chosen::GSettings(INTERFACE))
        }

        fn asking(&self, _: Option<&Connection>) -> Option<Connection> {
            zbus::blocking::connection::Builder::session()
                .map(|builder| builder.method_timeout(PATIENCE))
                .and_then(zbus::blocking::connection::Builder::build)
                .inspect_err(|error| tracing::debug!("the portal is not asked: {error}"))
                .ok()
        }

        fn window_dpi(&self) -> Option<f64> {
            // Read once, as gpui reads it once, when the window's scale is
            // made: a later change moves the resource, not that scale.
            static AT_START: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
            *AT_START.get_or_init(|| {
                let set =
                    |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
                if self.wayland() || !set("DISPLAY") || set("GPUI_X11_SCALE_FACTOR") {
                    return None;
                }
                desktop::printed(std::path::Path::new("xrdb"), &["-query"])
                    .and_then(|resources| super::xft_dpi(&resources))
            })
        }

        fn gtk_fonts(&self) -> Named {
            let named = desktop::gtk_settings("gtk-font-name");
            let named = named.first();
            Named {
                interface: named.and_then(|name| super::pango_family(name)),
                interface_px: named.and_then(|name| super::pango_size(name)),
                from: Some(super::Read::gtk("GTK")),
                ..Named::default()
            }
        }

        fn qt_fonts(&self) -> Named {
            qt_fonts()
        }

        fn desktop_colors(&self) -> Painted {
            crate::desktop_colors::read()
                .map(|written| Painted {
                    from: Some(written.read()),
                    schemes: written.schemes,
                })
                .unwrap_or_default()
        }

        fn own_colors(&self, theme: &dyn Fn(&str) -> Schemes) -> Painted {
            own_colors(theme)
        }

        fn gtk_theme(&self) -> Option<String> {
            desktop::gtk_settings("gtk-theme-name").pop()
        }

        fn gsettings_fonts(&self) -> Named {
            let [interface, document, monospace] =
                FONT_KEYS.map(|key| desktop::gsettings(INTERFACE, key));
            Named {
                interface: interface.as_deref().and_then(super::pango_family),
                interface_px: interface.as_deref().and_then(super::pango_size),
                document: document.as_deref().and_then(super::pango_family),
                monospace: monospace.as_deref().and_then(super::pango_family),
                monospace_px: monospace.as_deref().and_then(super::pango_size),
                from: Some(super::Read::gtk("GTK (GSettings)")),
            }
        }

        fn gsettings_theme(&self) -> Option<String> {
            desktop::gsettings(INTERFACE, "gtk-theme")
        }

        fn qt_is_own(&self) -> bool {
            matches!(desktop::chosen(), Some(Chosen::Kde | Chosen::Lxqt))
        }

        fn qt_colors(&self) -> Painted {
            match desktop::qt_theme() {
                Some(QtTheme::Settings(settings)) => Painted::one(
                    crate::qt_palette::of_settings(
                        &settings,
                        skwir_core::os_path::home().as_deref(),
                    ),
                    qt_source(settings.program),
                ),
                Some(QtTheme::Kde) => Painted::one(crate::kde_scheme::read(), qt_source("kde")),
                None => Painted::default(),
            }
        }

        fn followed(&self) -> Vec<PathBuf> {
            let Some(config) = crate::xdg::config_home() else {
                return Vec::new();
            };
            let home = skwir_core::os_path::home();
            let desktop = match desktop::chosen() {
                Some(Chosen::Kde) => crate::kde_scheme::user_file(),
                Some(Chosen::Lxqt) => Some(config.join("lxqt/lxqt.conf")),
                _ => None,
            };
            let mut files: Vec<PathBuf> = desktop
                .into_iter()
                .chain(
                    [
                        "qt5ct/qt5ct.conf",
                        "qt6ct/qt6ct.conf",
                        "gtk-3.0/settings.ini",
                        "gtk-4.0/settings.ini",
                    ]
                    .map(|file| config.join(file)),
                )
                .collect();
            // The scheme a Qt platform theme names, which a shell writes
            // again in its place (Noctalia's for qt6ct, Caelestia's for
            // qtengine), and the settings that name it; Plasma's
            // `kdeglobals` where Plasma's platform theme reads it outside
            // Plasma (Mandara merges its scheme there).
            if !self.qt_is_own() {
                match desktop::qt_theme() {
                    Some(QtTheme::Settings(settings)) => {
                        files.extend(crate::qt_palette::scheme_path(&settings, home.as_deref()));
                        files.push(settings.path);
                    }
                    Some(QtTheme::Kde) => files.extend(crate::kde_scheme::user_file()),
                    None => {}
                }
            }
            // The user's GTK sheets and the files they import, which a shell
            // writes again (Noctalia's `noctalia.css`, Dux Shell's
            // `dank-colors.css`).
            if let Some(sheet) = crate::gtk_theme::UserSheet::this_user() {
                files.extend(sheet.files());
            }
            // The colors the desktop writes for its applications, put in
            // place whole in the session's runtime folder: the folder's
            // other names (sockets) wake the watcher, never a reading.
            files.extend(crate::desktop_colors::path());
            // Omarchy's theme, which it puts in place whole.
            if crate::omarchy::is_session()
                && let Some(home) = &home
            {
                files.extend(crate::omarchy::themes(home));
            }
            files
        }
    }

    /// The portal's keys of the fonts, in `INTERFACE`.
    const FONT_KEYS: [&str; 3] = ["font-name", "document-font-name", "monospace-font-name"];
    /// The other keys of `INTERFACE` read (`read_from`), each followed as
    /// the fonts are: the GTK theme, the text scaling factor (GNOME's
    /// Large Text) and the clock's format (`Own::keeps_gnome_clock`).
    const INTERFACE_KEYS: [&str; 3] = ["gtk-theme", "text-scaling-factor", CLOCK_FORMAT];
    /// GNOME's 12- or 24-hour switch, `'12h'` or `'24h'`.
    const CLOCK_FORMAT: &str = "clock-format";

    /// The hours GNOME's clock format says.
    fn clock_hours(format: &str) -> Option<Hours> {
        match format {
            "12h" => Some(Hours::Twelve),
            "24h" => Some(Hours::TwentyFour),
            _ => None,
        }
    }

    /// What the desktop says: each font as `own` names it where the
    /// desktop keeps it, else as the portal on `bus` names it; its scheme
    /// as `own` finds it.
    pub(super) fn read_from(bus: Option<&Connection>, own: &dyn Own) -> DesktopStyle {
        read_parts(bus, own, true)
    }

    /// `read_from`, all but its fonts left unread unless `whole`: a reading
    /// for the fonts alone (`super::read_fonts`), no portal asked of its
    /// colors or its clock.
    pub(super) fn read_parts(bus: Option<&Connection>, own: &dyn Own, whole: bool) -> DesktopStyle {
        // A portal that did not answer in time is not asked again in this
        // reading: one wait at most (`Own::asking`).
        let silent = std::cell::Cell::new(false);
        let portal = |namespace: &str, key: &str| {
            let bus = bus.filter(|_| !silent.get())?;
            match portal_read(bus, namespace, key) {
                Answer::Said(value) => Some(value),
                Answer::Unsaid => None,
                Answer::Silent => {
                    tracing::debug!("the settings portal does not answer: read without it");
                    silent.set(true);
                    None
                }
            }
        };
        let portal_string = |namespace: &str, key: &str| {
            portal(namespace, key).and_then(|value| String::try_from(value).ok())
        };
        let [interface, document, monospace] = FONT_KEYS;
        // What the portal answers, which GTK reads where `settings.ini`
        // names nothing.
        let said = |key: &str| portal_string(INTERFACE, key);
        let (font_name, monospace_name) = (said(interface), said(monospace));
        let portal_named = Named {
            interface: font_name.as_deref().and_then(super::pango_family),
            interface_px: font_name.as_deref().and_then(super::pango_size),
            document: said(document).as_deref().and_then(super::pango_family),
            monospace: monospace_name.as_deref().and_then(super::pango_family),
            monospace_px: monospace_name.as_deref().and_then(super::pango_size),
            from: Some(super::Read::Portal),
        };
        // As GTK's applications here take them (`Own::wayland`): on
        // Wayland the portal's, else GSettings' (whose schema names its
        // defaults), before `settings.ini`, which only a GTK without
        // either reads there.
        let gtk = if own.wayland() {
            let first = if portal_named.names_any() {
                portal_named
            } else {
                own.gsettings_fonts()
            };
            first.or(own.gtk_fonts())
        } else {
            own.gtk_fonts().or(portal_named)
        };
        let own_fonts = own.fonts();
        let qt = if own.qt_is_own() {
            own_fonts.clone()
        } else {
            own.qt_fonts()
        };
        // The desktop's own, then GTK's, then Qt's (ADR-117).
        let named = own_fonts.or(gtk.clone()).or(qt.clone());
        let unaliased =
            |family: Option<String>| family.map(|family| crate::fonts::unalias(&family));
        // GNOME's settings daemon writes the factor into X11's `Xft.dpi`
        // (96 × the factor × the window's scale, `gsd-xsettings-manager.c`),
        // which gpui takes as the window's scale on X11: there it is in the
        // window's scale already, and said again it would count twice.
        let window_dpi = own.window_dpi();
        let text_scaling = portal(INTERFACE, "text-scaling-factor")
            .and_then(|value| f64::try_from(value).ok())
            .filter(|factor| *factor > 0. && factor.is_finite())
            .filter(|factor| !window_dpi.is_some_and(|dpi| super::scales_text(dpi, *factor)));
        let (colors, gtk_colors, qt_colors) = if whole {
            read_colors(own, &portal_string)
        } else {
            Default::default()
        };
        // The accent and the contrast are the colors' too.
        let appearance = |key: &str| whole.then(|| portal(APPEARANCE, key)).flatten();
        // Asked only where the desktop keeps GNOME's switch: one call less
        // at each reading elsewhere.
        let hours = (whole && own.keeps_gnome_clock())
            .then(|| portal_string(INTERFACE, CLOCK_FORMAT))
            .flatten()
            .and_then(|format| clock_hours(&format));
        let accent = appearance("accent-color").and_then(accent);
        let more_contrast =
            appearance("contrast").and_then(|value| u32::try_from(value).ok()) == Some(1);
        let dark = appearance(COLOR_SCHEME)
            .and_then(|value| u32::try_from(value).ok())
            .and_then(prefers_dark);
        // Silent before they were all answered, the portal said none of
        // them: unread (a portal falling silent among them leaves all three
        // unread, the ones heard as well).
        let portal_unread = whole && silent.get();
        DesktopStyle {
            accent,
            more_contrast,
            font_px: named.interface_px,
            monospace_px: named.monospace_px,
            // Where the interface's font was read: none when none was, a
            // source that named nothing never said.
            fonts_from: named.from.clone().filter(|_| named.interface.is_some()),
            gtk: gtk.apart(),
            qt: qt.apart(),
            text_scaling,
            font: unaliased(named.interface),
            document_font: unaliased(named.document),
            monospace_font: unaliased(named.monospace),
            schemes: colors.schemes.clone(),
            colors_from: colors.from.clone(),
            gtk_colors: gtk_colors.apart(),
            qt_colors: qt_colors.apart(),
            hours,
            dark,
            portal_unread,
        }
    }

    /// The portal's `color-scheme`: 1 prefers dark, 2 light; 0 (no
    /// preference) and what it does not define say nothing.
    fn prefers_dark(scheme: u32) -> Option<bool> {
        match scheme {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        }
    }

    /// The colors `own` names, Automatic's then GTK's and Qt's apart, the
    /// portal asked through `portal_string`.
    fn read_colors(
        own: &dyn Own,
        portal_string: &dyn Fn(&str, &str) -> Option<String>,
    ) -> (Painted, Painted, Painted) {
        // A GTK3 theme read once a reading, however many name it.
        let read = std::cell::RefCell::new(std::collections::HashMap::<String, Schemes>::new());
        let theme = |name: &str| {
            read.borrow_mut()
                .entry(name.to_owned())
                .or_insert_with(|| own.theme(name))
                .clone()
        };
        // GTK's theme as GTK's applications here take it (`Own::wayland`).
        let portal_theme = portal_string(INTERFACE, "gtk-theme").filter(|theme| !theme.is_empty());
        let gtk_theme = own.forced_gtk_theme().or_else(|| {
            if own.wayland() {
                portal_theme
                    .or_else(|| own.gsettings_theme())
                    .or_else(|| own.gtk_theme())
            } else {
                own.gtk_theme().or(portal_theme)
            }
        });
        // Read named none too: the user's own sheet colors GTK's
        // applications over GTK's built-in theme.
        let gtk_colors = Painted {
            schemes: theme(gtk_theme.as_deref().unwrap_or_default()),
            from: Some(super::Read::gtk("GTK")),
        };
        let own_colors = own.own_colors(&theme);
        let qt_colors = if own.qt_is_own() {
            own_colors.clone()
        } else {
            own.qt_colors()
        };
        // What the desktop wrote for its applications, then its own
        // settings', then GTK's, then Qt's, as the fonts.
        let colors = own
            .desktop_colors()
            .or(own_colors)
            .or(gtk_colors.clone())
            .or(qt_colors.clone());
        (colors, gtk_colors, qt_colors)
    }

    /// What was said last, and whom to tell of a change: read again at
    /// the bus's word and the file's alike, on a thread of its own.
    struct Following {
        /// The bus the portal is asked on: the last connection made.
        bus: Mutex<Option<Connection>>,
        own: Arc<dyn Own>,
        said: Mutex<Option<DesktopStyle>>,
        changed: Mutex<Box<dyn FnMut(DesktopStyle) + Send>>,
        /// Whether a reading runs, and whether it reads once more after.
        reading: Mutex<Option<bool>>,
        /// The files followed, `None` where the system gives no watcher.
        files: Mutex<Option<Files>>,
    }

    /// The files followed: those `Own::followed` named at the last
    /// reading, each by its folder and name, and the folders watched for
    /// them, sorted.
    struct Files {
        settled: skwir_core::fs::Settled,
        /// Read by the watcher's thread for each event, apart from the
        /// rest so a reading never holds what it waits on.
        wanted: Arc<Mutex<Vec<(PathBuf, std::ffi::OsString)>>>,
        watched: Vec<PathBuf>,
    }

    impl Following {
        /// Read again, and tell what differs from what was said. What the
        /// reading freed (a theme's sheets) is given back before the
        /// thread waits again, which may be for hours.
        fn read_again(&self) {
            // What the files name now (another scheme, a sheet imported)
            // followed before they are read: a write after this is told
            // and read again, one before it is in this reading. Followed
            // after, a write between the two was lost (a shell naming a
            // scheme, then writing it).
            self.follow(&self.own.followed());
            let bus = self
                .bus
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let asking = self.own.asking(bus.as_ref());
            let now = read_from(asking.as_ref(), &*self.own);
            drop(asking);
            let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
            // A portal silent this time says what it said (`over`).
            let now = now.over(said.as_ref());
            if said.as_ref() != Some(&now) {
                *said = Some(now.clone());
                (self.changed.lock().unwrap_or_else(PoisonError::into_inner))(now);
            }
            drop(said);
            skwir_core::scheduler::release_now();
        }

        /// Follow `files` from now on, in place of those followed before;
        /// whether any folder is watched: each file's, or while that is
        /// not there (not made yet, or gone) the nearest above it that is,
        /// where it coming is told. Watched anew at each reading, as a
        /// folder removed and made again (a dotfile tool replacing it) has
        /// lost its watch, and may have its inode back: a watch still held
        /// costs nothing to ask for again.
        fn follow(&self, files: &[PathBuf]) -> bool {
            let mut followed = self.files.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(followed) = followed.as_mut() else {
                return false;
            };
            let wanted: Vec<(PathBuf, std::ffi::OsString)> = files
                .iter()
                .filter_map(|file| {
                    Some((file.parent()?.to_path_buf(), file.file_name()?.to_owned()))
                })
                .collect();
            let mut folders: Vec<PathBuf> = wanted
                .iter()
                .filter_map(|(folder, _)| {
                    folder
                        .ancestors()
                        .find(|at| at.is_dir())
                        .map(std::path::Path::to_path_buf)
                })
                .collect();
            *followed
                .wanted
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = wanted;
            folders.sort();
            folders.dedup();
            for gone in &followed.watched {
                if folders.binary_search(gone).is_err() {
                    followed.settled.unwatch(gone);
                }
            }
            let settled = &mut followed.settled;
            folders.retain(|folder| {
                let watched = settled.watch(folder);
                if !watched {
                    tracing::debug!("{} is read, not followed", folder.display());
                }
                watched
            });
            followed.watched = folders;
            !followed.watched.is_empty()
        }

        /// [`Following::read_again`] on a thread of its own, as a listener
        /// on the shared bus takes each message at once and the portal may
        /// answer slowly: one reading at a time, a change said meanwhile
        /// read once more after.
        fn read_soon(self: &Arc<Self>) {
            {
                let mut reading = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(again) = reading.as_mut() {
                    *again = true;
                    return;
                }
                *reading = Some(false);
            }
            let this = Arc::clone(self);
            let started = std::thread::Builder::new()
                .name("skwir-desktop-read".into())
                .spawn(move || {
                    loop {
                        this.read_again();
                        let mut reading =
                            this.reading.lock().unwrap_or_else(PoisonError::into_inner);
                        if *reading != Some(true) {
                            *reading = None;
                            break;
                        }
                        *reading = Some(false);
                    }
                });
            if let Err(error) = started {
                tracing::debug!("the desktop's style is not read again: {error}");
                *self.reading.lock().unwrap_or_else(PoisonError::into_inner) = None;
            }
        }
    }

    /// Read, tell `changed`, then again at each change of what is read:
    /// a setting the portal says changed on the bus `connect` makes, the
    /// file `own` follows replaced. The bus ended, it is made again once
    /// back (`bus::keep`), and what changed meanwhile told. Ends with
    /// `stop`, or at once with neither a bus nor a file followed. Never
    /// wakes on a timer but to connect again while the bus is gone.
    pub(super) fn follow_on<E: std::fmt::Display>(
        connect: impl FnMut() -> Result<Connection, E>,
        own: Arc<dyn Own>,
        changed: impl FnMut(DesktopStyle) + Send + 'static,
        stop: &CancelToken,
    ) {
        let following = Arc::new(Following {
            bus: Mutex::new(None),
            own,
            said: Mutex::new(None),
            changed: Mutex::new(Box::new(changed)),
            reading: Mutex::new(None),
            files: Mutex::new(None),
        });
        let files = follow_files(&following, stop);
        let mut read = false;
        crate::bus::keep(connect, stop, |bus| {
            *following.bus.lock().unwrap_or_else(PoisonError::into_inner) = Some(bus.clone());
            // Read once listened to: at first, then, the bus back, what
            // changed while it was gone. Not listened to, read all the same.
            let mut listened = false;
            listen(bus, &following, stop, || {
                listened = true;
                following.read_soon();
            });
            if !listened {
                following.read_soon();
            }
            read = true;
        });
        if !read {
            following.read_soon();
        }
        if files {
            // No bus, the files are followed still.
            let _ = stop.subscribe().receiver().recv();
        }
    }

    /// Follow the files `following`'s desktop names being written or
    /// replaced, each in its folder (access dropped, as `fs::Settled`
    /// does), reading again once their writes settle; whether any is.
    fn follow_files(following: &Arc<Following>, stop: &CancelToken) -> bool {
        let weak = Arc::downgrade(following);
        let stop = stop.clone();
        let wanted = Arc::new(Mutex::new(Vec::<(PathBuf, std::ffi::OsString)>::new()));
        let relevant = Arc::clone(&wanted);
        let settled = skwir_core::fs::Settled::start(
            "skwir-desktop-files",
            SETTLE,
            move |path| {
                relevant
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .iter()
                    .any(|(folder, name)| {
                        (path.file_name() == Some(name.as_os_str())
                            && path.parent() == Some(folder.as_path()))
                            // The folder, or one above it: made, removed
                            // or moved, what is followed moved with it.
                            || folder.starts_with(path)
                    })
            },
            move || {
                let Some(following) = weak.upgrade().filter(|_| !stop.is_cancelled()) else {
                    return false;
                };
                following.read_soon();
                true
            },
        );
        let Some(settled) = settled else {
            return false;
        };
        *following
            .files
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Files {
            settled,
            wanted,
            watched: Vec::new(),
        });
        following.follow(&following.own.followed())
    }

    /// Read again at each change the portal on `bus` says of what is read,
    /// until the bus goes or `stop`: `ready` once listened to.
    fn listen(
        bus: &Connection,
        following: &Arc<Following>,
        stop: &CancelToken,
        ready: impl FnOnce(),
    ) {
        let changed = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(SETTINGS)
            .and_then(|rule| rule.member("SettingChanged"))
            .map(zbus::match_rule::Builder::build);
        // The portal started (late at login, or again): what it says is
        // read again, as a reading that found it silent went without it.
        let started = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender("org.freedesktop.DBus")
            .and_then(|rule| rule.interface("org.freedesktop.DBus"))
            .and_then(|rule| rule.member("NameOwnerChanged"))
            .and_then(|rule| rule.arg(0, DESTINATION))
            .map(zbus::match_rule::Builder::build);
        let rules = match (changed, started) {
            (Ok(changed), Ok(started)) => vec![changed, started],
            (Err(error), _) | (_, Err(error)) => {
                tracing::debug!("the desktop's style is read, not followed: {error}");
                return;
            }
        };
        crate::bus::listen(bus, rules, stop, ready, |message| {
            if message
                .header()
                .member()
                .is_some_and(|m| m == "NameOwnerChanged")
            {
                if message
                    .body()
                    .deserialize::<(String, String, String)>()
                    .is_ok_and(|(name, _, owner)| name == DESTINATION && !owner.is_empty())
                {
                    following.read_soon();
                }
                return;
            }
            let Ok((namespace, key, _)) =
                message.body().deserialize::<(String, String, OwnedValue)>()
            else {
                return;
            };
            let read = match key.as_str() {
                "accent-color" | "contrast" | COLOR_SCHEME => namespace == APPEARANCE,
                key if FONT_KEYS.contains(&key) || INTERFACE_KEYS.contains(&key) => {
                    namespace.ends_with(".interface")
                }
                _ => false,
            };
            if read {
                following.read_soon();
            }
        });
    }

    /// A setting the portal on `bus` answers: `ReadOne`, or `Read` for a
    /// portal before its second version, which wraps the value once more.
    fn portal_read(bus: &Connection, namespace: &str, key: &str) -> Answer {
        let call = |method: &str| {
            bus.call_method(
                Some(DESTINATION),
                PATH,
                Some(SETTINGS),
                method,
                &(namespace, key),
            )
        };
        // An error the portal (or the bus, for a portal not there) answers
        // is an answer; any other, a call timed out, is silence.
        let answered = |error: &zbus::Error| {
            matches!(error, zbus::Error::MethodError(..) | zbus::Error::FDO(_))
        };
        match call("ReadOne") {
            Ok(reply) => return reply.body().deserialize::<OwnedValue>().ok().into(),
            Err(error) if !answered(&error) => return Answer::Silent,
            Err(_) => {}
        }
        let value = match call("Read") {
            Ok(reply) => reply.body().deserialize::<OwnedValue>().ok(),
            Err(error) if !answered(&error) => return Answer::Silent,
            Err(_) => None,
        };
        value
            .and_then(|value| match &*value {
                Value::Value(inner) => inner.try_to_owned().ok(),
                _ => Some(value),
            })
            .into()
    }

    /// What the portal answers of a setting.
    enum Answer {
        Said(OwnedValue),
        /// It says nothing of it.
        Unsaid,
        /// It did not answer in time.
        Silent,
    }

    impl From<Option<OwnedValue>> for Answer {
        fn from(value: Option<OwnedValue>) -> Self {
            value.map_or(Answer::Unsaid, Answer::Said)
        }
    }

    /// How long the portal is waited for, a call: on a connection of the
    /// reading's own (`Own::asking`), as the shared one waits for good.
    const PATIENCE: Duration = Duration::from_secs(5);

    /// An accent as the portal says it: three channels from 0 to 1, any
    /// outside them meaning none chosen.
    fn accent(value: OwnedValue) -> Option<[f32; 3]> {
        let (r, g, b) = <(f64, f64, f64)>::try_from(value).ok()?;
        let channels = [r, g, b];
        channels
            .iter()
            .all(|c| (0. ..=1.).contains(c))
            .then(|| channels.map(|c| c as f32))
    }

    /// The fonts the desktop's own settings name, with their sizes.
    fn own_fonts() -> Named {
        let pango = |described: &Option<String>| described.as_deref().and_then(super::pango_family);
        let size = |described: &Option<String>| described.as_deref().and_then(super::pango_size);
        match desktop::chosen() {
            // GNOME's and MATE's schemas name the three; Cinnamon's its
            // interface font alone, the others kept in GNOME's.
            Some(Chosen::GSettings(schema)) => {
                let other = |key| {
                    desktop::gsettings(schema, key)
                        .filter(|named| super::pango_family(named).is_some())
                        .or_else(|| {
                            (schema != INTERFACE)
                                .then(|| desktop::gsettings(INTERFACE, key))
                                .flatten()
                        })
                };
                let interface = desktop::gsettings(schema, "font-name");
                let monospace = other("monospace-font-name");
                Named {
                    interface: pango(&interface),
                    interface_px: size(&interface),
                    document: pango(&other("document-font-name")),
                    monospace: pango(&monospace),
                    monospace_px: size(&monospace),
                    from: Some(super::Read::desktop(schema_name(schema))),
                }
            }
            Some(Chosen::Kde) => plasma_fonts(super::Read::desktop("Plasma")),
            Some(Chosen::Lxqt) => {
                let conf = desktop::lxqt_conf();
                qt_named(
                    conf.as_deref(),
                    "Qt",
                    ("font", "fixed"),
                    super::Read::desktop("LXQt"),
                )
            }
            Some(Chosen::Xfce) => {
                let interface = desktop::xfconf("/Gtk/FontName");
                let monospace = desktop::xfconf("/Gtk/MonospaceFontName");
                Named {
                    interface: pango(&interface),
                    interface_px: size(&interface),
                    monospace: pango(&monospace),
                    monospace_px: size(&monospace),
                    from: Some(super::Read::desktop("Xfce")),
                    ..Named::default()
                }
            }
            None => Named::default(),
        }
    }

    /// The fonts Plasma's `kdeglobals` name, as its colors are read: the
    /// user's, then the system's and the look's (`kdedefaults`, which
    /// Plasma names in `XDG_CONFIG_DIRS`); said to come `from` Plasma, or
    /// from Qt where Plasma's platform theme gives them outside it.
    fn plasma_fonts(from: super::Read) -> Named {
        let kdeglobals = desktop::kdeglobals_cascade();
        let texts: Vec<&str> = kdeglobals.iter().map(String::as_str).collect();
        qt_named_in(&texts, "General", ("font", "fixed"), from)
    }

    /// The fonts a Qt settings file names (`text`), its interface font and
    /// its fixed one under `keys` in `group`, as Qt writes them.
    pub(super) fn qt_named(
        text: Option<&str>,
        group: &str,
        (interface, fixed): (&str, &str),
        from: super::Read,
    ) -> Named {
        let value = |key| text.and_then(|text| desktop::keyfile_value(text, group, key));
        qt_font_names(value(interface).as_deref(), value(fixed).as_deref(), from)
    }

    /// `qt_named` over a cascade of files (`texts`, the user's first), as
    /// `KConfig` reads `kdeglobals` (`kconfig_value`): the user's, then
    /// the system's and the look's defaults, a system's lock over the
    /// user's word.
    pub(super) fn qt_named_in(
        texts: &[&str],
        group: &str,
        (interface, fixed): (&str, &str),
        from: super::Read,
    ) -> Named {
        let value = |key| desktop::kconfig_value(texts, group, key);
        qt_font_names(value(interface).as_deref(), value(fixed).as_deref(), from)
    }

    /// The fonts of a Qt interface font and a fixed one, as Qt writes them.
    fn qt_font_names(interface: Option<&str>, fixed: Option<&str>, from: super::Read) -> Named {
        Named {
            interface: interface.and_then(super::qt_family),
            interface_px: interface.and_then(super::qt_size),
            monospace: fixed.and_then(super::qt_family),
            monospace_px: fixed.and_then(super::qt_size),
            from: Some(from),
            ..Named::default()
        }
    }

    /// The colors the desktop's own settings name (`Own::own_colors`), a
    /// GTK3 theme read by `theme`, `GTK_THEME` before the settings as GTK
    /// takes it.
    fn own_colors(theme: &dyn Fn(&str) -> Schemes) -> Painted {
        let gtk = |named: Option<String>, from: &'static str| Painted {
            schemes: theme(&desktop::forced_gtk_theme().or(named).unwrap_or_default()),
            from: Some(super::Read::desktop(from)),
        };
        match desktop::chosen() {
            Some(Chosen::Kde) => {
                Painted::one(crate::kde_scheme::read(), super::Read::desktop("Plasma"))
            }
            Some(Chosen::Lxqt) => Painted::one(
                desktop::lxqt_conf().and_then(|conf| crate::qt_palette::lxqt(&conf)),
                super::Read::desktop("LXQt"),
            ),
            Some(Chosen::GSettings(schema)) => gtk(desktop::own_gtk_theme(), schema_name(schema)),
            Some(Chosen::Xfce) => gtk(desktop::own_gtk_theme(), "Xfce"),
            // Omarchy's session names Hyprland, its colors its own.
            None if crate::omarchy::is_session() => {
                Painted::one(crate::omarchy::read(), super::Read::desktop("Omarchy"))
            }
            None => Painted::default(),
        }
    }

    /// The desktop a `GSettings` schema of interface settings is.
    fn schema_name(schema: &str) -> &'static str {
        match schema {
            "org.cinnamon.desktop.interface" => "Cinnamon",
            "org.mate.interface" => "MATE",
            _ => "GNOME",
        }
    }

    /// The fonts of the Qt platform theme `QT_QPA_PLATFORMTHEME` names (on
    /// Plasma and LXQt, Qt's are the desktop's own: `Own::qt_is_own`).
    fn qt_fonts() -> Named {
        match desktop::qt_theme() {
            Some(QtTheme::Settings(settings)) => qt_settings_named(&settings),
            Some(QtTheme::Kde) => plasma_fonts(qt_source("kde")),
            None => Named::default(),
        }
    }

    /// Where a platform theme's colors and fonts are said to come from:
    /// its program's name, Plasma's (`kde`) as `QT_QPA_PLATFORMTHEME`
    /// names it.
    fn qt_source(program: &str) -> super::Read {
        super::Read::qt(match program {
            "kde" => "Qt (KDE)",
            "qt6ct" => "Qt (qt6ct)",
            "qtengine" => "Qt (qtengine)",
            "hyprqt6engine" => "Qt (hyprqt6engine)",
            _ => "Qt (qt5ct)",
        })
    }

    /// The fonts a platform theme's settings name, as each writes them:
    /// qt5ct's and qt6ct's as Qt writes a font, qtengine's
    /// (`theme.font`, `theme.fontFixed`) and hyprqt6engine's
    /// (`theme:font`, `theme:font_fixed`) a family and a size in points.
    /// What they leave out is unnamed: the program's own default is no
    /// choice of the user's.
    pub(super) fn qt_settings_named(settings: &desktop::QtSettings) -> Named {
        let from = qt_source(settings.program);
        let text = settings.text.as_str();
        let (interface, fixed) = match settings.program {
            "qtengine" => {
                let json: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
                let font = |key: &str| {
                    let font = json.get("theme")?.get(key)?;
                    let family = font.get("family")?.as_str()?.trim();
                    let size = font.get("size").and_then(serde_json::Value::as_f64);
                    (!family.is_empty()).then(|| (family.to_owned(), size))
                };
                (font("font"), font("fontFixed"))
            }
            "hyprqt6engine" => {
                let font = |family: &str, size: &str| {
                    let size = desktop::hyprlang_value(text, size).and_then(|s| s.parse().ok());
                    Some((desktop::hyprlang_value(text, family)?, size))
                };
                (
                    font("theme:font", "theme:font_size"),
                    font("theme:font_fixed", "theme:font_fixed_size"),
                )
            }
            _ => return qt_named(Some(text), "Fonts", ("general", "fixed"), from),
        };
        let px = |font: &Option<(String, Option<f64>)>| {
            let size = font
                .as_ref()?
                .1
                .filter(|size| *size > 0. && size.is_finite())?;
            // A size in points, a few dozen at most: exact as an f32.
            #[allow(clippy::cast_possible_truncation)]
            Some(super::points(size as f32))
        };
        Named {
            interface_px: px(&interface),
            monospace_px: px(&fixed),
            interface: interface.map(|(family, _)| family),
            monospace: fixed.map(|(family, _)| family),
            from: Some(from),
            ..Named::default()
        }
    }
}

// macOS: its interface font, at the size its controls are written in,
// and the colors AppKit draws its own windows in, each look's as its
// appearance resolves them, Increase contrast's when it is on (ADR-071),
// and the hours its 24-hour switch forces (ADR-139).
// AppKit tells only its own windows of a change: the window reads it
// again as its look changes or it is activated (`FOLLOWED`).
// The system's calls are Objective-C messages and extern statics: each
// `unsafe` block says why it is sound, and nothing unsafe leaves the module.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod imp {
    use std::cell::RefCell;

    use block2::StackBlock;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceName, NSAppearanceNameAccessibilityHighContrastAqua,
        NSAppearanceNameAccessibilityHighContrastDarkAqua, NSAppearanceNameAqua,
        NSAppearanceNameDarkAqua, NSColor, NSColorSpace, NSWorkspace,
    };
    use objc2_foundation::NSString;
    use skwir_core::CancelToken;
    use skwir_core::locale::Hours;

    use super::{DesktopStyle, Scheme, Schemes, SystemColors};

    /// The family `NSFont.systemFont(ofSize:)` names: San Francisco, kept
    /// apart from the families listed (a leading `.`), which `CoreText`
    /// finds by this name.
    const SYSTEM_FONT: &str = ".AppleSystemUIFont";
    /// `NSFont.systemFontSize`, in points, which are pixels at 1×.
    const SYSTEM_FONT_SIZE: f32 = 13.;

    pub(super) fn read() -> DesktopStyle {
        autoreleasepool(|_| {
            let more_contrast =
                NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
            // SAFETY: names AppKit defines, read as the statics they are.
            let (light, dark) = unsafe {
                if more_contrast {
                    (
                        NSAppearanceNameAccessibilityHighContrastAqua,
                        NSAppearanceNameAccessibilityHighContrastDarkAqua,
                    )
                } else {
                    (NSAppearanceNameAqua, NSAppearanceNameDarkAqua)
                }
            };
            let schemes = Schemes {
                light: scheme(light),
                dark: scheme(dark),
            };
            DesktopStyle {
                // Each look's scheme carries the accent as that look
                // resolves it: none is said apart to replace it.
                accent: None,
                more_contrast,
                colors_from: (!schemes.is_empty()).then(|| super::Read::desktop("macOS")),
                schemes,
                hours: hours(),
                ..read_fonts()
            }
        })
    }

    /// The hours the 24-hour switch beside the region forces (System
    /// Settings › General › Date & Time, or Language & Region), each a
    /// boolean of the global domain as the user's defaults find it, the
    /// 24-hour one first; none where neither is on, the region's locale
    /// writing them its way. Asked of `NSUserDefaults` by name, as the
    /// crate takes none of Foundation's bindings for it.
    fn hours() -> Option<Hours> {
        // SAFETY: `standardUserDefaults`, a class method of a class
        // Foundation defines, takes nothing and returns the shared
        // defaults, retained here.
        let defaults: Option<Retained<AnyObject>> =
            unsafe { msg_send![class!(NSUserDefaults), standardUserDefaults] };
        let defaults = defaults?;
        let on = |key: &str| -> bool {
            let key = NSString::from_str(key);
            // SAFETY: `boolForKey:` takes a string this owns for the call
            // and returns a `BOOL`, `NO` where the key is not set.
            unsafe { msg_send![&*defaults, boolForKey: &*key] }
        };
        if on("AppleICUForce24HourTime") {
            Some(Hours::TwentyFour)
        } else if on("AppleICUForce12HourTime") {
            Some(Hours::Twelve)
        } else {
            None
        }
    }

    pub(super) fn read_fonts() -> DesktopStyle {
        DesktopStyle {
            font: Some(SYSTEM_FONT.to_owned()),
            font_px: Some(SYSTEM_FONT_SIZE),
            fonts_from: Some(super::Read::desktop("macOS")),
            ..DesktopStyle::default()
        }
    }

    /// The scheme of the appearance `name` names: its colors resolved
    /// while it is the thread's drawing appearance.
    fn scheme(name: &NSAppearanceName) -> Option<Scheme> {
        let appearance = NSAppearance::appearanceNamed(name)?;
        let read = RefCell::new(None);
        let block = StackBlock::new(|| {
            *read.borrow_mut() = colors();
        });
        appearance.performAsCurrentDrawingAppearance(&block);
        read.into_inner()
            .map(|colors| super::system_scheme(&colors))
    }

    fn colors() -> Option<SystemColors> {
        let alternating = NSColor::alternatingContentBackgroundColors();
        Some(SystemColors {
            ground: rgba(&NSColor::controlBackgroundColor())?,
            chrome: rgba(&NSColor::windowBackgroundColor())?,
            text: rgba(&NSColor::labelColor())?,
            secondary_text: rgba(&NSColor::secondaryLabelColor())?,
            separator: rgba(&NSColor::separatorColor())?,
            alternate_row: alternating.iter().nth(1).and_then(|color| rgba(&color)),
            accent: rgba(&NSColor::controlAccentColor())?,
            selection: rgba(&NSColor::selectedContentBackgroundColor())?,
            selection_text: rgba(&NSColor::alternateSelectedControlTextColor())?,
            red: rgba(&NSColor::systemRedColor())?,
            orange: rgba(&NSColor::systemOrangeColor())?,
            green: rgba(&NSColor::systemGreenColor())?,
        })
    }

    /// `color` in sRGB, with its opacity, as the drawing appearance
    /// resolves it.
    fn rgba(color: &NSColor) -> Option<[f32; 4]> {
        let srgb = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
        let (mut r, mut g, mut b, mut a) = (0., 0., 0., 0.);
        // SAFETY: four numbers this owns, which the call writes.
        unsafe { srgb.getRed_green_blue_alpha(&raw mut r, &raw mut g, &raw mut b, &raw mut a) };
        Some([r, g, b, a].map(|c| c as f32))
    }

    pub(super) fn follow(mut changed: impl FnMut(DesktopStyle) + Send + 'static, _: CancelToken) {
        // Read on a thread of its own: AppKit's colors are asked off the
        // window's thread, as every reading is.
        let thread = std::thread::Builder::new()
            .name("skwir-desktop-style".into())
            .spawn(move || changed(read()));
        if let Err(error) = thread {
            tracing::debug!("the system's style is not read: {error}");
        }
    }
}

// Windows: the family it writes messages in and the Text size chosen in
// its settings (`windows::style`), the accent, and a contrast theme,
// followed in the registry; the size itself is WinUI's (ADR-117),
// Windows naming none. A contrast theme is a palette the user chose: its
// colors are a scheme, under the stricter guard, and keep their own
// accent (ADR-071, points 4 and 6). The hours are those of the user's
// short time, as Explorer's lists write a time (ADR-139).
#[cfg(windows)]
mod imp {
    use skwir_core::CancelToken;
    use skwir_core::locale::Hours;

    use super::{DesktopStyle, Schemes};

    pub(super) fn read() -> DesktopStyle {
        use crate::windows::style;
        let contrast = style::high_contrast();
        let mut schemes = Schemes::default();
        if contrast {
            schemes.add(super::contrast_scheme(style::contrast_colors()));
        }
        DesktopStyle {
            accent: if contrast { None } else { style::accent() },
            more_contrast: contrast,
            colors_from: contrast.then(|| super::Read::desktop("Windows")),
            schemes,
            hours: hours(),
            ..read_fonts()
        }
    }

    /// The hours of the user's short time (`LOCALE_SSHORTTIME`: `HH:mm`,
    /// `h:mm tt`), as the region's format page sets it, the locale's own
    /// where the user set none; none where it writes no hour. Its short
    /// time rather than `iTime`, which follows its long time.
    // The system's call takes a buffer by pointer: the block says why it
    // is sound, and nothing unsafe leaves the function.
    #[allow(unsafe_code)]
    pub(super) fn hours() -> Option<Hours> {
        use windows_sys::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SSHORTTIME};
        // At most 80 characters, its NUL among them.
        let mut text = [0u16; 80];
        // SAFETY: the user's locale (a null name, `LOCALE_NAME_USER_DEFAULT`),
        // and a buffer of the length given, which outlives the call.
        let n =
            unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_SSHORTTIME, text.as_mut_ptr(), 80) };
        let n = usize::try_from(n).ok()?.checked_sub(1)?;
        super::hours_written(&String::from_utf16(text.get(..n)?).ok()?)
    }

    pub(super) fn read_fonts() -> DesktopStyle {
        use crate::windows::style;
        DesktopStyle {
            font: style::message_font(),
            fonts_from: Some(super::Read::desktop("Windows")),
            text_scaling: style::text_scale(),
            ..DesktopStyle::default()
        }
    }

    pub(super) fn follow(
        mut changed: impl FnMut(DesktopStyle) + Send + 'static,
        stop: CancelToken,
    ) {
        let thread = std::thread::Builder::new()
            .name("skwir-desktop-style".into())
            .spawn(move || {
                // First read once its keys are watched, so nothing changed
                // between the reading and the watch goes untold.
                let mut said: Option<DesktopStyle> = None;
                crate::windows::style::follow(&stop, || {
                    let now = read();
                    if said.as_ref() != Some(&now) {
                        said = Some(now.clone());
                        changed(now);
                    }
                });
            });
        if let Err(error) = thread {
            tracing::debug!("the desktop's style is not followed: {error}");
        }
    }
}

// The other systems say nothing: skwir's own colors and fonts.
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    use skwir_core::CancelToken;

    use super::DesktopStyle;

    pub(super) fn read() -> DesktopStyle {
        DesktopStyle::default()
    }

    pub(super) fn read_fonts() -> DesktopStyle {
        DesktopStyle::default()
    }

    pub(super) fn follow(mut changed: impl FnMut(DesktopStyle) + Send + 'static, _: CancelToken) {
        changed(DesktopStyle::default());
    }
}

#[cfg(test)]
mod tests {
    // Colors are written as their hex codes are, `0xrrggbb`.
    #![allow(clippy::unreadable_literal)]

    use super::*;

    fn rgba(hex: u32, alpha: f32) -> [f32; 4] {
        let [r, g, b] = [16, 8, 0].map(|shift| f32::from(((hex >> shift) & 0xff) as u8) / 255.);
        [r, g, b, alpha]
    }

    #[test]
    fn macos_s_colors_are_a_scheme_its_labels_laid_on_its_ground() {
        // AppKit's own, as its two appearances resolve them.
        let light = system_scheme(&SystemColors {
            ground: rgba(0xffffff, 1.),
            chrome: rgba(0xececec, 1.),
            text: rgba(0x000000, 0.85),
            secondary_text: rgba(0x000000, 0.5),
            separator: rgba(0x000000, 0.1),
            alternate_row: Some(rgba(0xf4f5f5, 1.)),
            accent: rgba(0x007aff, 1.),
            selection: rgba(0x0064e1, 1.),
            selection_text: rgba(0xffffff, 1.),
            red: rgba(0xff3b30, 1.),
            orange: rgba(0xff9500, 1.),
            green: rgba(0x28cd41, 1.),
        });
        assert!(!light.is_dark());
        assert_eq!(light.bg, [1., 1., 1.]);
        assert!(
            (light.text[0] - 0.15).abs() < 1e-3,
            "black at 85 % on white"
        );
        assert!((light.text_muted.unwrap()[0] - 0.5).abs() < 1e-3);
        assert!(light.zebra.is_some() && light.selection.is_some());
        let dark = system_scheme(&SystemColors {
            ground: rgba(0x1e1e1e, 1.),
            chrome: rgba(0x323232, 1.),
            text: rgba(0xffffff, 0.85),
            secondary_text: rgba(0xffffff, 0.55),
            separator: rgba(0xffffff, 0.1),
            alternate_row: None,
            accent: rgba(0x0a84ff, 1.),
            selection: rgba(0x0058d0, 1.),
            selection_text: rgba(0xffffff, 1.),
            red: rgba(0xff453a, 1.),
            orange: rgba(0xff9f0a, 1.),
            green: rgba(0x32d74b, 1.),
        });
        assert!(dark.is_dark());
        assert_eq!(dark.zebra, None, "derived where AppKit says none");
        let mut schemes = Schemes::default();
        schemes.add(light);
        schemes.add(dark);
        assert!(schemes.light.is_some() && schemes.dark.is_some());
    }

    #[test]
    fn a_windows_contrast_theme_is_a_scheme_of_its_system_colors() {
        // Windows 11's Aquatic and Desert, as `GetSysColor` says them
        // (0x00BBGGRR): window, its text, a button's face, gray text,
        // highlight, its text.
        let aquatic = contrast_scheme([
            0x00202020, 0x00ffffff, 0x00202020, 0x00a6a6a6, 0x00f0e38e, 0x00503b26,
        ]);
        assert!(aquatic.is_dark());
        let close = |a: Rgb, hex: u32| {
            let [r, g, b, _] = rgba(hex, 1.);
            a.iter().zip([r, g, b]).all(|(a, b)| (a - b).abs() < 1e-3)
        };
        assert!(close(aquatic.accent.unwrap(), 0x8ee3f0), "BGR read as RGB");
        assert!(close(aquatic.selection.unwrap().1, 0x263b50));
        assert_eq!(aquatic.error, None, "outcomes derived");
        let desert = contrast_scheme([
            0x00effaff, 0x003d3d3d, 0x00effaff, 0x006d6d6d, 0x00093990, 0x00e3f5ff,
        ]);
        assert!(!desert.is_dark());
        assert!(close(desert.bg, 0xfffaef));
    }

    #[cfg(windows)]
    #[test]
    fn windows_says_its_contrast_theme_or_its_accent() {
        // Under Wine no contrast theme is on, and its accent may be none.
        let style = read();
        assert_eq!(style.schemes.is_empty(), !style.more_contrast);
        assert_eq!(style.colors_from.is_some(), style.more_contrast);
        if style.more_contrast {
            assert_eq!(style.accent, None, "a contrast theme keeps its own");
        }
        assert!(
            crate::windows::style::contrast_colors()
                .iter()
                .any(|color| *color != 0)
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_says_the_hours_of_its_short_time() {
        // Every locale's short time names an hour, Wine's too (its user's
        // locale follows the test's `LANG`: 12 or 24 hours).
        let hours = imp::hours();
        assert!(hours.is_some());
        assert_eq!(read().hours, hours);
    }

    #[test]
    fn a_windows_time_format_says_its_hours_by_its_first_hour_s_letter() {
        use skwir_core::locale::Hours;
        for (format, hours) in [
            ("HH:mm", Some(Hours::TwentyFour)),
            ("H:mm", Some(Hours::TwentyFour)),
            ("h:mm tt", Some(Hours::Twelve)),
            ("tt hh:mm", Some(Hours::Twelve)),
            // A literal's letters are no hour's.
            ("'h'H'h'mm", Some(Hours::TwentyFour)),
            ("'o''clock' h", Some(Hours::Twelve)),
            ("mm:ss", None),
            ("", None),
        ] {
            assert_eq!(hours_written(format), hours, "{format}");
        }
    }

    // Made by the desktop's colors reader, read on Linux alone.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_scheme_kept_under_the_accent_s_old_name_keeps_its_accent() {
        let written = crate::desktop_colors::parse(
            "version = 1\nname = \"Shell\"\n[dark]\n\
             background = \"#000000\"\ntext = \"#ffffff\"\naccent = \"#8ab4f8\"\n",
        )
        .unwrap();
        let mut kept = serde_json::to_value(written.schemes.dark.unwrap()).unwrap();
        let object = kept.as_object_mut().unwrap();
        object.remove("accent_kept").unwrap();
        object.insert("accent_is_users".into(), true.into());
        let read: Scheme = serde_json::from_value(kept).unwrap();
        assert!(read.accent_kept);
    }

    #[test]
    fn a_style_kept_before_the_hours_reads_none_of_them() {
        let mut kept = serde_json::to_value(DesktopStyle::default()).unwrap();
        kept.as_object_mut().unwrap().remove("hours").unwrap();
        let read: DesktopStyle = serde_json::from_value(kept).unwrap();
        assert_eq!(read.hours, None);
        let twelve = DesktopStyle {
            hours: Some(skwir_core::locale::Hours::Twelve),
            ..DesktopStyle::default()
        };
        let again: DesktopStyle =
            serde_json::from_value(serde_json::to_value(&twelve).unwrap()).unwrap();
        assert_eq!(again, twelve);
    }

    #[test]
    fn a_font_s_size_is_read_in_points_or_pixels() {
        let close = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 1e-3);
        assert!(close(pango_size("Noto Sans  10"), 13.333));
        assert!(close(pango_size("Cantarell 11"), 14.667));
        assert!(close(pango_size("Sans 12px"), 12.));
        assert_eq!(pango_size("Noto Sans"), None);
        assert_eq!(pango_size("Sans 0"), None);
        assert!(close(qt_size("Noto Sans,10,-1,5,400,0,0,0,0,0"), 13.333));
        assert!(close(
            qt_size("\"Sans Serif,10,-1,5,400,0,0,0,0,0,0,0,0,0,0,1\""),
            13.333
        ));
        assert!(close(qt_size("Hack,-1,15,5,50,0,0,0,0,0"), 15.));
        assert_eq!(
            qt_family("\"Sans Serif,10,-1\"").as_deref(),
            Some("Sans Serif")
        );
        assert_eq!(qt_size("Noto Sans"), None);
    }

    #[test]
    fn a_text_scaling_x11_s_dpi_carries_is_in_the_window_s_scale() {
        let resources = "Xcursor.size:\t24\nXft.antialias:\t1\nXft.dpi:\t120\n";
        assert_eq!(xft_dpi(resources), Some(120.));
        assert_eq!(xft_dpi("Xft.antialias:\t1\n"), None);
        assert_eq!(xft_dpi("Xft.dpi:\tlarge\n"), None);
        // As GNOME's settings daemon writes it: 96 × the factor × a whole
        // scale, rounded to a whole dpi.
        assert!(scales_text(120., 1.25));
        assert!(scales_text(240., 1.25), "a scale of two");
        assert!(scales_text(110., 1.15), "rounded");
        assert!(scales_text(77., 0.8), "smaller text");
        // A dpi of its own, or no factor: nothing in the scale.
        assert!(!scales_text(96., 1.25));
        assert!(!scales_text(192., 1.25));
        assert!(!scales_text(120., 1.));
    }

    #[test]
    fn a_pango_font_s_family_is_its_name_without_size_or_style() {
        let family = |description| pango_family(description);
        assert_eq!(family("Noto Sans  10").as_deref(), Some("Noto Sans"));
        assert_eq!(family("Cantarell 11").as_deref(), Some("Cantarell"));
        assert_eq!(family("Noto Sans Bold 10").as_deref(), Some("Noto Sans"));
        assert_eq!(family("Sans Bold Italic 12").as_deref(), Some("Sans"));
        assert_eq!(
            family("DejaVu Sans Book 10").as_deref(),
            Some("DejaVu Sans")
        );
        assert_eq!(
            family("Cantarell, Noto Sans 11").as_deref(),
            Some("Cantarell")
        );
        assert_eq!(
            family("Inter Variable 11").as_deref(),
            Some("Inter Variable")
        );
        assert_eq!(family("Monospace 13px").as_deref(), Some("Monospace"));
        assert_eq!(family("Adwaita Sans").as_deref(), Some("Adwaita Sans"));
        assert_eq!(family("12"), None);
        assert_eq!(family(""), None);
    }

    #[test]
    fn a_qt_font_s_family_is_what_comes_before_its_first_comma() {
        assert_eq!(
            qt_family("Noto Sans,10,-1,5,400,0,0,0,0,0").as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(qt_family("Hack"), Some("Hack".to_owned()));
        assert_eq!(qt_family(",10"), None);
        // An old qt5ct's binary form names nothing, its size neither.
        let variant = r"@Variant(\0\0\0@\0\0\0\x12\0N\0o\0t\0o\0 \0S\0\x61\0n\0s@$\0\0\0\0\0\0\xff\xff\xff\xff\x5\x1\0\x32\x10)";
        assert_eq!(qt_family(variant), None);
        assert_eq!(qt_size(variant), None);
        assert_eq!(qt_family(&format!("\"{variant}\"")), None);
    }

    #[cfg(target_os = "linux")]
    mod portal {
        use std::collections::HashMap;
        use std::path::{Path, PathBuf};
        use std::sync::{Arc, Mutex, mpsc};
        use std::time::Duration;

        use skwir_core::CancelToken;
        use skwir_core::locale::Hours;
        use zbus::blocking::Connection;
        use zbus::object_server::SignalEmitter;
        use zbus::zvariant::{OwnedValue, Value};

        use super::super::{DesktopStyle, Read, Schemes, imp};

        type Values = Arc<Mutex<HashMap<(String, String), OwnedValue>>>;

        /// Where `read` was, by its name (`Read::name`).
        fn named(read: Option<&Read>) -> Option<&str> {
            read.map(Read::name)
        }

        /// A settings portal that answers what `values` holds.
        struct Portal {
            values: Values,
        }

        #[zbus::interface(name = "org.freedesktop.portal.Settings")]
        impl Portal {
            fn read_one(&self, namespace: String, key: String) -> zbus::fdo::Result<OwnedValue> {
                let values = self.values.lock().unwrap();
                let value = values.get(&(namespace, key));
                let value =
                    value.ok_or_else(|| zbus::fdo::Error::Failed("no such setting".into()))?;
                value
                    .try_clone()
                    .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
            }

            #[zbus(signal)]
            async fn setting_changed(
                emitter: &SignalEmitter<'_>,
                namespace: &str,
                key: &str,
                value: Value<'_>,
            ) -> zbus::Result<()>;
        }

        /// A connection to a portal of the test's own, and the portal's
        /// end, over a pair of sockets: no bus, never the session's.
        /// A portal before its second version: `Read` alone, the value in
        /// a variant of its own.
        struct OldPortal {
            values: Values,
        }

        #[zbus::interface(name = "org.freedesktop.portal.Settings")]
        impl OldPortal {
            fn read(&self, namespace: String, key: String) -> zbus::fdo::Result<OwnedValue> {
                let values = self.values.lock().unwrap();
                let value = values.get(&(namespace, key));
                let value =
                    value.ok_or_else(|| zbus::fdo::Error::Failed("no such setting".into()))?;
                let failed = |e: zbus::zvariant::Error| zbus::fdo::Error::Failed(e.to_string());
                let inner = Value::from(value.try_clone().map_err(failed)?);
                OwnedValue::try_from(Value::Value(Box::new(inner))).map_err(failed)
            }
        }

        fn portal(values: &Values) -> (Connection, Connection) {
            serve(Portal {
                values: Arc::clone(values),
            })
        }

        /// A portal that hangs: it answers only after its delay.
        struct Hung(Duration);

        #[zbus::interface(name = "org.freedesktop.portal.Settings")]
        impl Hung {
            fn read_one(&self, namespace: String, key: String) -> zbus::fdo::Result<OwnedValue> {
                std::thread::sleep(self.0);
                let asked = (namespace, key);
                Err(zbus::fdo::Error::Failed(format!("{asked:?}: late")))
            }
        }

        #[test]
        fn a_portal_that_hangs_is_waited_for_once_a_reading() {
            let (theirs, ours) = std::os::unix::net::UnixStream::pair().unwrap();
            let server = std::thread::spawn(move || {
                zbus::blocking::connection::Builder::async_io_unix_stream(theirs)
                    .server(zbus::Guid::generate())
                    .unwrap()
                    .p2p()
                    .serve_at(
                        "/org/freedesktop/portal/desktop",
                        Hung(Duration::from_secs(1)),
                    )
                    .unwrap()
                    .build()
                    .unwrap()
            });
            let asking = zbus::blocking::connection::Builder::async_io_unix_stream(ours)
                .p2p()
                .method_timeout(Duration::from_millis(200))
                .build()
                .unwrap();
            let _server = server.join().unwrap();
            let started = std::time::Instant::now();
            let style = imp::read_from(Some(&asking), &*Fixed::fonts(nothing_named));
            // One call given up on, the others not made: well under the
            // seven waits asking each would take.
            assert!(started.elapsed() < Duration::from_millis(900));
            // What the portal alone says is unread, not unsaid.
            assert_eq!(
                style,
                DesktopStyle {
                    portal_unread: true,
                    ..DesktopStyle::default()
                }
            );
            // Over what was said before, it keeps it: the look kept for the
            // first frame, the accent, the contrast; what other sources say
            // (the fonts) is this reading's.
            let before = DesktopStyle {
                accent: Some([0.2, 0.4, 0.6]),
                more_contrast: true,
                dark: Some(true),
                font: Some("Cantarell".into()),
                ..DesktopStyle::default()
            };
            assert_eq!(
                style.clone().over(Some(&before)),
                DesktopStyle {
                    font: None,
                    ..before.clone()
                }
            );
            // With nothing said before, nothing; a reading that heard the
            // portal stands whatever was said before.
            assert_eq!(style.clone().over(None), style);
            let heard = DesktopStyle {
                dark: Some(false),
                ..DesktopStyle::default()
            };
            assert_eq!(heard.clone().over(Some(&before)), heard);
        }

        fn serve(answering: impl zbus::object_server::Interface) -> (Connection, Connection) {
            let (theirs, ours) = std::os::unix::net::UnixStream::pair().unwrap();
            let server = std::thread::spawn(move || {
                zbus::blocking::connection::Builder::async_io_unix_stream(theirs)
                    .server(zbus::Guid::generate())
                    .unwrap()
                    .p2p()
                    .serve_at("/org/freedesktop/portal/desktop", answering)
                    .unwrap()
                    .build()
                    .unwrap()
            });
            let client = zbus::blocking::connection::Builder::async_io_unix_stream(ours)
                .p2p()
                .build()
                .unwrap();
            (client, server.join().unwrap())
        }

        /// The connections `follow_on` is given, one each time it asks,
        /// then none: the bus not back.
        fn handed(
            mut buses: Vec<Connection>,
        ) -> impl FnMut() -> Result<Connection, &'static str> + Send + 'static {
            buses.reverse();
            move || buses.pop().ok_or("no bus")
        }

        fn set(values: &Values, namespace: &str, key: &str, value: &Value<'_>) {
            values.lock().unwrap().insert(
                (namespace.to_owned(), key.to_owned()),
                value.try_to_owned().unwrap(),
            );
        }

        fn say(server: &Connection, namespace: &str, key: &str, value: Value<'_>) {
            let emitter =
                SignalEmitter::new(server.inner(), "/org/freedesktop/portal/desktop").unwrap();
            zbus::block_on(Portal::setting_changed(&emitter, namespace, key, value)).unwrap();
        }

        const APPEARANCE: &str = "org.freedesktop.appearance";
        const INTERFACE: &str = "org.gnome.desktop.interface";

        /// A desktop of the test's own: the fonts its settings name, its
        /// `kdeglobals` when it is Plasma (followed), else the GTK3 themes
        /// in a folder of the test's own, named by the portal.
        struct Fixed {
            fonts: fn() -> imp::Named,
            kdeglobals: Option<PathBuf>,
            themes: Vec<PathBuf>,
        }

        impl Fixed {
            fn fonts(fonts: fn() -> imp::Named) -> Arc<Self> {
                Arc::new(Fixed {
                    fonts,
                    kdeglobals: None,
                    themes: Vec::new(),
                })
            }
        }

        impl imp::Own for Fixed {
            fn fonts(&self) -> imp::Named {
                (self.fonts)()
            }

            fn keeps_gnome_clock(&self) -> bool {
                true
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                match &self.kdeglobals {
                    Some(file) => {
                        let text = std::fs::read_to_string(file).unwrap_or_default();
                        imp::Painted::one(
                            crate::kde_scheme::scheme_of(&[text], &[]),
                            Read::desktop("Plasma"),
                        )
                    }
                    None => imp::Painted::default(),
                }
            }

            fn forced_gtk_theme(&self) -> Option<String> {
                None
            }

            fn theme(&self, name: &str) -> Schemes {
                crate::gtk_theme::schemes(name, &self.themes, None)
            }

            fn followed(&self) -> Vec<PathBuf> {
                self.kdeglobals.clone().into_iter().collect()
            }
        }

        fn nothing_named() -> imp::Named {
            imp::Named::default()
        }

        #[test]
        fn what_the_portal_answers_is_the_desktop_s_style() {
            let values = Values::default();
            set(
                &values,
                APPEARANCE,
                "accent-color",
                &Value::from((0.2_f64, 0.4, 0.6)),
            );
            set(&values, APPEARANCE, "contrast", &Value::from(1_u32));
            for (key, font) in [
                ("font-name", "Noto Sans 10"),
                ("document-font-name", "Noto Serif 11"),
                ("monospace-font-name", "Hack Bold 10"),
            ] {
                set(&values, INTERFACE, key, &Value::from(font));
            }
            let (bus, _server) = portal(&values);
            let style = imp::read_from(Some(&bus), &*Fixed::fonts(nothing_named));
            assert_eq!(
                style,
                DesktopStyle {
                    accent: Some([0.2, 0.4, 0.6]),
                    more_contrast: true,
                    font: Some("Noto Sans".into()),
                    document_font: Some("Noto Serif".into()),
                    monospace_font: Some("Hack".into()),
                    schemes: Schemes::default(),
                    font_px: Some(10. * 96. / 72.),
                    monospace_px: Some(10. * 96. / 72.),
                    fonts_from: Some(Read::Portal),
                    gtk: Some(super::super::Fonts {
                        from: Some(Read::Portal),
                        interface: Some("Noto Sans".into()),
                        document: Some("Noto Serif".into()),
                        monospace: Some("Hack".into()),
                        interface_px: Some(10. * 96. / 72.),
                        monospace_px: Some(10. * 96. / 72.),
                    }),
                    qt: None,
                    colors_from: None,
                    gtk_colors: None,
                    qt_colors: None,
                    text_scaling: None,
                    hours: None,
                    dark: None,
                    portal_unread: false,
                }
            );
            // The desktop's own settings name a font before the portal.
            let own = imp::read_from(
                Some(&bus),
                &*Fixed::fonts(|| imp::Named {
                    interface: Some("Cantarell".into()),
                    monospace: Some("Source Code Pro".into()),
                    ..imp::Named::default()
                }),
            );
            assert_eq!(own.font.as_deref(), Some("Cantarell"));
            assert_eq!(own.document_font.as_deref(), Some("Noto Serif"));
            assert_eq!(own.monospace_font.as_deref(), Some("Source Code Pro"));
        }

        /// A desktop whose only fonts are Qt's (qt6ct's file, as on a
        /// compositor with no settings of its own).
        struct QtOnly;

        impl imp::Own for QtOnly {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn qt_fonts(&self) -> imp::Named {
                imp::qt_named(
                    Some(
                        "[Appearance]\nstyle=Fusion\n\n[Fonts]\n\
                         fixed=\"Hack,11,-1,5,400,0,0,0,0,0,0,0,0,0,0,1\"\n\
                         general=\"Fira Sans,12,-1,5,400,0,0,0,0,0,0,0,0,0,0,1\"\n",
                    ),
                    "Fonts",
                    ("general", "fixed"),
                    Read::qt("Qt (qt6ct)"),
                )
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                imp::Painted::default()
            }

            fn followed(&self) -> Vec<PathBuf> {
                Vec::new()
            }
        }

        /// A desktop naming nothing, its window scaled by X11's `Xft.dpi`.
        struct OnX11(f64);

        impl imp::Own for OnX11 {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn wayland(&self) -> bool {
                false
            }

            fn window_dpi(&self) -> Option<f64> {
                Some(self.0)
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                imp::Painted::default()
            }

            fn followed(&self) -> Vec<PathBuf> {
                Vec::new()
            }
        }

        #[test]
        fn a_text_scaling_the_window_s_x11_scale_carries_counts_once() {
            let values = Values::default();
            set(
                &values,
                INTERFACE,
                "text-scaling-factor",
                &Value::from(1.25_f64),
            );
            let (bus, _server) = portal(&values);
            // GNOME's daemon wrote it into Xft.dpi, which gpui took: once.
            assert_eq!(imp::read_from(Some(&bus), &OnX11(120.)).text_scaling, None);
            // A dpi that does not carry it: the factor is said.
            assert_eq!(
                imp::read_from(Some(&bus), &OnX11(96.)).text_scaling,
                Some(1.25)
            );
        }

        /// qt6ct set up, its file naming no font and its custom palette
        /// off; nothing else naming fonts or colors.
        struct QtNamesNothing;

        impl imp::Own for QtNamesNothing {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn qt_fonts(&self) -> imp::Named {
                imp::qt_named(
                    Some("[Appearance]\ncustom_palette=false\nstyle=Fusion\n"),
                    "Fonts",
                    ("general", "fixed"),
                    Read::qt("Qt (qt6ct)"),
                )
            }

            fn qt_colors(&self) -> imp::Painted {
                imp::Painted::one(None, Read::qt("Qt (qt6ct)"))
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                imp::Painted::one(None, Read::desktop("LXQt"))
            }

            fn followed(&self) -> Vec<PathBuf> {
                Vec::new()
            }
        }

        #[test]
        fn plasma_s_fonts_are_read_as_kconfig_cascades_them() {
            // The user's names the code font alone; the look's defaults
            // both: each read where it is first said.
            let user = "[General]\nfixed=Hack,10,-1,5,400,0,0,0,0,0\n";
            let defaults = "[General]\nfont=Noto Sans,11,-1,5,400,0,0,0,0,0\n\
                            fixed=Noto Sans Mono,10,-1,5,400,0,0,0,0,0\n";
            let named = imp::qt_named_in(
                &[user, defaults],
                "General",
                ("font", "fixed"),
                Read::desktop("Plasma"),
            );
            assert_eq!(named.interface.as_deref(), Some("Noto Sans"));
            assert_eq!(named.monospace.as_deref(), Some("Hack"));
        }

        #[test]
        fn a_source_that_names_nothing_is_never_said_to_give_it() {
            let style = imp::read_from(None, &QtNamesNothing);
            assert_eq!(style.fonts_from, None);
            assert_eq!(style.colors_from, None);
            assert!(style.schemes.is_empty());
            assert_eq!((style.qt, style.qt_colors), (None, None));
        }

        /// GTK's `settings.ini` naming one font, on Wayland or X11.
        struct IniOnly(bool);

        impl imp::Own for IniOnly {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn gtk_fonts(&self) -> imp::Named {
                imp::Named {
                    interface: Some("Noto Sans".into()),
                    interface_px: Some(10. * 96. / 72.),
                    from: Some(Read::gtk("GTK")),
                    ..imp::Named::default()
                }
            }

            fn wayland(&self) -> bool {
                self.0
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                imp::Painted::default()
            }

            fn followed(&self) -> Vec<PathBuf> {
                Vec::new()
            }
        }

        /// `settings.ini` naming one font, and GNOME's schema installed,
        /// naming its default, on Wayland or X11.
        struct IniAndSchema(bool);

        impl imp::Own for IniAndSchema {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn gtk_fonts(&self) -> imp::Named {
                IniOnly(self.0).gtk_fonts()
            }

            fn gsettings_fonts(&self) -> imp::Named {
                imp::Named {
                    interface: Some("Adwaita Sans".into()),
                    interface_px: Some(11. * 96. / 72.),
                    from: Some(Read::gtk("GTK (GSettings)")),
                    ..imp::Named::default()
                }
            }

            fn gsettings_theme(&self) -> Option<String> {
                Some("Adwaita".into())
            }

            fn gtk_theme(&self) -> Option<String> {
                Some("Ini".into())
            }

            fn wayland(&self) -> bool {
                self.0
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                imp::Painted::default()
            }

            fn theme(&self, name: &str) -> Schemes {
                // A scheme each, told apart by its ground's red.
                let red = if name == "Adwaita" { 1. } else { 0.5 };
                let mut schemes = Schemes::default();
                schemes.add(crate::desktop_style::Scheme {
                    bg: [red, 1., 1.],
                    surface: [1., 1., 1.],
                    text: [0., 0., 0.],
                    text_muted: None,
                    zebra: None,
                    border: None,
                    outline: None,
                    accent: None,
                    selection: None,
                    error: None,
                    warning: None,
                    success: None,
                    sidebar: None,
                    accent_kept: false,
                    accent_ink: None,
                    terminal: None,
                });
                schemes
            }

            fn forced_gtk_theme(&self) -> Option<String> {
                None
            }

            fn followed(&self) -> Vec<PathBuf> {
                Vec::new()
            }
        }

        /// GTK's `settings.ini` naming one theme and qt6ct a scheme; the
        /// desktop's own settings none, or Plasma's.
        struct Painters {
            themes: PathBuf,
            wayland: bool,
            plasma: bool,
        }

        impl imp::Own for Painters {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                if self.plasma {
                    let breeze = "[Colors:View]\nBackgroundNormal=255,255,255\n\
                        ForegroundNormal=35,38,41\n[Colors:Window]\nBackgroundNormal=239,240,241\n";
                    imp::Painted::one(
                        crate::kde_scheme::scheme_of(&[breeze.into()], &[]),
                        Read::desktop("Plasma"),
                    )
                } else {
                    imp::Painted::default()
                }
            }

            fn gtk_theme(&self) -> Option<String> {
                Some("Ini".into())
            }

            fn forced_gtk_theme(&self) -> Option<String> {
                None
            }

            fn wayland(&self) -> bool {
                self.wayland
            }

            fn qt_colors(&self) -> imp::Painted {
                imp::Painted::one(
                    crate::qt_palette::palette(
                        "#ff000000, #ffefefef, #ffffffff, #ffcacaca, #ff9f9f9f, #ffb8b8b8, \
                         #ffffffff, #ffffffff, #ff000000, #ff202020, #ff303030",
                    ),
                    Read::qt("Qt (qt6ct)"),
                )
            }

            fn theme(&self, name: &str) -> Schemes {
                crate::gtk_theme::schemes(name, std::slice::from_ref(&self.themes), None)
            }

            fn followed(&self) -> Vec<PathBuf> {
                Vec::new()
            }
        }

        #[test]
        fn gtk_s_and_qt_s_colors_are_read_apart_after_the_desktop_s() {
            let themes = tempfile::tempdir().unwrap();
            for (name, base) in [("Ini", "#fdf6e3"), ("Portal", "#e0e0e0")] {
                let sheet = themes.path().join(name).join("gtk-3.0/gtk.css");
                std::fs::create_dir_all(sheet.parent().unwrap()).unwrap();
                std::fs::write(
                    &sheet,
                    format!(
                        "@define-color theme_base_color {base};\n\
                         @define-color theme_bg_color #eee8d5;\n\
                         @define-color theme_text_color #586e75;\n"
                    ),
                )
                .unwrap();
            }
            let values = Values::default();
            set(&values, INTERFACE, "gtk-theme", &Value::from("Portal"));
            let (bus, _server) = portal(&values);
            let painters = |wayland, plasma| Painters {
                themes: themes.path().to_path_buf(),
                wayland,
                plasma,
            };
            let bg = |colors: &Option<super::super::Colors>| {
                colors
                    .as_ref()
                    .and_then(|c| c.schemes.light.as_ref())
                    .map(|s| s.bg[0])
            };
            // On X11 GTK takes settings.ini's theme; Automatic is GTK's, the
            // desktop naming none, and Qt's is kept apart.
            let x11 = imp::read_from(Some(&bus), &painters(false, false));
            assert_eq!(x11.colors_from, Some(Read::gtk("GTK")));
            assert_eq!(bg(&x11.gtk_colors), Some(253. / 255.));
            assert_eq!(
                x11.schemes.light.as_ref().map(|s| s.bg[0]),
                Some(253. / 255.)
            );
            let qt = x11.qt_colors.as_ref().expect("Qt's colors");
            assert_eq!(qt.from, Some(Read::qt("Qt (qt6ct)")));
            assert!(qt.schemes.dark.is_some());
            // On Wayland the portal's theme first.
            let wayland = imp::read_from(Some(&bus), &painters(true, false));
            assert_eq!(bg(&wayland.gtk_colors), Some(224. / 255.));
            // The desktop's own first: Plasma's, GTK's and Qt's still apart.
            let plasma = imp::read_from(Some(&bus), &painters(false, true));
            assert_eq!(plasma.colors_from, Some(Read::desktop("Plasma")));
            assert_eq!(plasma.schemes.light.as_ref().map(|s| s.bg[0]), Some(1.));
            assert!(plasma.gtk_colors.is_some() && plasma.qt_colors.is_some());
        }

        #[test]
        fn gtk_s_fonts_are_read_in_the_order_gtk_reads_them() {
            let values = Values::default();
            set(
                &values,
                INTERFACE,
                "font-name",
                &Value::from("Cantarell 11"),
            );
            let (bus, _server) = portal(&values);
            // On Wayland GTK takes the portal's before settings.ini.
            let wayland = imp::read_from(Some(&bus), &IniOnly(true));
            assert_eq!(wayland.font.as_deref(), Some("Cantarell"));
            assert_eq!(wayland.fonts_from, Some(Read::Portal));
            // On X11 settings.ini's.
            let x11 = imp::read_from(Some(&bus), &IniOnly(false));
            assert_eq!(x11.font.as_deref(), Some("Noto Sans"));
            assert_eq!(named(x11.fonts_from.as_ref()), Some("GTK"));
            // Without a portal, settings.ini's either way.
            let alone = imp::read_from(None, &IniOnly(true));
            assert_eq!(alone.font.as_deref(), Some("Noto Sans"));
            // Unless GNOME's schema is there: on Wayland GTK takes its
            // values (its defaults) before settings.ini, font and theme.
            let schema = imp::read_from(None, &IniAndSchema(true));
            assert_eq!(schema.font.as_deref(), Some("Adwaita Sans"));
            assert_eq!(schema.fonts_from, Some(Read::gtk("GTK (GSettings)")));
            let light = schema.schemes.light.expect("the theme GSettings names");
            assert!((light.bg[0] - 1.).abs() < 1e-6);
            // The portal still first; on X11 settings.ini's.
            let portal_first = imp::read_from(Some(&bus), &IniAndSchema(true));
            assert_eq!(portal_first.font.as_deref(), Some("Cantarell"));
            let x11 = imp::read_from(None, &IniAndSchema(false));
            assert_eq!(x11.font.as_deref(), Some("Noto Sans"));
            let ini = x11.schemes.light.expect("the theme settings.ini names");
            assert!((ini.bg[0] - 0.5).abs() < 1e-6);
        }

        #[test]
        fn an_old_qt5ct_s_binary_fonts_name_nothing_and_automatic_goes_on() {
            let conf = r"[Fonts]
fixed=@Variant(\0\0\0@\0\0\0\x10\0H\0\x61\0\x63\0k@$\0\0\0\0\0\0\xff\xff\xff\xff\x5\x1\0\x32\x10)
general=@Variant(\0\0\0@\0\0\0\x12\0N\0o\0t\0o\0 \0S\0\x61\0n\0s@$\0\0\0\0\0\0\xff\xff\xff\xff\x5\x1\0\x32\x10)
";
            // Read as written, it is the binary form that names nothing.
            let general = crate::desktop_settings::keyfile_value(conf, "Fonts", "general");
            assert!(general.is_some_and(|value| value.starts_with("@Variant(")));
            let old = imp::qt_named(
                Some(conf),
                "Fonts",
                ("general", "fixed"),
                Read::qt("Qt (qt5ct)"),
            );
            assert_eq!((old.interface.as_deref(), old.interface_px), (None, None));
            assert_eq!((old.monospace.as_deref(), old.monospace_px), (None, None));
            // Named nothing, it gives way to what follows.
            let after = imp::Named {
                interface: Some("Noto Sans".into()),
                from: Some(Read::gtk("GTK")),
                ..imp::Named::default()
            };
            assert_eq!(old.or(after).from, Some(Read::gtk("GTK")));
        }

        #[test]
        fn qt_s_fonts_follow_gtk_s_and_are_said_apart() {
            let close = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 1e-3);
            // Nothing else names a font: Automatic takes Qt's, with sizes.
            let alone = imp::read_from(None, &QtOnly);
            assert_eq!(alone.font.as_deref(), Some("Fira Sans"));
            assert!(close(alone.font_px, 16.));
            assert_eq!(alone.monospace_font.as_deref(), Some("Hack"));
            assert!(close(alone.monospace_px, 14.667));
            assert_eq!(alone.fonts_from, Some(Read::qt("Qt (qt6ct)")));
            assert_eq!(alone.gtk, None);
            let qt = alone.qt.expect("Qt's fonts, apart");
            assert_eq!(qt.interface.as_deref(), Some("Fira Sans"));
            // The portal names the GTK side's: Automatic takes it, and Qt's
            // stay apart for the user to choose; its scaling is read.
            let values = Values::default();
            set(
                &values,
                INTERFACE,
                "font-name",
                &Value::from("Noto Sans 10"),
            );
            set(
                &values,
                INTERFACE,
                "text-scaling-factor",
                &Value::from(1.25_f64),
            );
            let (bus, _server) = portal(&values);
            let both = imp::read_from(Some(&bus), &QtOnly);
            assert_eq!(both.font.as_deref(), Some("Noto Sans"));
            assert!(close(both.font_px, 13.333));
            assert_eq!(both.fonts_from, Some(Read::Portal));
            // A role GTK's side leaves out is still Qt's.
            assert_eq!(both.monospace_font.as_deref(), Some("Hack"));
            assert_eq!(
                both.qt.and_then(|qt| qt.interface).as_deref(),
                Some("Fira Sans")
            );
            assert_eq!(both.text_scaling, Some(1.25));
        }

        #[test]
        fn the_gtk_theme_the_portal_names_gives_its_colors() {
            let themes = tempfile::tempdir().unwrap();
            let sheet = themes.path().join("Named/gtk-3.0/gtk.css");
            std::fs::create_dir_all(sheet.parent().unwrap()).unwrap();
            std::fs::write(
                &sheet,
                "@define-color theme_base_color #fdf6e3;\n\
                 @define-color theme_bg_color #eee8d5;\n\
                 @define-color theme_text_color #586e75;\n",
            )
            .unwrap();
            let values = Values::default();
            set(&values, INTERFACE, "gtk-theme", &Value::from("Named"));
            let (bus, _server) = portal(&values);
            let desktop = Arc::new(Fixed {
                fonts: nothing_named,
                kdeglobals: None,
                themes: vec![themes.path().to_path_buf()],
            });
            let style = imp::read_from(Some(&bus), &*desktop);
            let light = style.schemes.light.expect("the theme's colors");
            assert!((light.bg[0] - 253. / 255.).abs() < 1e-6);
            assert_eq!(style.schemes.dark, None);
            // No portal to name it: none.
            assert!(imp::read_from(None, &*desktop).schemes.is_empty());
        }

        #[test]
        fn a_portal_before_read_one_is_read_too() {
            let values = Values::default();
            set(
                &values,
                APPEARANCE,
                "accent-color",
                &Value::from((0.2_f64, 0.4, 0.6)),
            );
            set(&values, APPEARANCE, "contrast", &Value::from(1_u32));
            set(&values, APPEARANCE, "color-scheme", &Value::from(2_u32));
            let (bus, _server) = serve(OldPortal {
                values: Arc::clone(&values),
            });
            let style = imp::read_from(Some(&bus), &*Fixed::fonts(nothing_named));
            assert_eq!(style.accent, Some([0.2, 0.4, 0.6]));
            assert!(style.more_contrast);
            assert_eq!(style.dark, Some(false), "light preferred");
        }

        #[test]
        fn an_accent_out_of_range_or_a_setting_not_answered_is_none() {
            let values = Values::default();
            set(
                &values,
                APPEARANCE,
                "accent-color",
                &Value::from((-1_f64, -1., -1.)),
            );
            let (bus, _server) = portal(&values);
            let nothing = Fixed::fonts(nothing_named);
            assert_eq!(
                imp::read_from(Some(&bus), &*nothing),
                DesktopStyle::default()
            );
            // No bus at all: skwir's own.
            assert_eq!(imp::read_from(None, &*nothing), DesktopStyle::default());
        }

        #[test]
        fn a_change_the_portal_says_is_followed_and_only_one_that_changes_something() {
            let values = Values::default();
            set(
                &values,
                APPEARANCE,
                "accent-color",
                &Value::from((0.2_f64, 0.4, 0.6)),
            );
            let (bus, server) = portal(&values);
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(vec![bus]),
                        Fixed::fonts(nothing_named),
                        move |style| sent.send(style).unwrap(),
                        &stop,
                    );
                })
            };
            let next = || got.recv_timeout(Duration::from_secs(10)).unwrap();
            assert_eq!(next().accent, Some([0.2, 0.4, 0.6]));

            // A setting it does not read, and one that says what it said:
            // nothing. Then the accent and the contrast change.
            say(&server, APPEARANCE, "reduced-motion", Value::from(1_u32));
            say(
                &server,
                APPEARANCE,
                "accent-color",
                Value::from((0.2_f64, 0.4, 0.6)),
            );
            assert!(got.recv_timeout(Duration::from_millis(300)).is_err());
            set(
                &values,
                APPEARANCE,
                "accent-color",
                &Value::from((0.9_f64, 0.5, 0.1)),
            );
            set(&values, APPEARANCE, "contrast", &Value::from(1_u32));
            say(&server, APPEARANCE, "contrast", Value::from(1_u32));
            let changed = next();
            assert_eq!(changed.accent, Some([0.9, 0.5, 0.1]));
            assert!(changed.more_contrast);
            assert!(got.recv_timeout(Duration::from_millis(300)).is_err());

            // The look the desktop prefers, kept for the next start's first
            // frame (issue #35): dark, then no preference, which says none.
            set(&values, APPEARANCE, "color-scheme", &Value::from(1_u32));
            say(&server, APPEARANCE, "color-scheme", Value::from(1_u32));
            assert_eq!(next().dark, Some(true));
            set(&values, APPEARANCE, "color-scheme", &Value::from(0_u32));
            say(&server, APPEARANCE, "color-scheme", Value::from(0_u32));
            assert_eq!(next().dark, None);

            // A font the desktop names for code, followed as the rest is.
            set(
                &values,
                INTERFACE,
                "monospace-font-name",
                &Value::from("Hack 10"),
            );
            say(
                &server,
                INTERFACE,
                "monospace-font-name",
                Value::from("Hack 10"),
            );
            assert_eq!(next().monospace_font.as_deref(), Some("Hack"));

            // The text scaling factor (Large Text turned on), followed too.
            set(
                &values,
                INTERFACE,
                "text-scaling-factor",
                &Value::from(1.25_f64),
            );
            say(
                &server,
                INTERFACE,
                "text-scaling-factor",
                Value::from(1.25_f64),
            );
            assert_eq!(next().text_scaling, Some(1.25));

            // The portal gone, asked for again until stopped: the thread
            // ends.
            drop(server);
            stop.cancel();
            following.join().unwrap();
        }

        #[test]
        fn gnome_s_clock_format_says_the_hours_where_gnome_keeps_it() {
            let values = Values::default();
            let (bus, _server) = portal(&values);
            let gnome = Fixed::fonts(nothing_named);
            let hours = |own: &dyn imp::Own| imp::read_from(Some(&bus), own).hours;
            // Said nothing: the locale's.
            assert_eq!(hours(&*gnome), None);
            for (format, said) in [
                ("24h", Some(Hours::TwentyFour)),
                ("12h", Some(Hours::Twelve)),
                ("ampm", None),
            ] {
                set(&values, INTERFACE, "clock-format", &Value::from(format));
                assert_eq!(hours(&*gnome), said, "{format}");
            }
            // A reading of the fonts alone asks nothing of it.
            set(&values, INTERFACE, "clock-format", &Value::from("24h"));
            assert_eq!(imp::read_parts(Some(&bus), &*gnome, false).hours, None);
            // Where the desktop keeps no GNOME settings, what the portal
            // answers (GSettings' default, set by no one) is not the
            // desktop's: the locale's.
            assert_eq!(hours(&IniOnly(true)), None);
            // A portal before its second version says it too.
            let (old, _old_server) = serve(OldPortal {
                values: Arc::clone(&values),
            });
            assert_eq!(
                imp::read_from(Some(&old), &*gnome).hours,
                Some(Hours::TwentyFour)
            );
        }

        #[test]
        fn gnome_s_clock_format_is_followed() {
            let values = Values::default();
            set(&values, INTERFACE, "clock-format", &Value::from("12h"));
            let (bus, server) = portal(&values);
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(vec![bus]),
                        Fixed::fonts(nothing_named),
                        move |style| sent.send(style).unwrap(),
                        &stop,
                    );
                })
            };
            let next = || got.recv_timeout(Duration::from_secs(10)).unwrap();
            assert_eq!(next().hours, Some(Hours::Twelve));
            // Switched to 24 hours: read again and told.
            set(&values, INTERFACE, "clock-format", &Value::from("24h"));
            say(&server, INTERFACE, "clock-format", Value::from("24h"));
            assert_eq!(next().hours, Some(Hours::TwentyFour));
            // Said again the same: nothing told.
            say(&server, INTERFACE, "clock-format", Value::from("24h"));
            assert!(got.recv_timeout(Duration::from_millis(300)).is_err());
            stop.cancel();
            following.join().unwrap();
        }

        #[test]
        fn the_bus_back_what_changed_while_it_was_gone_is_told_and_followed() {
            let values = Values::default();
            set(
                &values,
                APPEARANCE,
                "accent-color",
                &Value::from((0.2_f64, 0.4, 0.6)),
            );
            let ((bus, server), (back, server_back)) = (portal(&values), portal(&values));
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(vec![bus, back]),
                        Fixed::fonts(nothing_named),
                        move |style| sent.send(style).unwrap(),
                        &stop,
                    );
                })
            };
            let next = || got.recv_timeout(Duration::from_secs(10)).unwrap();
            assert_eq!(next().accent, Some([0.2, 0.4, 0.6]));

            // The bus ends, and the accent changes while it is gone, said
            // to no one: once back, read again and told.
            set(
                &values,
                APPEARANCE,
                "accent-color",
                &Value::from((0.9_f64, 0.5, 0.1)),
            );
            drop(server);
            assert_eq!(next().accent, Some([0.9, 0.5, 0.1]));

            // And followed there.
            set(&values, APPEARANCE, "contrast", &Value::from(1_u32));
            say(&server_back, APPEARANCE, "contrast", Value::from(1_u32));
            assert!(next().more_contrast);
            stop.cancel();
            following.join().unwrap();
        }

        /// Write `text` to `file` as Plasma does: beside it, then over it.
        fn replace(file: &Path, text: &str) {
            let staged = file.with_extension("new");
            std::fs::write(&staged, text).unwrap();
            std::fs::rename(&staged, file).unwrap();
        }

        const PLASMA: &str = "[Colors:View]\nBackgroundNormal=255,255,255\nForegroundNormal=35,38,41\n\
                              [Colors:Window]\nBackgroundNormal=239,240,241\n";

        #[test]
        fn plasma_s_scheme_is_followed_as_kdeglobals_is_replaced() {
            let config = tempfile::tempdir().unwrap();
            let kdeglobals = config.path().join("kdeglobals");
            replace(&kdeglobals, PLASMA);
            let desktop = Arc::new(Fixed {
                fonts: nothing_named,
                kdeglobals: Some(kdeglobals.clone()),
                themes: Vec::new(),
            });
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(Vec::new()),
                        desktop,
                        move |style| sent.send(style).unwrap(),
                        &stop,
                    );
                })
            };
            let next = || got.recv_timeout(Duration::from_secs(10)).unwrap();
            let first = next().schemes;
            assert!(first.light.is_some() && first.dark.is_none());

            // Another file of the folder, and kdeglobals written again the
            // same: nothing. Then a dark scheme.
            std::fs::write(config.path().join("other"), "x").unwrap();
            replace(&kdeglobals, PLASMA);
            assert!(got.recv_timeout(Duration::from_millis(800)).is_err());
            let dark = PLASMA
                .replace("BackgroundNormal=255,255,255", "BackgroundNormal=35,38,41")
                .replace("ForegroundNormal=35,38,41", "ForegroundNormal=252,252,252")
                .replace("BackgroundNormal=239,240,241", "BackgroundNormal=32,35,38");
            replace(&kdeglobals, &dark);
            let changed = next().schemes;
            assert!(changed.light.is_none() && changed.dark.is_some());
            assert!(
                got.recv_timeout(Duration::from_millis(800)).is_err(),
                "once"
            );

            // No bus, the file followed still; stopped, the thread ends.
            stop.cancel();
            following.join().unwrap();
        }

        /// qt6ct's file in a folder of the test's own, its fonts read from
        /// it each time.
        struct Qt6ct(PathBuf);

        impl imp::Own for Qt6ct {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn qt_fonts(&self) -> imp::Named {
                let text = std::fs::read_to_string(&self.0).ok();
                imp::qt_named(
                    text.as_deref(),
                    "Fonts",
                    ("general", "fixed"),
                    Read::qt("Qt (qt6ct)"),
                )
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                imp::Painted::default()
            }

            fn followed(&self) -> Vec<PathBuf> {
                vec![self.0.clone()]
            }
        }

        #[test]
        fn qt6ct_s_file_is_followed_as_it_is_written() {
            let config = tempfile::tempdir().unwrap();
            let conf = config.path().join("qt6ct.conf");
            let fonts =
                |size: u32| format!("[Fonts]\ngeneral=\"Fira Sans,{size},-1,5,400,0,0,0,0,0\"\n");
            std::fs::write(&conf, fonts(10)).unwrap();
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                let desktop = Arc::new(Qt6ct(conf.clone()));
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(Vec::new()),
                        desktop,
                        move |style| sent.send(style).unwrap(),
                        &stop,
                    );
                })
            };
            let next = || got.recv_timeout(Duration::from_secs(10)).unwrap();
            assert_eq!(next().font_px, Some(10. * 96. / 72.));
            // Written in place, as qt6ct saves it: read again.
            std::fs::write(&conf, fonts(12)).unwrap();
            assert_eq!(next().font_px, Some(16.));
            stop.cancel();
            following.join().unwrap();
        }

        /// Waits for a reading whose font is `px`, past those on the way.
        fn told(got: &mpsc::Receiver<DesktopStyle>, px: f32) {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                let style = got.recv_timeout(left).unwrap_or_else(|_| {
                    panic!("no reading of {px} px came");
                });
                if style.font_px == Some(px) {
                    return;
                }
            }
        }

        fn followed_at(
            conf: &std::path::Path,
        ) -> (
            mpsc::Receiver<DesktopStyle>,
            CancelToken,
            std::thread::JoinHandle<()>,
        ) {
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                let desktop = Arc::new(Qt6ct(conf.to_path_buf()));
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(Vec::new()),
                        desktop,
                        move |style| {
                            let _ = sent.send(style);
                        },
                        &stop,
                    );
                })
            };
            (got, stop, following)
        }

        fn qt_fonts(size: u32) -> String {
            format!("[Fonts]\ngeneral=\"Fira Sans,{size},-1,5,400,0,0,0,0,0\"\n")
        }

        /// A folder a theme makes after Skwir started, however deep, is
        /// followed from when it comes (a shell making `gtk-3.0`).
        #[test]
        fn a_folder_made_later_is_followed() {
            let config = tempfile::tempdir().unwrap();
            let folder = config.path().join("later/deeper");
            let conf = folder.join("qt6ct.conf");
            let (got, stop, following) = followed_at(&conf);
            assert_eq!(
                got.recv_timeout(Duration::from_secs(10)).unwrap().font_px,
                None
            );
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(&conf, qt_fonts(12)).unwrap();
            told(&got, 16.);
            std::fs::write(&conf, qt_fonts(15)).unwrap();
            told(&got, 20.);
            stop.cancel();
            following.join().unwrap();
        }

        /// A folder removed and made again, or moved away and another made
        /// in its place, is followed still (a dotfile tool replacing it).
        #[test]
        fn a_folder_made_again_is_followed() {
            let config = tempfile::tempdir().unwrap();
            let folder = config.path().join("qt6ct");
            let conf = folder.join("qt6ct.conf");
            std::fs::create_dir(&folder).unwrap();
            std::fs::write(&conf, qt_fonts(12)).unwrap();
            let (got, stop, following) = followed_at(&conf);
            told(&got, 16.);
            // In one go: the reading finds it there, and its watch gone.
            std::fs::remove_dir_all(&folder).unwrap();
            std::fs::create_dir(&folder).unwrap();
            std::fs::write(&conf, qt_fonts(15)).unwrap();
            told(&got, 20.);
            std::fs::write(&conf, qt_fonts(18)).unwrap();
            told(&got, 24.);
            // Moved away, then another made in its place, later.
            std::fs::rename(&folder, config.path().join("kept")).unwrap();
            let waited = std::time::Instant::now() + Duration::from_secs(10);
            while std::time::Instant::now() < waited {
                match got.recv_timeout(Duration::from_millis(100)) {
                    Ok(style) if style.font_px.is_none() => break,
                    _ => {}
                }
            }
            std::fs::create_dir(&folder).unwrap();
            std::fs::write(&conf, qt_fonts(9)).unwrap();
            told(&got, 12.);
            std::fs::write(&conf, qt_fonts(21)).unwrap();
            told(&got, 28.);
            stop.cancel();
            following.join().unwrap();
        }

        #[test]
        fn qtengine_s_and_hyprqt6engine_s_fonts_are_a_family_and_its_points() {
            let close = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 1e-3);
            let settings =
                |program: &'static str, text: &str| crate::desktop_settings::QtSettings {
                    program,
                    path: PathBuf::from("/settings"),
                    text: text.into(),
                };
            let engine = imp::qt_settings_named(&settings(
                "qtengine",
                r#"{"theme": {"font": {"family": "Inter", "size": 11, "weight": -1},
                    "fontFixed": {"family": "Iosevka"}}}"#,
            ));
            assert_eq!(engine.interface.as_deref(), Some("Inter"));
            assert!(close(engine.interface_px, 11. * 96. / 72.));
            assert_eq!(engine.monospace.as_deref(), Some("Iosevka"));
            assert_eq!(engine.monospace_px, None, "no size said");
            assert_eq!(engine.from, Some(Read::qt("Qt (qtengine)")));
            let hypr = imp::qt_settings_named(&settings(
                "hyprqt6engine",
                "theme {\n  font = Noto Sans\n  font_size = 10\n  font_fixed = Hack\n  \
                 font_fixed_size = 9\n}\n",
            ));
            assert_eq!(hypr.interface.as_deref(), Some("Noto Sans"));
            assert!(close(hypr.interface_px, 10. * 96. / 72.));
            assert_eq!(hypr.monospace.as_deref(), Some("Hack"));
            assert!(close(hypr.monospace_px, 12.));
            assert_eq!(hypr.from, Some(Read::qt("Qt (hyprqt6engine)")));
            // Said nothing, or not JSON: none, the program's own default
            // being no choice of the user's.
            for (program, text) in [("qtengine", "{}"), ("qtengine", "{"), ("hyprqt6engine", "")] {
                let none = imp::qt_settings_named(&settings(program, text));
                assert_eq!((none.interface, none.monospace), (None, None), "{program}");
            }
            // qt6ct's, as Qt writes a font.
            let ct = imp::qt_settings_named(&settings(
                "qt6ct",
                "[Fonts]\ngeneral=\"Fira Sans,12,-1,5,400,0,0,0,0,0\"\n",
            ));
            assert_eq!(ct.interface.as_deref(), Some("Fira Sans"));
            assert_eq!(ct.from, Some(Read::qt("Qt (qt6ct)")));
        }

        /// A settings file that names a scheme file by its path (as qt6ct
        /// names a shell's scheme), each read again at each reading.
        struct Naming(PathBuf);

        impl imp::Own for Naming {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                let scheme = std::fs::read_to_string(&self.0)
                    .ok()
                    .and_then(|named| std::fs::read_to_string(named.trim()).ok())
                    .and_then(|text| crate::kde_scheme::scheme_of(&[text], &[]));
                imp::Painted::one(scheme, Read::desktop("Plasma"))
            }

            fn followed(&self) -> Vec<PathBuf> {
                let named = std::fs::read_to_string(&self.0).unwrap_or_default();
                vec![self.0.clone(), PathBuf::from(named.trim())]
            }
        }

        /// A scheme of one look, its ground's red `red`.
        fn kde(red: u8) -> String {
            format!(
                "[Colors:View]\nBackgroundNormal={red},255,255\nForegroundNormal=35,38,41\n\
                 [Colors:Window]\nBackgroundNormal=239,240,241\n"
            )
        }

        #[test]
        fn what_a_file_names_is_followed_where_it_names_it_now() {
            let dir = tempfile::tempdir().unwrap();
            let conf = dir.path().join("settings/qt6ct.conf");
            let (first, second) = (
                dir.path().join("schemes/one.colors"),
                dir.path().join("elsewhere/two.colors"),
            );
            for file in [&conf, &first, &second] {
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            }
            std::fs::write(&first, kde(200)).unwrap();
            std::fs::write(&second, kde(100)).unwrap();
            std::fs::write(&conf, first.display().to_string()).unwrap();
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                let desktop = Arc::new(Naming(conf.clone()));
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(Vec::new()),
                        desktop,
                        move |style| sent.send(style).unwrap(),
                        &stop,
                    );
                })
            };
            let red =
                |style: DesktopStyle| (style.schemes.light.unwrap().bg[0] * 255.).round() as u8;
            let next = || red(got.recv_timeout(Duration::from_secs(10)).unwrap());
            assert_eq!(next(), 200);
            // The scheme written again in its place, the settings unchanged
            // (as a shell writes its scheme): read again.
            std::fs::write(&first, kde(210)).unwrap();
            assert_eq!(next(), 210);
            // The settings name another, in a folder not followed before:
            // read, then followed there.
            std::fs::write(&conf, second.display().to_string()).unwrap();
            assert_eq!(next(), 100);
            std::fs::write(&second, kde(110)).unwrap();
            assert_eq!(next(), 110);
            // The one named before is no longer followed.
            std::fs::write(&first, kde(220)).unwrap();
            assert!(got.recv_timeout(Duration::from_millis(800)).is_err());
            stop.cancel();
            following.join().unwrap();
        }

        /// Omarchy's theme under a home folder of the test's own.
        struct Omarchy(PathBuf);

        impl imp::Own for Omarchy {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                imp::Painted::one(crate::omarchy::read_in(&self.0), Read::desktop("Omarchy"))
            }

            fn followed(&self) -> Vec<PathBuf> {
                crate::omarchy::themes(&self.0).into()
            }
        }

        #[test]
        fn omarchy_s_theme_is_followed_as_another_is_put_in_its_place() {
            let home = tempfile::tempdir().unwrap();
            let [current, _] = crate::omarchy::themes(home.path());
            let state = current.parent().unwrap().to_path_buf();
            let theme = |name: &str, background: &str, foreground: &str| {
                let folder = state.join(name);
                std::fs::create_dir_all(&folder).unwrap();
                std::fs::write(
                    folder.join("colors.toml"),
                    format!("background = \"{background}\"\nforeground = \"{foreground}\"\n"),
                )
                .unwrap();
                folder
            };
            theme("theme", "#ffffff", "#111111");
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                let desktop = Arc::new(Omarchy(home.path().to_path_buf()));
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(Vec::new()),
                        desktop,
                        move |style| sent.send(style).unwrap(),
                        &stop,
                    );
                })
            };
            let next = || got.recv_timeout(Duration::from_secs(10)).unwrap();
            let first = next();
            assert_eq!(first.colors_from, Some(Read::desktop("Omarchy")));
            assert!(first.schemes.light.is_some());
            // As omarchy-theme-set does: the next theme made beside it, the
            // theme removed, the next one renamed to it.
            let next_theme = theme("next-theme", "#1b1c27", "#aab2d5");
            std::fs::remove_dir_all(&current).unwrap();
            std::fs::rename(&next_theme, &current).unwrap();
            let changed = next();
            assert!(changed.schemes.dark.is_some() && changed.schemes.light.is_none());
            stop.cancel();
            following.join().unwrap();
        }

        /// A desktop of the test's own whose settings name a light scheme,
        /// the colors file written for its applications in a folder of the
        /// test's own.
        struct WritesColors(PathBuf);

        impl imp::Own for WritesColors {
            fn fonts(&self) -> imp::Named {
                imp::Named::default()
            }

            fn desktop_colors(&self) -> imp::Painted {
                crate::desktop_colors::read_at(&self.0)
                    .map(|written| {
                        let from = written.read();
                        imp::Painted::one(written.schemes.dark, from)
                    })
                    .unwrap_or_default()
            }

            fn own_colors(&self, _: &dyn Fn(&str) -> Schemes) -> imp::Painted {
                imp::Painted::one(
                    Some(super::super::Scheme {
                        bg: [1.; 3],
                        surface: [0.95; 3],
                        text: [0.1; 3],
                        text_muted: None,
                        zebra: None,
                        border: None,
                        outline: None,
                        accent: None,
                        selection: None,
                        error: None,
                        warning: None,
                        success: None,
                        sidebar: None,
                        accent_kept: false,
                        accent_ink: None,
                        terminal: None,
                    }),
                    Read::desktop("Plasma"),
                )
            }

            fn followed(&self) -> Vec<PathBuf> {
                vec![self.0.clone()]
            }
        }

        #[test]
        fn the_colors_a_desktop_writes_come_first_and_are_followed() {
            let runtime = tempfile::tempdir().unwrap();
            let file = runtime.path().join("desktop-colors.toml");
            // As the desktop writes it: beside it, then put in its place.
            let write = |background: &str| {
                let staged = runtime.path().join(".desktop-colors.toml.new");
                std::fs::write(
                    &staged,
                    format!(
                        "version = 1\nname = \"Mandara\"\n[dark]\n\
                         background = \"{background}\"\ntext = \"#e8e1ea\"\n\
                         accent = \"#d4bbff\"\n"
                    ),
                )
                .unwrap();
                std::fs::rename(&staged, &file).unwrap();
            };
            let (sent, got) = mpsc::channel();
            let stop = CancelToken::new();
            let following = {
                let stop = stop.clone();
                let desktop = Arc::new(WritesColors(file.clone()));
                std::thread::spawn(move || {
                    imp::follow_on(
                        handed(Vec::new()),
                        desktop,
                        move |style| sent.send(style).unwrap(),
                        &stop,
                    );
                })
            };
            let next = || got.recv_timeout(Duration::from_secs(10)).unwrap();
            // Nothing written: the desktop's own settings.
            let first = next();
            assert_eq!(first.colors_from, Some(Read::desktop("Plasma")));
            // Written: its colors over every other source.
            write("#16131a");
            let written = next();
            assert_eq!(written.colors_from, Some(Read::Desktop("Mandara".into())));
            let dark = written.schemes.dark.expect("its look");
            assert!(written.schemes.light.is_none(), "the file's alone");
            assert!(dark.accent_kept);
            // Written again: followed.
            write("#201a26");
            let again = next();
            assert_ne!(again.schemes.dark.unwrap().bg, dark.bg);
            // Removed as the desktop quits: its own settings again.
            std::fs::remove_file(&file).unwrap();
            assert_eq!(next().colors_from, Some(Read::desktop("Plasma")));
            stop.cancel();
            following.join().unwrap();
        }
    }
}
