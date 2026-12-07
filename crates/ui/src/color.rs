//! Colors as they are seen: Oklab (Björn Ottosson's), where a step of
//! lightness looks the same size in every hue, WCAG 2's contrast of two
//! colors, which says what reads, and APCA's lightness contrast, which
//! says on which side of a fill its ink goes (`ink_on`). The theme
//! derives its tokens in Oklab and guards their contrast with `readable`
//! and `readable_on` (ADR-071), its hover an `overlay`; a picture's
//! backdrop asks `contrast` too (`backdrop::behind`).

use gpui::{Hsla, Rgba};

/// An sRGB channel (0 to 1) in linear light.
pub fn linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// A linear channel (0 to 1) as sRGB stores it.
fn encoded(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1. / 2.4) - 0.055
    }
}

/// A color's relative luminance, its opacity left aside.
pub fn luminance(color: Hsla) -> f32 {
    let rgb = color.to_rgb();
    0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
}

/// A color as sRGB `0xRRGGBB`, its opacity left aside.
pub fn hex(color: Hsla) -> u32 {
    let rgb = color.to_rgb();
    let channel = |c: f32| (c.clamp(0., 1.) * 255.).round() as u32;
    (channel(rgb.r) << 16) | (channel(rgb.g) << 8) | channel(rgb.b)
}

/// The contrast of two relative luminances, from 1 to 21.
pub fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The contrast of two colors, from 1 to 21.
pub fn ratio(a: Hsla, b: Hsla) -> f32 {
    contrast(luminance(a), luminance(b))
}

/// How far `text` stands out from the `ground` it is drawn on, as the
/// lightness contrast of APCA (the W3C Silver drafts' 0.0.98G): about 106
/// for black on white, −108 for white on black, its sign the side the text
/// is on. WCAG 2's ratio, which says what reads (`reads`), knows no side,
/// and rates dark text on a middle blue or orange above white, which the
/// eye does not: this tells which side an ink goes to (`ink_on`), never
/// whether it reads.
pub fn lightness_contrast(text: Hsla, ground: Hsla) -> f32 {
    // Luminance as APCA estimates a screen's, a soft clamp near black.
    let y = |color: Hsla| {
        let rgb = color.to_rgb();
        let y = 0.212_672_9 * rgb.r.clamp(0., 1.).powf(2.4)
            + 0.715_152_2 * rgb.g.clamp(0., 1.).powf(2.4)
            + 0.072_175 * rgb.b.clamp(0., 1.).powf(2.4);
        if y < 0.022 {
            y + (0.022 - y).powf(1.414)
        } else {
            y
        }
    };
    let (text, ground) = (y(text), y(ground));
    if (ground - text).abs() < 0.0005 {
        return 0.;
    }
    let contrast = if ground > text {
        let s = (ground.powf(0.56) - text.powf(0.57)) * 1.14;
        if s < 0.1 { 0. } else { s - 0.027 }
    } else {
        let s = (ground.powf(0.65) - text.powf(0.62)) * 1.14;
        if s > -0.1 { 0. } else { s + 0.027 }
    };
    contrast * 100.
}

/// The ink to draw on `fill`, of `light` (white) and `dark` (a look's
/// darkest), where no one has said which: the one that reads there at
/// `ratio` when only one does; else, both reading or neither, the one
/// that stands out more to the eye (`lightness_contrast`), its fill then
/// giving way if it must (`readable_on`). White, not black, on a middle
/// blue (ADR-071, point 5).
pub fn ink_on(fill: Hsla, light: Hsla, dark: Hsla, ratio: f32) -> Hsla {
    match (reads(light, &[fill], ratio), reads(dark, &[fill], ratio)) {
        (true, false) => light,
        (false, true) => dark,
        _ => {
            if lightness_contrast(light, fill).abs() >= lightness_contrast(dark, fill).abs() {
                light
            } else {
                dark
            }
        }
    }
}

/// A color in Oklab: `l` its lightness (0 black, 1 white), `a` and `b`
/// its hue and chroma (green to red, blue to yellow).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

/// Chroma under this is a gray's rounding, not a hue.
const GRAY: f32 = 1e-4;

