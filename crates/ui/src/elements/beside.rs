//! A row of texts and what acts on them (a setting's control, a plugin's
//! switch): side by side while the texts keep their widest word, and their
//! share of the row (or, texts that `fit`, their own widest line where
//! that is shorter), beside the end at its narrowest; else the end on a
//! line of its own under them, against the right edge. A text narrowed
//! below its widest word cuts it ("themse / lves"), and a control pushed
//! past the row runs off the card: neither happens, at any width or text
//! size, but for a word wider than the whole row, which no width keeps
//! whole (below).
//!
//! The row is a wrapping flex line laid out by taffy. The texts start at
//! `share` of the row, and a flex item never starts narrower than its
//! least width, a text's widest word (vendored gpui 0061): they start at
//! the wider of the two. That least width is never wider than the row:
//! a word wider than the whole row (a file's name of one long word, in a
//! toast) takes the row and is broken between its letters, as a label
//! wider than its column is (`labels::column`). Wider, it would run out
//! of the row, at the left, where the line is laid against its end, over
//! what is drawn beside (a toast's glyph); where texts still run out of
//! their row, the log says so (`prepaint`), for the window checks.
//!
//! Texts that `fit` start at the narrower of the share and their own
//! widest line: their flex basis fits their content within the share,
//! held in a block, measured as wide as its widest line within the room
//! it is given. A short sentence beside buttons that fit with it stays on
//! one line with them (a toast's Show and Undo), and the share still
//! keeps a long one from being squeezed. Only texts made of text and
//! blocks of it measure so: taffy measures a flex row that keeps to one
//! line (an icon beside a note, `controls::noted`; a title beside its
//! badge) at its whole length, whatever the room, so texts holding one
//! would start wider than the share and put the end under them where it
//! sat beside (a setting's row whose notes are long). Those keep the
//! share. The end's narrowest and natural widths are
//! measured on it before the line is laid out, and the widths of its
//! versions where it holds a `Fit` (`adaptive::versions_laid_out`): a
//! choice's buttons, else its dropdown. In the line it starts at the width
//! it takes in what the texts' share leaves it, chosen once the row's
//! width is known (its flex basis fits its content within the row, vendored
//! gpui 0079): its first version that fits there, else anything from its
//! narrowest to its natural width (a field narrowing), never wider than
//! that room. Where nothing of it fits there, it starts at what it takes in
//! the whole row, and goes to the next line. Where it fits, the texts take
//! the rest: a dropdown in place of the buttons leaves them the buttons'
//! room. Alone on its line, the end grows to its natural width, and its
//! `Fit` draws the first version that fits the line.
//!
//! The room is the share's, not the texts' widest word nor their widest
//! line, which the end cannot know before the line is laid out: where that
//! word is wider than the share, a version chosen for the share that no
//! longer fits beside it goes to the next line, where a narrower one would
//! have stayed; where texts that fit are shorter than the share, the end
//! keeps the version chosen for the share's room, though a wider one would
//! fit.
//!
//! It is a flex item along the width (its basis nothing, growing into
//! the room): hold it in a row (a card's row) or a block (a `div`), never
//! as a column's child, where that basis would be its height and a
//! panel sized by what it holds would leave it out (About's line, until
//! it was held in a block).
//!
//! The end is drawn where its place in the line falls, laid out there in
//! `prepaint` as an adaptive row's version is: one line tall, its height
//! does not depend on its width. Its place is as tall as the line, the
//! end centered in it as a plain row centers it. The texts are an ordinary
//! child, as tall as they wrap.

use crate::sides::Sides;
use gpui::{
    AlignItems, AlignSelf, AnyElement, App, AvailableSpace, Bounds, Display, Div, Element,
    ElementId, FlexWrap, GlobalElementId, InspectorElementId, IntoElement, JustifyContent,
    LayoutId, Length, ParentElement as _, Pixels, Style, Styled as _, Window, div, fit_content, px,
    relative, size,
};

/// The gap between the texts and the end, and between their lines, at
/// 100 %: a card row's (`settings_view::card_row`, `gap_4`).
const GAP: f32 = 16.;
const LINE_GAP: f32 = 8.;
/// How much faster the texts grow than the end: beside them, the end keeps
/// the width it was given, and only grows on a line of its own.
const TEXTS_FIRST: f32 = 1e6;