impl Oklab {
    pub fn of(color: Hsla) -> Self {
        let rgb = color.to_rgb();
        let [r, g, b] = [rgb.r, rgb.g, rgb.b].map(linear);
        let l = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_99 * b;
        let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
        let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
        let [l, m, s] = [l, m, s].map(f32::cbrt);
        let lab = Oklab {
            l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
            b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
        };
        if lab.chroma() < GRAY {
            Oklab {
                a: 0.,
                b: 0.,
                ..lab
            }
        } else {
            lab
        }
    }

    pub fn chroma(self) -> f32 {
        self.a.hypot(self.b)
    }

    /// The way from `self` (0) to `other` (1), `along` of it; past either
    /// end beyond it.
    pub fn mix(self, other: Oklab, along: f32) -> Oklab {
        Oklab {
            l: self.l + (other.l - self.l) * along,
            a: self.a + (other.a - self.a) * along,
            b: self.b + (other.b - self.b) * along,
        }
    }

    /// The color at this lightness and hue, with opacity `alpha`: its
    /// chroma lessened until sRGB has it, its lightness kept within black
    /// and white.
    pub fn to_hsla(self, alpha: f32) -> Hsla {
        let l = self.l.clamp(0., 1.);
        let at = |share: f32| linear_rgb(l, self.a * share, self.b * share);
        let mut rgb = at(1.);
        if !in_gamut(rgb) {
            let (mut inside, mut outside) = (0f32, 1f32);
            for _ in 0..20 {
                let share = f32::midpoint(inside, outside);
                if in_gamut(at(share)) {
                    inside = share;
                } else {
                    outside = share;
                }
            }
            rgb = at(inside);
        }
        let [r, g, b] = rgb.map(|c| encoded(c.clamp(0., 1.)));
        Rgba { r, g, b, a: alpha }.into()
    }
}

fn linear_rgb(l: f32, a: f32, b: f32) -> [f32; 3] {
    let lms = [
        l + 0.396_337_78 * a + 0.215_803_76 * b,
        l - 0.105_561_346 * a - 0.063_854_17 * b,
        l - 0.089_484_18 * a - 1.291_485_5 * b,
    ]
    .map(|c| c * c * c);
    [
        4.076_741_7 * lms[0] - 3.307_711_6 * lms[1] + 0.230_969_94 * lms[2],
        -1.268_438 * lms[0] + 2.609_757_4 * lms[1] - 0.341_319_38 * lms[2],
        -0.004_196_086_3 * lms[0] - 0.703_418_6 * lms[1] + 1.707_614_7 * lms[2],
    ]
}

fn in_gamut(rgb: [f32; 3]) -> bool {
    rgb.iter().all(|c| (-1e-5..=1. + 1e-5).contains(c))
}

/// Whether `fg` reads at `ratio` on each of `grounds`.
pub fn reads(fg: Hsla, grounds: &[Hsla], ratio: f32) -> bool {
    let y = luminance(fg);
    grounds.iter().all(|g| contrast(y, luminance(*g)) >= ratio)
}

/// `fg` made to read at `ratio` on each of `grounds`: itself when it
/// does; else its hue at the lightness nearest its own that does; else,
/// when no lightness of it does, black or white, whichever reads better.
pub fn readable(fg: Hsla, grounds: &[Hsla], ratio: f32) -> Hsla {
    if reads(fg, grounds, ratio) {
        return fg;
    }
    // Aim a little past the ratio, so rounding back to a color keeps it.
    let aim = ratio * 1.002;
    let lab = Oklab::of(fg);
    let ys = || grounds.iter().map(|g| luminance(*g));
    let under = ys().map(|y| (y + 0.05) / aim - 0.05).fold(1., f32::min);
    let over = ys().map(|y| (y + 0.05) * aim - 0.05).fold(0., f32::max);
    let darker = (under >= 0.).then(|| at_luminance(lab, fg.a, under, false));
    let lighter = (over <= 1.).then(|| at_luminance(lab, fg.a, over, true));
    let nearest = [darker, lighter]
        .into_iter()
        .flatten()
        .filter(|c| reads(*c, grounds, ratio))
        .min_by(|x, y| {
            let far = |c: &Hsla| (Oklab::of(*c).l - lab.l).abs();
            far(x).total_cmp(&far(y))
        });
    nearest.unwrap_or_else(|| {
        let worst = |c: Hsla| {
            let y = luminance(c);
            ys().map(|g| contrast(y, g)).fold(21., f32::min)
        };
        let (black, white) = (gpui::black().opacity(fg.a), gpui::white().opacity(fg.a));
        if worst(black) >= worst(white) {
            black
        } else {
            white
        }
    })
}

/// `color` made darker than each of `grounds` by `ratio` at least, as
/// `readable` would move it but only down, its hue kept: what lies under
/// them (the window's frame under its cards). Black where nothing darker
/// stands that far from the darkest of them.
pub fn below(color: Hsla, grounds: &[Hsla], ratio: f32) -> Hsla {
    let aim = ratio * 1.002;
    let under = grounds
        .iter()
        .map(|g| (luminance(*g) + 0.05) / aim - 0.05)
        .fold(1., f32::min);
    if luminance(color) <= under {
        color
    } else if under <= 0. {
        gpui::black().opacity(color.a)
    } else {
        at_luminance(Oklab::of(color), color.a, under, false)
    }
}

/// The color on the way from `from` to `to` (in Oklab) that stands
/// `ratio` from `from` by contrast, at `from`'s opacity; `to` where even it
/// stands nearer: a ground a set step from another, towards a third (a
/// card's bars, from the files towards the window's frame).
pub fn along(from: Hsla, to: Hsla, ratio: f32) -> Hsla {
    let (a, b, y) = (Oklab::of(from), Oklab::of(to), luminance(from));
    let at = |share: f32| a.mix(b, share).to_hsla(from.a);
    if contrast(y, luminance(to)) <= ratio {
        return at(1.);
    }
    let (mut near, mut far) = (0f32, 1f32);
    for _ in 0..24 {
        let share = f32::midpoint(near, far);
        if contrast(y, luminance(at(share))) < ratio {
            near = share;
        } else {
            far = share;
        }
    }
    at(far)
}

/// The color nearest `from` on the way to `to` (in Oklab) of which
/// `holds`, at `from`'s opacity: `holds` turns once along the way and holds
/// at `to`, which is the answer where nothing nearer holds. Found by
/// halving, to what `f32` tells apart, and aimed no further: where two
/// guards that each aim a little past their ratio leave nothing between
/// their aims, what lies between their ratios is found (the accent under
/// white that marks a dark chrome, `theme::on_mark`).
pub fn nearest(from: Hsla, to: Hsla, holds: impl Fn(Hsla) -> bool) -> Hsla {
    let (a, b) = (Oklab::of(from), Oklab::of(to));
    let at = |share: f32| a.mix(b, share).to_hsla(from.a);
    let (mut near, mut far) = (0f32, 1f32);
    for _ in 0..32 {
        let share = f32::midpoint(near, far);
        if holds(at(share)) {
            far = share;
        } else {
            near = share;
        }
    }
    if far < 1. { at(far) } else { to }
}

/// `fg` made to read at `ratio` on the fill `ground`, and the fill: `fg`
/// kept on its side of the fill, lighter or darker, as its desktop or
/// `ink_on` chose it, and moved there in lightness, its hue kept, as
/// little as reads; when even that side's end (white, black) falls short,
/// `fg` is that end and the fill moves away from it until it reads. Text
/// never crosses to the other side (ADR-071, point 5, amended 2026-12-07):
/// a desktop's white on its middle blue made dark gray reads at 4.5:1 by
/// WCAG 2's ratio, and poorly to the eye.
pub fn readable_on(fg: Hsla, ground: Hsla, ratio: f32) -> (Hsla, Hsla) {
    if reads(fg, &[ground], ratio) {
        return (fg, ground);
    }
    let (y, under) = (luminance(fg), luminance(ground));
    let lighter = if (y - under).abs() > f32::EPSILON {
        y > under
    } else {
        ink_on(ground, gpui::white(), gpui::black(), ratio) == gpui::white()
    };
    // Aim a little past the ratio, so rounding back to a color keeps it.
    let aim = ratio * 1.002;
    let lab = Oklab::of(fg);
    let moved = if lighter {
        let over = (under + 0.05) * aim - 0.05;
        (over <= 1.).then(|| at_luminance(lab, fg.a, over, true))
    } else {
        let below = (under + 0.05) / aim - 0.05;
        (below >= 0.).then(|| at_luminance(lab, fg.a, below, false))
    };
    if let Some(fg) = moved.filter(|fg| reads(*fg, &[ground], ratio)) {
        return (fg, ground);
    }
    let end = if lighter {
        gpui::white()
    } else {
        gpui::black()
    }
    .opacity(fg.a);
    (end, readable(ground, &[end], ratio))
}