/// The widths the end takes.
enum Widths {
    /// With each version of the `Fit` it holds, in the `Fit`'s order: a
    /// version's or none between two.
    Versions(Vec<Pixels>),
    /// Any from its narrowest to its natural width.
    Between(Pixels, Pixels),
}

impl Widths {
    /// What the end measures `narrowest` and `natural`, the widths of the
    /// versions of the `Fit`s it holds laid out with it: the versions of
    /// one, the rest of the end as it is (its natural width holds the
    /// `Fit` at its widest).
    fn of(narrowest: Pixels, natural: Pixels, laid_out: &[Vec<Pixels>]) -> Self {
        match laid_out {
            [versions] if versions.len() > 1 => {
                let widest = versions.iter().copied().fold(px(0.), Pixels::max);
                Self::Versions(
                    versions
                        .iter()
                        .map(|&version| (natural - widest + version).max(px(0.)))
                        .collect(),
                )
            }
            _ => Self::Between(narrowest, natural.max(narrowest)),
        }
    }

    /// The width the end takes in `room`, where it fits there: its first
    /// version no wider, else as wide as the room between its narrowest
    /// and its natural width.
    fn within(&self, room: Pixels) -> Option<Pixels> {
        match self {
            Self::Versions(widths) => widths.iter().copied().find(|&width| width <= room),
            &Self::Between(narrowest, natural) => (narrowest <= room).then(|| room.min(natural)),
        }
    }
}

pub struct Beside {
    texts: AnyElement,
    end: AnyElement,
    share: f32,
    /// The texts start at their widest line where it is narrower than the
    /// share (`fit`).
    fit: bool,
}

/// `texts` and `end` side by side, or `end` under `texts` where the texts
/// would be narrower than their widest word. The texts keep `share` of the
/// row, a fraction, whatever the end.
pub fn beside(texts: impl IntoElement, end: Div, share: f32) -> Beside {
    Beside {
        texts: texts.into_any_element(),
        // As wide as its place in the line: laid out on its own, a row is
        // as wide as what it holds whatever room it is given, so what
        // holds the end takes that place, and the end shrinks to it (a
        // `Fit` picking the version that fits there), against its right
        // edge by an automatic margin: one narrower than its narrowest
        // still starts where the texts do and runs out at the right.
        // As tall as its line, the end centered in it as a row centers what
        // it holds, its pixels rounded once.
        end: div()
            .size_full()
            .flex()
            .items_center()
            // Narrower than its narrowest where the line is, what it
            // holds giving way as it can (an empty revert slot).
            .child(
                div()
                    .margin_start_auto()
                    .min_w_0()
                    .flex()
                    .child(end.min_w_0()),
            )
            .into_any_element(),
        share,
        fit: false,
    }
}

impl Beside {
    /// Texts made of text and blocks of it (a toast's sentence), never of
    /// a row that keeps to one line: they keep less than their share where
    /// their widest line is narrower, so a line that fits whole beside the
    /// end stays whole, the end beside it.
    #[must_use]
    pub fn fit(mut self) -> Self {
        self.fit = true;
        self
    }
}