/// The translucent color that, laid over `ground` (as gpui lays one, in
/// sRGB), shows `seen`: the way from one to the other carried on to the
/// edge of sRGB, at the opacity that comes back to `seen`. Laid over
/// another ground it makes the same change there, so a hover reads on
/// the chrome as on what is read, and over a ground that lets the desktop
/// through it tints it without hiding what is behind (ADR-119). `seen`
/// as `ground` is nothing to lay.
pub fn overlay(ground: Hsla, seen: Hsla) -> Hsla {
    let (from, to) = (ground.to_rgb(), seen.to_rgb());
    let from = [from.r, from.g, from.b];
    let way = [to.r - from[0], to.g - from[1], to.b - from[2]];
    // How many times the way fits before a channel leaves 0 to 1.
    let reach = from
        .iter()
        .zip(way)
        .filter(|(_, d)| d.abs() > 1e-4)
        .map(|(c, d)| if d > 0. { (1. - c) / d } else { -c / d })
        .fold(f32::INFINITY, f32::min);
    if !reach.is_finite() {
        return seen.opacity(0.);
    }
    if reach <= 1. {
        return seen;
    }
    let [r, g, b] = [0, 1, 2].map(|i| (from[i] + way[i] * reach).clamp(0., 1.));
    Rgba {
        r,
        g,
        b,
        a: 1. / reach,
    }
    .into()
}