impl IntoElement for Beside {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

/// The place left in the line for the end, and the texts' own.
pub struct Laid {
    end: LayoutId,
    texts: LayoutId,
}

impl Element for Beside {
    type RequestLayoutState = Laid;
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Laid) {
        let scale = crate::sizes::Scale::of(window);
        let tall = AvailableSpace::MaxContent;
        let ((narrowest, natural), laid_out) = super::adaptive::versions_laid_out(|| {
            let narrowest =
                self.end
                    .layout_as_root(size(AvailableSpace::MinContent, tall), window, cx);
            let natural = self
                .end
                .layout_as_root(AvailableSpace::max_size(), window, cx);
            (narrowest, natural)
        });
        let widths = Widths::of(narrowest.width, natural.width, &laid_out);
        let texts = self.texts.request_layout(window, cx);
        // Its least width left automatic: the texts' widest word, no wider
        // than the row (its size, which the flex basis stands for, clamps
        // that least width, CSS's specified size suggestion). Texts that
        // fit are held in a block, measured within the share as wide as
        // their widest line.
        let held = window.request_layout(
            Style {
                size: size(Length::Definite(relative(1.)), Length::Auto),
                display: if self.fit {
                    Display::Block
                } else {
                    Display::Flex
                },
                flex_basis: if self.fit {
                    fit_content(relative(self.share))
                } else {
                    Length::Definite(relative(self.share))
                },
                flex_grow: TEXTS_FIRST,
                flex_shrink: 1.,
                ..Style::default()
            },
            [texts],
            cx,
        );
        let (gap, share) = (scale.px(GAP), self.share);
        let height = natural.height.max(narrowest.height);
        let end = window.request_measured_layout(
            Style {
                // Measured within the whole row, which it says it takes
                // beside the texts' share or, failing that, on its own.
                flex_basis: fit_content(relative(1.)),
                flex_grow: 1.,
                flex_shrink: 1.,
                // As tall as its line, never lower than the end. No least
                // width: in a line it shares it never shrinks (the line
                // holds both starts), and alone in one narrower than its
                // narrowest it takes the line, the end running out at the
                // right rather than the left.
                align_self: Some(AlignSelf::Stretch),
                min_size: size(
                    Length::Definite(px(0.).into()),
                    Length::Definite(height.into()),
                ),
                max_size: size(Length::Definite(natural.width.into()), Length::Auto),
                ..Style::default()
            },
            move |known, available, _, _| {
                let width = known.width.unwrap_or_else(|| match available.width {
                    AvailableSpace::MinContent => narrowest.width,
                    AvailableSpace::MaxContent => natural.width,
                    AvailableSpace::Definite(row) => widths
                        .within(row - gap - row * share)
                        .or_else(|| widths.within(row))
                        .unwrap_or(narrowest.width),
                });
                size(width, known.height.unwrap_or(height))
            },
        );
        let row = window.request_layout(
            Style {
                display: Display::Flex,
                flex_wrap: FlexWrap::Wrap,
                align_items: Some(AlignItems::Center),
                justify_content: Some(JustifyContent::FlexEnd),
                gap: size(scale.px(GAP).into(), scale.px(LINE_GAP).into()),
                flex_basis: Length::Definite(px(0.).into()),
                flex_grow: 1.,
                flex_shrink: 1.,
                min_size: size(Length::Definite(px(0.).into()), Length::Auto),
                ..Style::default()
            },
            [held, end],
            cx,
        );
        (row, Laid { end, texts: held })
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        row: Bounds<Pixels>,
        laid: &mut Laid,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Texts that run out of their row are drawn over what is beside it
        // (a toast's glyph, at the left, where the line is laid against its
        // end): said, for the window checks to find (`just a11y-check`),
        // once for each row so laid, not again each frame it is drawn.
        let texts = window.layout_bounds(laid.texts);
        let slack = px(0.5);
        if (texts.left() < row.left() - slack || texts.right() > row.right() + slack)
            && ran_out_anew(row, texts)
        {
            tracing::warn!(
                texts = ?texts,
                row = ?row,
                "texts run out of their row (elements::beside)"
            );
        }
        self.texts.prepaint(window, cx);
        let at = window.layout_bounds(laid.end);
        self.end.layout_as_root(
            size(
                AvailableSpace::Definite(at.size.width),
                AvailableSpace::Definite(at.size.height),
            ),
            window,
            cx,
        );
        self.end.prepaint_at(at.origin, window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Laid,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.texts.paint(window, cx);
        self.end.paint(window, cx);
    }
}

/// How many rows whose texts ran out are remembered as said: a row laid
/// so is said once, a row laid otherwise again (wider, its texts of
/// another size), and the memory is forgotten whole once full. Another
/// text laid to the very same sizes is not said again: what is laid is
/// all a row knows here, and the window checks need one line of it.
const RAN_OUT_SAID: usize = 64;

/// Whether texts running out of `row` as `texts` lie were not said yet
/// (`prepaint`): drawn again each frame, a row laid the same is said once,
/// wherever it is drawn (a toast sliding in moves it whole), as the row's
/// size and where the texts lie in it say. The window's thread alone lays
/// rows out.
fn ran_out_anew(row: Bounds<Pixels>, texts: Bounds<Pixels>) -> bool {
    thread_local! {
        static SAID: std::cell::RefCell<std::collections::HashSet<[u32; 6]>> =
            std::cell::RefCell::default();
    }
    let key = [
        row.size.width,
        row.size.height,
        texts.origin.x - row.origin.x,
        texts.origin.y - row.origin.y,
        texts.size.width,
        texts.size.height,
    ]
    .map(|v| f32::from(v).to_bits());
    SAID.with_borrow_mut(|said| {
        if said.len() >= RAN_OUT_SAID {
            said.clear();
        }
        said.insert(key)
    })
}

#[cfg(test)]
mod tests {
    use super::{RAN_OUT_SAID, Widths, ran_out_anew};
    use gpui::{Bounds, point, px, size};