/// `lab`'s hue at the lightness whose luminance is `target`: the lightest
/// at or under it, or (`over`) the darkest at or over it.
fn at_luminance(lab: Oklab, alpha: f32, target: f32, over: bool) -> Hsla {
    let at = |l: f32| Oklab { l, ..lab }.to_hsla(alpha);
    let (mut dark, mut light) = (0f32, 1f32);
    for _ in 0..24 {
        let l = f32::midpoint(dark, light);
        if luminance(at(l)) < target {
            dark = l;
        } else {
            light = l;
        }
    }
    at(if over { light } else { dark })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::rgb;

    fn hex(value: u32) -> Hsla {
        rgb(value).into()
    }

    #[test]
    fn below_is_darker_than_every_ground_by_the_ratio() {
        for grounds in [
            [hex(0xfafafa), hex(0xf0f0f0)],
            [hex(0x1e1e1e), hex(0x262626)],
        ] {
            let frame = below(grounds[0], &grounds, 1.08);
            for ground in grounds {
                assert!(luminance(frame) < luminance(ground));
                assert!(ratio(frame, ground) >= 1.08, "{}", ratio(frame, ground));
            }
            // Not much further.
            assert!(grounds.iter().any(|g| ratio(frame, *g) < 1.1));
        }
        // Nothing darker than black: black.
        assert_eq!(below(hex(0x050505), &[hex(0x050505)], 1.08), gpui::black());
    }

    #[test]
    fn along_stands_the_ratio_from_where_it_starts() {
        for (from, to) in [
            (hex(0xfafafa), hex(0xefefef)),
            (hex(0xfaf9f9), hex(0xeeeeed)),
            (hex(0x1e1e1e), hex(0x303030)),
            (hex(0xfbfaed), hex(0xdbdbce)),
        ] {
            let m = along(from, to, 1.07);
            let (yf, yt, y) = (luminance(from), luminance(to), luminance(m));
            assert!(yf.min(yt) <= y && y <= yf.max(yt));
            assert!((ratio(m, from) - 1.07).abs() < 0.002, "{}", ratio(m, from));
            // Its hue on the way: a warm gray towards a warm gray.
            let (lf, lt, lm) = (Oklab::of(from), Oklab::of(to), Oklab::of(m));
            assert!(lm.b >= lf.b.min(lt.b) - 1e-3 && lm.b <= lf.b.max(lt.b) + 1e-3);
        }
        // Where the way is shorter than the ratio: its end.
        let to = hex(0xf6f6f6);
        assert!(close(along(hex(0xfafafa), to, 1.07), to));
    }

    fn close(a: Hsla, b: Hsla) -> bool {
        let (a, b) = (a.to_rgb(), b.to_rgb());
        [a.r - b.r, a.g - b.g, a.b - b.b]
            .iter()
            .all(|d| d.abs() < 1.5 / 255.)
    }

    #[test]
    fn oklab_goes_there_and_back() {
        for value in [0x000000, 0xffffff, 0x2f6feb, 0xff9632, 0x1e8e3e, 0x7f7f7f] {
            let color = hex(value);
            assert!(close(Oklab::of(color).to_hsla(1.), color), "{value:06x}");
        }
        let white = Oklab::of(gpui::white());
        assert!((white.l - 1.).abs() < 1e-3 && white.chroma() == 0.);
    }

    #[test]
    fn a_color_srgb_lacks_loses_chroma_not_lightness() {
        // A vivid blue at the lightness of a pale gray: sRGB has no such
        // blue, so it comes back paler, at that lightness.
        let vivid = Oklab {
            l: 0.9,
            a: -0.05,
            b: -0.3,
        };
        let back = Oklab::of(vivid.to_hsla(1.));
        assert!((back.l - 0.9).abs() < 2e-3, "{back:?}");
        assert!(back.chroma() < vivid.chroma());
    }

    #[test]
    fn contrast_is_wcag_s() {
        assert!((ratio(gpui::black(), gpui::white()) - 21.).abs() < 1e-3);
        // #767676 is the lightest gray that reads at 4.5:1 on white.
        assert!(ratio(hex(0x767676), gpui::white()) >= 4.5);
        assert!(ratio(hex(0x777777), gpui::white()) < 4.5);
    }

    #[test]
    fn a_color_that_reads_is_left_as_it_is() {
        let fg = hex(0x1f1f1f);
        assert_eq!(readable(fg, &[hex(0xfafafa)], 4.5), fg);
    }

    #[test]
    fn a_color_that_does_not_read_moves_the_least_keeping_its_hue() {
        let warning = hex(0xb26a00);
        let ground = hex(0xfafafa);
        let moved = readable(warning, &[ground], 4.5);
        assert!(ratio(moved, ground) >= 4.5);
        assert!(ratio(moved, ground) < 4.6, "no further than it needs");
        let (was, now) = (Oklab::of(warning), Oklab::of(moved));
        assert!(now.l < was.l, "darker on a light ground");
        let hue = |c: Oklab| c.b.atan2(c.a);
        assert!((hue(was) - hue(now)).abs() < 0.02);
    }

    #[test]
    fn a_color_reads_on_every_ground_given() {
        let grounds = [hex(0xfafafa), hex(0xf0f0f0), hex(0xe9eef7)];
        let moved = readable(hex(0x707070), &grounds, 4.5);
        assert!(reads(moved, &grounds, 4.5));
    }

    #[test]
    fn white_on_a_light_fill_turns_dark() {
        let fill = hex(0x6ea8fe);
        let on = readable(gpui::white(), &[fill], 4.5);
        assert!(ratio(on, fill) >= 4.5);
        assert!(luminance(on) < luminance(fill));
    }

    #[test]
    fn an_overlay_shows_on_its_ground_what_was_seen_and_the_same_change_elsewhere() {
        let (ground, seen) = (hex(0xfafafa), hex(0xe9eef7));
        let hover = overlay(ground, seen);
        assert!(hover.a > 0. && hover.a < 1.);
        assert!(close(ground.blend(hover), seen));
        // On a darker ground, darker still, by about as much.
        let chrome = hex(0xebebed);
        let on = chrome.blend(hover);
        assert!(luminance(on) < luminance(chrome));
        let (here, there) = (ratio(seen, ground), ratio(on, chrome));
        assert!((here - there).abs() < 0.02, "{here} {there}");
        // Nothing to change: nothing laid.
        assert!(overlay(ground, ground).a.abs() < f32::EPSILON);
    }

    #[test]
    fn a_fill_no_text_reads_on_moves_away_from_its_text() {
        // Neither black nor white reads at 7:1 on a fill of middle
        // lightness: the fill gives way.
        let fill = hex(0x7f5c7c);
        assert!(!reads(gpui::white(), &[fill], 7.) && !reads(gpui::black(), &[fill], 7.));
        let (on, fill) = readable_on(gpui::white(), fill, 7.);
        assert!(ratio(on, fill) >= 7., "{}", ratio(on, fill));
    }

    fn hue(color: Hsla) -> f32 {
        let lab = Oklab::of(color);
        lab.b.atan2(lab.a)
    }

    #[test]
    fn a_text_keeps_its_side_and_the_fill_gives_way() {
        // Linux Mint's selection, white on its blue (3:1): the dark gray
        // that reads at 4.5:1 reads poorly to the eye. The text stays
        // white; the blue deepens, its hue kept, no further than it needs.
        let (blue, white) = (hex(0x1f9ede), gpui::white());
        assert!(reads(hex(0x2f2f2f), &[blue], 4.4));
        let (on, fill) = readable_on(white, blue, 4.5);
        assert_eq!(on, white);
        assert!((4.5..4.6).contains(&ratio(on, fill)), "{}", ratio(on, fill));
        assert!(luminance(fill) < luminance(blue));
        assert!((hue(fill) - hue(blue)).abs() < 0.02);
        // A dark text darkens before its fill moves, and stays dark.
        let (gray, pale) = (hex(0x606060), hex(0xc8dcf0));
        let (on, fill) = readable_on(gray, pale, 4.5);
        assert_eq!(fill, pale);
        assert!(luminance(on) < luminance(gray) && ratio(on, fill) >= 4.5);
        // A light gray goes as far as white, then the fill gives way.
        let (on, fill) = readable_on(hex(0xdddddd), blue, 4.5);
        assert_eq!(on, white);
        assert!(ratio(on, fill) >= 4.5 && luminance(fill) < luminance(blue));
        // What reads is left as it is.
        let black = hex(0x000000);
        assert_eq!(readable_on(black, blue, 4.5), (black, blue));
    }

    /// How far a desktop's selection gives way under its white (ADR-071,
    /// point 5): the text keeps its side, the fill moves in lightness, its
    /// hue kept, Oklab's lightness recorded at 4.5:1 and 7:1. Of desktops'
    /// own selections, Breeze's blue moves most. Yaru's yellow is deep
    /// enough for white already (4.52:1) and moves at 7:1 alone. A pale
    /// fill under white, which none of these draws, moves across most of
    /// the range: the text is never turned.
    #[test]
    fn how_far_a_desktop_s_selection_gives_way() {
        for (name, fill, normal, more) in [
            ("Breeze", 0x3daee9, 0.150, 0.253),
            ("Mint-Y-Aqua", 0x1f9ede, 0.101, 0.204),
            ("Yaru", 0xe95420, 0.052, 0.159),
            ("Yaru-yellow", 0xa86800, 0., 0.105),
            ("Yaru-yellow-dark", 0xa26400, 0., 0.089),
            ("adw-gtk3", 0x3584e4, 0.043, 0.146),
            ("a pale blue", 0xa8d8ff, 0.297, 0.400),
        ] {
            let fill = hex(fill);
            for (at, recorded) in [(4.5, normal), (7., more)] {
                let (on, moved) = readable_on(gpui::white(), fill, at);
                assert_eq!(on, gpui::white(), "{name}");
                assert!(reads(on, &[moved], at), "{name}");
                let by = Oklab::of(fill).l - Oklab::of(moved).l;
                assert!((by - recorded).abs() < 0.005, "{name} at {at}: {by}");
                assert!(
                    by < 0.005 || (hue(moved) - hue(fill)).abs() < 0.02,
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn at_the_dark_end_the_fill_lightens_under_black() {
        // A dark gray on a dark purple: even black falls short at 4.5:1.
        // The text is black; the fill lightens, its hue kept, no further
        // than the aim a little past the ratio.
        let (text, fill) = (hex(0x303030), hex(0x5a3d6e));
        assert!(!reads(gpui::black(), &[fill], 4.5));
        let (on, moved) = readable_on(text, fill, 4.5);
        assert_eq!(on, gpui::black());
        assert!(luminance(moved) > luminance(fill));
        let r = ratio(on, moved);
        assert!((4.5..4.52).contains(&r), "{r}");
        assert!((hue(moved) - hue(fill)).abs() < 0.02);
    }

    #[test]
    fn a_text_as_light_as_its_fill_takes_the_side_ink_on_would() {
        // No side to keep: the one `ink_on` chooses for the fill. Black
        // reads on Mint's blue and white does not: darker.
        let blue = hex(0x1f9ede);
        assert_eq!(
            ink_on(blue, gpui::white(), gpui::black(), 4.5),
            gpui::black()
        );
        let (on, fill) = readable_on(blue, blue, 4.5);
        assert_eq!(fill, blue);
        assert!(luminance(on) < luminance(blue) && reads(on, &[fill], 4.5));
        // White reads on a deep blue and black does not: lighter.
        let deep = hex(0x2e5e8e);
        assert_eq!(
            ink_on(deep, gpui::white(), gpui::black(), 4.5),
            gpui::white()
        );
        let (on, fill) = readable_on(deep, deep, 4.5);
        assert_eq!(fill, deep);
        assert!(luminance(on) > luminance(deep) && reads(on, &[fill], 4.5));
    }

    #[test]
    fn a_translucent_text_keeps_its_opacity() {
        // At its side's end, white at its opacity, the fill giving way as
        // under white.
        let blue = hex(0x1f9ede);
        let white = gpui::white().opacity(0.6);
        let (on, fill) = readable_on(white, blue, 4.5);
        assert_eq!(on, white);
        assert_eq!(fill, readable_on(gpui::white(), blue, 4.5).1);
        // Moved on its side, at its opacity.
        let (gray, pale) = (hex(0x606060).opacity(0.7), hex(0xc8dcf0));
        let (on, fill) = readable_on(gray, pale, 4.5);
        assert_eq!(fill, pale);
        assert!((on.a - 0.7).abs() < 1e-6 && luminance(on) < luminance(gray));
    }

    #[test]
    fn the_nearest_that_holds_lies_at_the_ratio_itself() {
        // Mint's blue deepened for white no longer marks Mint-Y-Dark's
        // ground at 3:1; the blue itself does. The deepest between them that
        // does stands at 3:1 itself, short of the margin `readable` aims
        // past, and white still reads on it.
        let (ground, blue) = (hex(0x2e2e33), hex(0x1f9ede));
        let deep = readable(blue, &[gpui::white()], 4.5);
        assert!(!reads(deep, &[ground], 3.));
        let found = nearest(deep, blue, |c| reads(c, &[ground], 3.));
        let r = ratio(found, ground);
        assert!((3.0..3.001).contains(&r), "{r}");
        assert!(reads(gpui::white(), &[found], 4.5));
        assert!((hue(found) - hue(blue)).abs() < 0.02);
        // Holding at once, `from`; nowhere short of `to`, `to`.
        assert!(close(nearest(deep, blue, |_| true), deep));
        assert_eq!(nearest(deep, blue, |c| c == blue), blue);
    }

    #[test]
    fn lightness_contrast_is_apca_s() {
        // APCA's own figures for black on white and white on black.
        let (black, white) = (gpui::black(), gpui::white());
        assert!((lightness_contrast(black, white) - 106.04).abs() < 0.05);
        assert!((lightness_contrast(white, black) + 107.88).abs() < 0.05);
        assert!(lightness_contrast(white, white).abs() < f32::EPSILON);
        // On a middle blue white stands out more than dark gray, which
        // WCAG 2's ratio says the other way round (3.0 against 4.4).
        let blue = hex(0x1f9ede);
        assert!((lightness_contrast(white, blue) + 61.5).abs() < 0.2);
        assert!((lightness_contrast(hex(0x303030), blue) - 41.4).abs() < 0.2);
        assert!(ratio(white, blue) < ratio(hex(0x303030), blue));
    }

    #[test]
    fn an_ink_is_the_one_that_reads_else_the_one_that_stands_out() {
        let (white, dark) = (gpui::white(), hex(0x1f1f1f));
        // Neither reads at 4.5:1 on Mint's blue, white nor Mint-Y's text:
        // white stands out more. A darker text reads there: it.
        let blue = hex(0x1f9ede);
        assert_eq!(ink_on(blue, white, hex(0x303030), 4.5), white);
        assert_eq!(ink_on(blue, white, dark, 4.5), dark);
        // Only the dark one reads on Gruvbox's bright orange: it.
        assert_eq!(
            ink_on(hex(0xfe8019), white, hex(0x282828), 4.5),
            hex(0x282828)
        );
        // Only white reads on a deep blue.
        assert_eq!(ink_on(hex(0x2f6feb), white, dark, 4.5), white);
        // Both read on a pale yellow: the dark one stands out more.
        assert_eq!(ink_on(hex(0xfff3b0), white, dark, 1.), dark);
    }
}