    /// Texts running out of a row are said once while the row is drawn
    /// the same, frame after frame and wherever it moves (a toast sliding
    /// in), and again once laid otherwise; the memory never grows past
    /// its bound.
    #[test]
    fn texts_running_out_are_said_once_a_row() {
        let laid = |x: f32, width: f32| {
            (
                Bounds::new(point(px(x), px(10.)), size(px(width), px(40.))),
                Bounds::new(point(px(x - 12.), px(10.)), size(px(width + 12.), px(40.))),
            )
        };
        let (row, texts) = laid(20., 200.);
        assert!(ran_out_anew(row, texts));
        assert!(!ran_out_anew(row, texts), "said again the next frame");
        let (moved, moved_texts) = laid(60., 200.);
        assert!(!ran_out_anew(moved, moved_texts), "said again sliding in");
        let (wider, wider_texts) = laid(20., 240.);
        assert!(ran_out_anew(wider, wider_texts), "another row unsaid");
        for width in 0..RAN_OUT_SAID * 2 {
            #[allow(clippy::cast_precision_loss, reason = "a few hundred widths")]
            let (row, texts) = laid(0., 300. + width as f32);
            assert!(ran_out_anew(row, texts));
        }
    }

    /// A choice's buttons (120 px) else its dropdown (80 px), beside a
    /// revert slot: the end is as wide as either with the slot, and
    /// nothing between.
    #[test]
    fn an_end_holding_versions_takes_one_of_their_widths() {
        let widths = Widths::of(px(124.), px(164.), &[vec![px(120.), px(80.)]]);
        assert_eq!(widths.within(px(200.)), Some(px(164.)));
        assert_eq!(widths.within(px(164.)), Some(px(164.)));
        // Not the room between: what the buttons leave goes to the texts.
        assert_eq!(widths.within(px(150.)), Some(px(124.)));
        assert_eq!(widths.within(px(123.)), None);
    }

    /// Versions in the order their `Fit` gives them: the first that fits,
    /// as the `Fit` draws it, even where a later one is wider.
    #[test]
    fn the_first_version_that_fits_is_the_one_drawn() {
        let widths = Widths::of(px(60.), px(90.), &[vec![px(60.), px(90.)]]);
        assert_eq!(widths.within(px(100.)), Some(px(60.)));
        assert_eq!(widths.within(px(59.)), None);
    }

    /// An end without versions (a field) narrows with the room, from its
    /// natural width to its narrowest; as does one holding two `Fit`s,
    /// whose widths do not add up to one choice.
    #[test]
    fn an_end_without_versions_narrows_with_the_room() {
        let widths = Widths::of(px(100.), px(240.), &[]);
        assert_eq!(widths.within(px(300.)), Some(px(240.)));
        assert_eq!(widths.within(px(180.)), Some(px(180.)));
        assert_eq!(widths.within(px(99.)), None);
        let two = Widths::of(px(100.), px(240.), &[vec![px(90.), px(40.)], vec![px(50.)]]);
        assert_eq!(two.within(px(180.)), Some(px(180.)));
        // A `Fit` of one version is no choice.
        let one = Widths::of(px(100.), px(240.), &[vec![px(90.)]]);
        assert_eq!(one.within(px(180.)), Some(px(180.)));
    }
}
