//! Rendering of the Settings dialog (state and behaviour: `settings.rs`).
//!
//! The page is a flat list of children inside one scroll container, so a
//! keyboard stop can be brought into view by its child index. Cards are drawn
//! by giving the first and last row of a group their rounded corners.

use std::collections::HashMap;
use std::rc::Rc;

use crate::sides::Sides;
use crate::sizes::TextSizes;
use crate::sizes::sized;
use crate::theme::Chosen;
use gpui::{
    AnyElement, ClickEvent, Context, Entity, Focusable, MouseButton, SharedString, Window, div,
    prelude::*, px, relative,
};
use skwir_core::collate;
use skwir_core::plugin::{Group, Installer, Lack, PluginInfo};
use skwir_core::settings::{SettingKind, SettingSpec};
use skwir_core::words;
use skwir_core::words::Words;

use crate::controls::{self, ButtonStyle};
use crate::elements::popover::PopoverAnchor;
use crate::input::TextInput;
use crate::settings::{Block, Page, Row, SettingsEvent, SettingsView, Stop};
use crate::theme::Theme;

/// Segmented controls hold at most this many choices, and only while their
/// labels fit beside the row's texts (`elements::adaptive::Fit`); otherwise
/// a dropdown.
pub(crate) const SEGMENTED_MAX: usize = 4;
const TEXT_WIDTH: f32 = 260.;
/// A text field narrows to this before the row's texts give way.
const FIELD_MIN: f32 = 160.;
/// A slider's length, and what it narrows to before the texts give way.
const SLIDER_WIDTH: f32 = 200.;
const SLIDER_MIN: f32 = 96.;
/// A table's titles keep this much width whatever the controls beside
/// them.
const TEXTS_MIN: f32 = 240.;
/// A row's title and description keep this share of the row whatever the
/// control beside it: the control shrinks, or picks a narrower form (a
/// choice's dropdown). A share, not a width: at a large text size in a
/// narrow window both still fit, the texts wrapping (ADR-117).
const TEXTS_SHARE: f32 = 0.35;

/// How wide a choice is on a table's line, where it is a dropdown: its
/// column's dropdowns line up.
const TABLE_CHOICE: f32 = 210.;

/// The dialog's width: this share of the window, at most `DIALOG_MAX` at
/// 100 % (it grows with the text, ADR-117).
const DIALOG_SHARE: f32 = 0.94;
const DIALOG_MAX: f32 = 920.;
/// The list of pages beside the page, at 100 %.
const PAGES_WIDTH: f32 = 216.;
/// What the page keeps beside the list, at 100 %: a dialog narrower than
/// both gives the list up for the page menu (`lists_pages`).
const PAGE_LEAST: f32 = 360.;
/// The page menu's key in `SettingsView::dropdown`: no setting's, which
/// all have a dot (`plugin_id.name`).
pub(crate) const PAGES_MENU: &str = "pages";

/// Whether the dialog lists its pages beside the page shown: while the
/// page keeps `PAGE_LEAST` there. Narrower, the page's title in the header
/// opens them as a menu (`SettingsView::page_menu`) and the page takes the
/// whole width, so its rows never narrow to a few words a line. The
/// dialog's width is known before layout (the window's, at the text size),
/// as the main window's sidebar's is (`Shell::sidebar_fits`).
pub(crate) fn lists_pages(window: &Window) -> bool {
    lists_pages_at(
        f32::from(crate::title_bar::body(window).size.width),
        crate::sizes::Scale::of(window),
    )
}

/// `lists_pages` in a window `width` px wide, at the text size `scale`.
fn lists_pages_at(width: f32, scale: crate::sizes::Scale) -> bool {
    let dialog = (DIALOG_SHARE * width).min(scale.f(DIALOG_MAX));
    dialog - scale.f(PAGES_WIDTH) >= scale.f(PAGE_LEAST)
}

/// A dropdown of more choices than this opens with a field that narrows
/// them (`settings::Narrowed`): the icon themes, bat's themes.
pub(crate) const FILTERED: usize = 12;
/// The rows a long dropdown shows at once; the rest scroll.
const LONG_ROWS: usize = 12;
const CHOICE_ROW: f32 = 26.;
/// What a font's specimen writes (ADR-073): letters and figures, and for
/// code the shapes that tell characters apart (code, the same in every
/// language).
fn specimen() -> Words {
    words!(
        settings_specimen = "Sphinx of black quartz, judge my vow. 0123456789",
        note = "Written in each font offered, under the list of fonts, to show its letters and figures: a short sentence using most letters of the language (a pangram), then the figures."
    )
}
const SPECIMEN_CODE: &str = "if (x != 0O) { l1 = I[i]; } // => <=";

/// Whether `spec`'s dropdown opens as a list that narrows
/// (`settings::Narrowed`): one of more than `FILTERED` choices; a font's
/// however few the system has, for the specimen its list writes (ADR-073):
/// the code font is offered only the monospaced families, often fewer; and
/// one whose values look like something (`SettingConstraints::swatches`),
/// however few, as that list wears the one highlighted.
pub(crate) fn narrows(spec: &SettingSpec) -> bool {
    spec.constraints.choices.len() > FILTERED
        || crate::settings::FONT_KEYS.contains(&spec.key.as_str())
        || !spec.constraints.swatches.is_empty()
}

/// The settings that warned of something (`SettingSpec::warning`) since
/// the page shown was reached: shown whether it is folded or not until
/// another is, so that a row never goes as its warning does (the room
/// just raised). Never "changed by you".
#[derive(Default)]
pub(crate) struct Warned(std::collections::BTreeSet<String>);

impl Warned {
    /// Those of `specs` that warn now, kept beside those that warned since
    /// the page was reached.
    pub(crate) fn note<'a>(&mut self, specs: impl IntoIterator<Item = &'a SettingSpec>) {
        self.0.extend(
            specs
                .into_iter()
                .filter(|spec| !spec.warning.is_empty())
                .map(|spec| spec.key.clone()),
        );
    }

    /// A page reached: those of `specs` that warn now, and no other.
    pub(crate) fn reached<'a>(&mut self, specs: impl IntoIterator<Item = &'a SettingSpec>) {
        self.0.clear();
        self.note(specs);
    }

    fn holds(&self, key: &str) -> bool {
        self.0.contains(key)
    }
}

/// Whether `spec` is shown while its page is folded (ADR-072): one of the
/// page's essentials, one `revealed` on the page reached (changed by you,
/// asked for by name), or one whose owner warns of something
/// (`SettingSpec::warning`: an index past its room), now or since the page
/// was reached (`warned`): what it says is never left under More settings.
fn shown_folded(
    spec: &SettingSpec,
    revealed: &std::collections::BTreeSet<String>,
    warned: &Warned,
) -> bool {
    spec.essential
        || !spec.warning.is_empty()
        || revealed.contains(&spec.key)
        || warned.holds(&spec.key)
}

/// How many of a folded page's settings (`specs`) its More settings
/// holds: those not [`shown_folded`].
fn fold_holds<'a>(
    specs: impl IntoIterator<Item = &'a SettingSpec>,
    revealed: &std::collections::BTreeSet<String>,
    warned: &Warned,
) -> usize {
    specs
        .into_iter()
        .filter(|spec| !shown_folded(spec, revealed, warned))
        .count()
}

/// The family a font setting's control and specimen are written in when
/// it says Automatic: what its role resolved to (`Theme::font`…).
fn font_role(key: &str, theme: &Theme) -> Option<SharedString> {
    use crate::settings::{CODE_FONT_KEY, FONT_KEY, READING_FONT_KEY};
    match key {
        FONT_KEY => Some(theme.font.clone()),
        READING_FONT_KEY => Some(theme.reading_font.clone()),
        CODE_FONT_KEY => Some(theme.code_font.clone()),
        _ => None,
    }
}

/// The part a text size setting sizes (ADR-117), by its key: its choices
/// are each written at the size they give, in the part's font, as a font's
/// are written in the font they give.
fn size_part(key: &str) -> Option<crate::sizes::Part> {
    crate::sizes::Part::ALL
        .into_iter()
        .find(|part| part.key() == key)
}

/// The rem and the font a text size's `choice` is written in: the part's
/// size at that step, in its font.
fn written_at(
    part: crate::sizes::Part,
    choice: &str,
    theme: &Theme,
) -> (gpui::Pixels, SharedString) {
    use crate::sizes::Part;
    let rem = theme
        .sizes
        .with_step(part, crate::sizes::step_of(Some(choice)))
        .rem(part);
    let font = match part {
        Part::Interface | Part::Files => theme.font.clone(),
        Part::Reading => theme.reading_font.clone(),
        Part::Code => theme.code_font.clone(),
    };
    (rem, font)
}

/// The width of a table's column of a kind of control, its way back
/// included.
fn column_width(kind: SettingKind) -> f32 {
    controls::HEIGHT
        + 8.
        + match kind {
            SettingKind::Toggle => 44.,
            SettingKind::Integer | SettingKind::Number => 140.,
            _ => TABLE_CHOICE,
        }
}

/// Where a row sits in its card.
#[derive(Clone, Copy)]
pub(crate) struct Edge {
    pub(crate) first: bool,
    pub(crate) last: bool,
}

/// A row of a card: a setting, a record, a plugin.
pub(crate) fn card_row(theme: &Theme, edge: Edge) -> gpui::Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_4()
        .px_4()
        .py_3()
        .bg(theme.surface)
        .border_color(theme.border)
        .border_l_1()
        .border_r_1()
        .border_b_1()
        .when(edge.first, |d| d.border_t_1().rounded_t_lg())
        .when(edge.last, gpui::Styled::rounded_b_lg)
}

/// The height of a choice's picture in its list (`swatch`), and on its
/// closed control, which is lower.
const SWATCH_ROW: f32 = 24.;
const SWATCH_CONTROL: f32 = 18.;
/// How much taller a list's row is when its choices have pictures.
const PICTURED_ROW: f32 = 32.;
/// What a row or a control holds around a picture, above and below it.
const AROUND_PICTURE: f32 = 2.;

/// A row's height in pixels: `at_100` at the interface's text size, or its
/// picture's with room around it where that is taller, as a list's row is
/// its text's height or its icon's (ADR-117).
fn row_px(at_100: f32, picture: Option<f32>, theme: &Theme) -> f32 {
    let text = theme.sizes.scale(crate::sizes::Part::Interface).f(at_100);
    picture.map_or(text, |picture| text.max(picture + 2. * AROUND_PICTURE))
}

/// A window in miniature, `height` tall, drawn in a choice's colors
/// (`SettingConstraints::swatches`): its top bar and sidebar in the
/// chrome, the accent in the bar, rows of text on the ground, one chosen.
/// A picture: it keeps its size at any text size.
fn swatch(swatch: &skwir_core::settings::Swatch, height: f32) -> gpui::Div {
    let color = |value: u32| gpui::rgb(value);
    let at = |share: f32| px((height * share).round().max(1.));
    let bar = |value: u32, width: f32| {
        div()
            .flex_none()
            .h(at(0.09))
            .w(at(width))
            .rounded_full()
            .bg(color(value))
    };
    div()
        .w(at(1.6))
        .h(px(height))
        .flex_none()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded_sm()
        .border_1()
        .border_color(color(swatch.line))
        .bg(color(swatch.ground))
        .child(
            div()
                .h(at(0.25))
                .flex_none()
                .px(at(0.08))
                .flex()
                .items_center()
                .bg(color(swatch.chrome))
                .border_b_1()
                .border_color(color(swatch.line))
                .child(bar(swatch.accent, 0.5)),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .child(
                    div()
                        .w(at(0.42))
                        .flex_none()
                        .bg(color(swatch.chrome))
                        .border_end(px(1.))
                        .border_color(color(swatch.line)),
                )
                .child(
                    div()
                        .flex_1()
                        .p(at(0.08))
                        .flex()
                        .flex_col()
                        .justify_around()
                        .child(bar(swatch.text, 0.6))
                        .child(
                            div()
                                .h(at(0.2))
                                .px(at(0.05))
                                .flex()
                                .items_center()
                                .rounded_sm()
                                .bg(color(swatch.selection))
                                .child(bar(swatch.selection_text, 0.45)),
                        )
                        .child(bar(swatch.muted, 0.5)),
                ),
        )
}

/// The place of a row's revert button, held whether or not the row is
/// modified: changing a value or restoring it never moves the texts or the
/// control beside it. Empty, it gives way once the control beside it is at
/// its narrowest and still does not fit (a row of its own at a large text
/// size, `elements::beside`), and only then: it shrinks that much slower.
pub(crate) fn revert_slot(size: f32, button: Option<AnyElement>) -> gpui::Div {
    /// How much slower an empty slot shrinks than the control beside it.
    const LAST: f32 = 1e-4;
    let mut slot = div().size(px(size)).min_w_0();
    slot.style().flex_shrink = Some(if button.is_some() { 0. } else { LAST });
    slot.children(button)
}

/// What a setting row needs, detached from `self` so controls can borrow it.
#[derive(Clone)]
struct Snapshot {
    spec: SettingSpec,
    /// What its control is named: its title, after its section's on a
    /// table's line.
    label: SharedString,
    value: String,
    input: Option<Entity<TextInput>>,
    anchor: PopoverAnchor,
    modified: bool,
    default_text: String,
    /// It can be changed: it is under no switch that is off
    /// (`SettingSpec::under`).
    available: bool,
}

impl Snapshot {
    fn of(row: &Row, view: &SettingsView) -> Self {
        let spec = view.spec_shown(&row.spec);
        Snapshot {
            label: row.spec.title.say().into(),
            spec,
            value: row.value.clone(),
            input: row.input.clone(),
            anchor: row.anchor.clone(),
            modified: row.modified(),
            default_text: row.default_text(),
            available: view.available(&row.spec),
        }
    }
}

/// What the list of the dialog's pages is named to a screen reader.
fn pages_named() -> Words {
    words!(
        settings_pages = "Pages",
        note = "What the list of the settings' pages is named to a screen reader."
    )
}

/// The caption over plugins a search found or that were changed.
fn plugins_caption() -> Words {
    words!(
        settings_plugins_caption = "Plugins",
        note = "A caption over the plugins the settings' search found or that differ from how skwir comes."
    )
}

/// Plugins as the settings list them: by name, as file names are
/// (`collate`).
fn by_name(plugins: &mut [PluginInfo]) {
    plugins
        .sort_by_cached_key(|plugin| collate::sort_key(std::ffi::OsStr::new(&plugin.title.say())));
}

/// The Plugins page's headings (ADR-153, 7): Essentials first, the other
/// groups by name, as the Exclusions page's categories are, then the
/// plugins from outside skwir (`None`).
fn headings() -> Vec<Option<Group>> {
    let mut groups: Vec<Group> = Group::ALL
        .into_iter()
        .filter(|group| *group != Group::Essentials)
        .collect();
    groups
        .sort_by_cached_key(|group| collate::sort_key(std::ffi::OsStr::new(&group.title().say())));
    std::iter::once(Some(Group::Essentials))
        .chain(groups.into_iter().map(Some))
        .chain(std::iter::once(None))
        .collect()
}

/// A heading's name: its group's, or the plugins from outside skwir's.
fn heading_title(heading: Option<Group>) -> Words {
    match heading {
        Some(group) => group.title(),
        None => words!(
            settings_plugins_outside = "From outside Skwir",
            note = "A heading above the plugins someone added to Skwir, apart from its groups, on the Plugins page."
        ),
    }
}

/// The mark of what the version running is the first to have (ADR-153, 3).
fn new_word() -> String {
    words!(
        settings_plugins_new = "New",
        note = "A mark beside a plugin or a group of plugins on the Plugins page that this version of Skwir is the first to have."
    )
    .say()
}

/// What a heading says it brings: its group's line; none for the plugins
/// from outside skwir.
fn heading_line(heading: Option<Group>) -> Option<Words> {
    heading.map(Group::line)
}

/// Whether words typed (the dialog's search, the Plugins page's filter)
/// find `plugin`: each in its name, what it does, its id, where it comes
/// from, or its group's name and line, which find its every plugin. The
/// dialog finds everything alike (`collate::Words`: case and Latin accents
/// folded, every word in one of the texts).
fn plugin_found(plugin: &PluginInfo, words: &collate::Words) -> bool {
    let line = heading_line(plugin.group).map(|line| line.say());
    words.found_in(&[
        &plugin.title.say(),
        &plugin.description.say(),
        plugin.id,
        plugin.origin.as_deref().unwrap_or_default(),
        &heading_title(plugin.group).say(),
        line.as_deref().unwrap_or_default(),
    ])
}

/// A kept choice's answer (`ChoiceSource`), once its owner gave one.
fn kept_answer(value: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    match serde_json::from_str::<serde_json::Value>(value) {
        Ok(serde_json::Value::Object(answer)) => Some(answer),
        _ => None,
    }
}

/// A kept choice's answer with something to choose (not while its owner
/// still reads what to offer).
fn kept_choice(value: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
    kept_answer(value).filter(|answer| answer.contains_key("choices"))
}

/// What a kept choice's value means for the user, as its owner says it.
fn kept_detail(choice: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    choice
        .get("detail")
        .and_then(serde_json::Value::as_str)
        .filter(|detail| !detail.is_empty())
        .map(str::to_owned)
}

/// A setting's whole description, said: its first sentence, then what
/// follows as a paragraph of its own (the two messages placed apart, never
/// joined into one sentence).
fn whole_description(spec: &SettingSpec) -> String {
    let first = spec.description.say();
    match &spec.more {
        Some(more) => format!("{first}\n\n{}", more.say()),
        None => first,
    }
}

/// What a screen reader hears a setting's control described as: its whole
/// description, then what its owner warns of now, as the row reads under
/// it (`SettingSpec::warning`).
fn heard_description(spec: &SettingSpec) -> String {
    let whole = whole_description(spec);
    if spec.warning.is_empty() {
        whole
    } else {
        format!("{whole}\n\n{}", spec.warning.say())
    }
}

/// What the dialog's search found, kept for what it was found for
/// (`SearchAsked`): the query, the words said (`words::revision`: a row is
/// found by its words as the dialog says them, a plugin by its title), and
/// the rows and plugins as listed (`SettingsView::listed`). Found again
/// once any of them moves, never each frame.
#[derive(Default)]
pub(crate) struct SearchFound {
    kept: Option<(SearchAsked, Rc<[usize]>, Rc<[PluginInfo]>)>,
}

/// What a search is found for.
#[derive(Debug, PartialEq, Eq)]
struct SearchAsked {
    query: String,
    said: u64,
    listed: u64,
}

impl SearchAsked {
    /// `query` asked now, in the words said now, of the rows and plugins
    /// as `listed`.
    fn now(query: &str, listed: u64) -> Self {
        SearchAsked {
            query: query.to_owned(),
            said: words::revision(),
            listed,
        }
    }
}

impl SearchFound {
    /// What was found for `asked`, if it is what was kept.
    fn kept_for(&self, asked: &SearchAsked) -> Option<(Rc<[usize]>, Rc<[PluginInfo]>)> {
        self.kept
            .as_ref()
            .filter(|(kept, _, _)| kept == asked)
            .map(|(_, rows, plugins)| (Rc::clone(rows), Rc::clone(plugins)))
    }

    fn keep(&mut self, asked: SearchAsked, rows: Rc<[usize]>, plugins: Rc<[PluginInfo]>) {
        self.kept = Some((asked, rows, plugins));
    }
}

/// A setting found by its words, its page's title or its plugin's, its
/// key or section, or one of its choices' labels.
fn spec_matches(words: &collate::Words, spec: &SettingSpec, titles: [&str; 2]) -> bool {
    // Found by its words as the dialog says them.
    let (title, description, more, section) = (
        spec.title.say(),
        spec.description.say(),
        spec.more.as_ref().map(Words::say),
        spec.section_title.say(),
    );
    let mut texts: Vec<&str> = vec![
        &title,
        &description,
        &spec.key,
        &section,
        titles[0],
        titles[1],
    ];
    texts.extend(more.as_deref());
    let labels: Vec<String> = spec
        .constraints
        .choice_labels
        .iter()
        .map(skwir_core::words::Words::say)
        .collect();
    texts.extend(labels.iter().map(String::as_str));
    words.found_in(&texts)
}

impl SettingsView {
    pub(crate) fn stop(
        &mut self,
        focus: &gpui::FocusHandle,
        item: Option<usize>,
        key: Option<&str>,
    ) {
        self.stops.push(Stop {
            focus: focus.clone(),
            item,
            key: key.map(str::to_owned),
        });
    }

    // ------------------------------------------------------------ sidebar

    fn render_sidebar(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Its pages, tabs of the dialog: the page shown is the one the
        // keys move, said as focused while the list has the keyboard.
        let list = div()
            .id("settings-nav")
            .role(gpui::Role::TabList)
            .aria_label(pages_named().say())
            .track_focus(&self.nav)
            .key_context("SettingsNav")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(sized(2.))
            .p_2()
            .children(self.page_entries(false, theme, window, cx));
        div()
            .w(sized(PAGES_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .rounded_start(gpui::rems(0.5))
            .border_end(px(1.))
            .border_color(theme.border)
            .child(
                div()
                    .p_2()
                    .pb_0()
                    .child(self.search_field(theme, window, cx)),
            )
            .child(list)
            .into_any_element()
    }

    /// The field searching every page: atop the list of pages, or under
    /// the header where the dialog has no room for the list.
    fn search_field(&self, theme: &Theme, window: &Window, cx: &Context<Self>) -> AnyElement {
        let focused = self.search.read(cx).is_focused(window);
        controls::field(&self.search, None, focused, false, Some("search"), theme)
            .into_any_element()
    }

    /// The pages, a row each, as the list beside the page shows them (its
    /// tabs) and as the page menu does in its place (`menu`, its options,
    /// `page_menu`): an icon, the title, how many of its settings differ
    /// from their defaults, and a caption before the plugins' own. The page
    /// shown is chosen, ringed while the keyboard is on the list or the
    /// menu's button (`nav`), and said as focused there: the menu is drawn
    /// apart from its button, so it names the focus it answers. A click on
    /// one goes there.
    fn page_entries(
        &self,
        menu: bool,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let searching = !self.query(cx).is_empty();
        let nav_focused = self.nav.is_focused(window);
        let mut entries = Vec::new();
        let mut plugins_caption = false;
        for page in self.pages() {
            let icon = page.builtin().map_or("", |b| b.icon);
            if matches!(page, Page::Plugin(_)) && !plugins_caption {
                plugins_caption = true;
                entries.push(
                    div()
                        .px_2()
                        .pt_3()
                        .pb_1()
                        .text_small()
                        .text_color(theme.text_muted)
                        .child(
                            words!(
                                settings_plugin_pages = "Plugin settings",
                                note = "A caption in the list of the settings' pages, above the plugins' own pages."
                            )
                            .say(),
                        )
                        .into_any_element(),
                );
            }
            let selected = !searching && page == self.page;
            // In the menu, the page shown brought into its list once asked
            // (`SettingsView::reveal_page`): its child's place is the
            // number of entries before it.
            if menu && selected && self.reveal_page.take() {
                self.pages_scroll.scroll_to_item(entries.len());
            }
            let modified = if page == Page::Changed {
                self.changed_count()
            } else {
                self.rows
                    .iter()
                    .filter(|row| row.page() == page && row.modified())
                    .count()
            };
            let title = self.page_title(&page);
            let target = page.clone();
            let hover = theme.hover;
            entries.push(
                div()
                    .id(SharedString::from(format!("settings-page-{}", page.word())))
                    .role(if menu {
                        gpui::Role::ListBoxOption
                    } else {
                        gpui::Role::Tab
                    })
                    .when(self.a11y, |d| {
                        d.aria_label(title.clone()).aria_selected(selected)
                    })
                    .when(selected && menu, |d| {
                        d.aria_active_descendant_for(&self.nav)
                    })
                    .when(
                        selected && !menu,
                        StatefulInteractiveElement::aria_active_descendant,
                    )
                    .h(sized(30.))
                    .px_2()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .rounded_md()
                    .cursor_pointer()
                    .border_1()
                    // The focus's ring, a mark on the selection: its text.
                    .border_color(if selected && nav_focused {
                        theme.selection_text
                    } else {
                        gpui::transparent_black()
                    })
                    .when(selected, |d| d.chosen(theme))
                    .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                    .when(!icon.is_empty(), |d| {
                        d.child(controls::glyph(icon, theme.text_muted, 15.))
                    })
                    .child(crate::elements::clip::clipped(
                        div().id("page-title").flex_1().min_w_0().truncate(),
                        title,
                    ))
                    .when(modified > 0, |d| {
                        d.child(
                            div()
                                .text_small()
                                .text_color(theme.accent)
                                .child(
                                    words!(
                                        settings_page_modified = "{ $count }",
                                        count = modified,
                                        note = "How many of a page's settings differ from their defaults, after its name in the list of pages."
                                    )
                                    .say(),
                                ),
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&this.nav, cx);
                        this.go(target.clone(), cx);
                    }))
                    .into_any_element(),
            );
        }
        entries
    }

    /// The page's title in a dialog too narrow to list its pages
    /// (`lists_pages`): a button opening them as a menu, under it, in the
    /// list's stead. It has the list's keyboard (`nav`): Up and Down go to
    /// the page before or after, Enter and Right into the page, Space or a
    /// click opens the menu, Escape closes it.
    fn page_menu(
        &self,
        title: String,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.dropdown.as_deref() == Some(PAGES_MENU);
        let (accent, hover) = (theme.accent, theme.hover);
        let ring = if self.nav.is_focused(window) {
            accent
        } else {
            gpui::transparent_black()
        };
        let mut button = div()
            .id("settings-page-menu")
            .role(gpui::Role::ComboBox)
            .aria_label(
                words!(
                    settings_page_named = "Page",
                    note = "What the button naming the page shown, which drops the pages down in a narrow dialog, is named to a screen reader."
                )
                .say(),
            )
            .aria_value(title.clone())
            .aria_expanded(open)
            .track_focus(&self.nav)
            .key_context("SettingsNav")
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(ring)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(controls::glyph("list", theme.text_muted, 16.))
            // Narrowed to its widest word at most, never cut.
            .child(div().text_title().child(title))
            .child(controls::glyph("chevron", theme.text_muted, 14.))
            .child(self.pages_anchor.marker())
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&this.nav, cx);
                this.dropdown = (!open).then(|| PAGES_MENU.to_owned());
                this.reveal_page.set(!open);
                cx.notify();
            }));
        if open {
            // The pages scroll in the height the popover leaves them.
            let panel = div()
                .id("settings-pages")
                .role(gpui::Role::ListBox)
                .aria_label(pages_named().say())
                .min_w(sized(PAGES_WIDTH))
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.pages_scroll)
                .p_1()
                .flex()
                .flex_col()
                .gap(sized(2.))
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.surface)
                .text_color(theme.text)
                .text_body()
                .font_family(theme.font.clone())
                .shadow_lg()
                .occlude()
                .on_mouse_down_out(self.pages_anchor.outside(cx.listener(|this, _, _, cx| {
                    this.dropdown = None;
                    cx.notify();
                })))
                .children(self.page_entries(true, theme, window, cx));
            button = button.child(self.pages_anchor.popup(panel));
        }
        button.into_any_element()
    }

    // ------------------------------------------------------------ rows

    fn caption(items: &mut Vec<AnyElement>, text: impl Into<SharedString>, theme: &Theme) {
        items.push(
            div()
                .flex_none()
                .pt_5()
                .pb_2()
                .text_small()
                .text_color(theme.text_muted)
                .child(text.into())
                .into_any_element(),
        );
    }

    fn note(items: &mut Vec<AnyElement>, text: impl Into<SharedString>, theme: &Theme) {
        items.push(
            div()
                .flex_none()
                .py_6()
                .text_color(theme.text_muted)
                .child(text.into())
                .into_any_element(),
        );
    }

    fn texts(
        title: impl Into<SharedString>,
        description: impl Into<SharedString>,
        theme: &Theme,
    ) -> gpui::Div {
        let description: SharedString = description.into();
        div()
            .flex_1()
            .min_w(gpui::relative(TEXTS_SHARE))
            .flex()
            .flex_col()
            .gap(sized(3.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    // A long title (a store of notes on a table's line)
                    // wraps rather than runs under the controls.
                    .child(div().min_w_0().child(title.into())),
            )
            .when(!description.is_empty(), |d| {
                d.child(
                    div()
                        .text_body()
                        .text_color(theme.text_muted)
                        .child(description),
                )
            })
    }

    /// A setting's control as assistive technology hears it: named by the
    /// setting's title, described by its description, as the texts beside
    /// it say them.
    fn named<E: StatefulInteractiveElement>(&self, el: E, row: &Snapshot) -> E {
        if !self.a11y {
            return el;
        }
        let el = el
            .aria_label(row.label.clone())
            .aria_disabled(!row.available);
        let description = heard_description(&row.spec);
        if description.is_empty() {
            el
        } else {
            el.aria_description(description)
        }
    }

    /// A setting's control; a choice on a table's line is always a
    /// dropdown, which keeps its column's width.
    #[allow(clippy::too_many_lines)] // one arm per control kind
    fn control(
        &mut self,
        row: &Snapshot,
        item: usize,
        in_table: bool,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = row.spec.key.clone();
        let invalid = self.errors.contains_key(&key);
        match row.spec.kind {
            SettingKind::Toggle => {
                let on = row.value == "true";
                let focus = self.handle(&format!("control:{key}"), cx);
                self.stop(&focus, Some(item), Some(&key));
                self.named(
                    controls::switch(format!("switch-{key}"), on, &focus, theme),
                    row,
                )
                .key_context("SettingControl")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change(&key, (!on).to_string(), cx);
                }))
                .into_any_element()
            }
            SettingKind::Choice => {
                let focus = self.handle(&format!("control:{key}"), cx);
                self.stop(&focus, Some(item), Some(&key));
                let dropdown = self.choice_dropdown(row, in_table, &focus, theme, cx);
                if in_table || row.spec.constraints.choices.len() > SEGMENTED_MAX {
                    return dropdown;
                }
                // Buttons where their labels fit beside the texts, else the
                // dropdown: measured, never counted in characters.
                crate::elements::adaptive::Fit {
                    variants: vec![self.choice_buttons(row, &focus, theme, cx), dropdown],
                    cuts: false,
                    start: false,
                }
                .into_any_element()
            }
            // Its owner's choice, as it answered (`ChoiceSource`), chosen
            // through its command; nothing until it answered.
            SettingKind::KeptChoice => {
                let Some(choice) = kept_choice(&row.value) else {
                    return div().into_any_element();
                };
                let named = self.a11y.then(|| {
                    let mut description = heard_description(&row.spec);
                    if let Some(detail) = kept_detail(&choice) {
                        description = format!("{description}\n\n{detail}");
                    }
                    (row.label.clone(), description)
                });
                self.record_choice(&key, "", &choice, item, named, theme, cx)
            }
            SettingKind::Records => {
                // Kept by their owner, who adds none: only listed.
                if row
                    .spec
                    .constraints
                    .record_source
                    .as_ref()
                    .is_some_and(|source| source.add.is_empty())
                {
                    return div().into_any_element();
                }
                let focus = self.handle(&format!("control:{key}"), cx);
                self.stop(&focus, Some(item), Some(&key));
                let editing = self.drafts.contains_key(&key);
                // Kept by their owner elsewhere: its command adds one,
                // asking what it needs itself.
                let add = row
                    .spec
                    .constraints
                    .record_source
                    .as_ref()
                    .map(|source| (source.add.clone(), source.adds_folders));
                let files = row.spec.constraints.record_adds_files.clone();
                controls::button(
                    format!("add-{key}"),
                    // Its owner's own words (`SettingConstraints::record_add`).
                    row.spec.constraints.record_add.say(),
                    Some("plus"),
                    ButtonStyle::Plain,
                    &focus,
                    theme,
                )
                .key_context("SettingControl")
                .when(editing, |b| b.opacity(0.5))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(field) = &files {
                        this.add_file_records(&key, field, cx);
                    } else if let Some((add, true)) = &add {
                        // A folder the user chooses first (Kept live).
                        this.add_folder_record(add.clone(), cx);
                    } else if let Some((add, false)) = &add {
                        let invocation = skwir_core::command::Invocation::new(add.as_str());
                        if let Err(error) = this.app.dispatch(&invocation) {
                            this.app.notify(
                                skwir_core::app::NotifyLevel::Error,
                                Words::of_error(error),
                            );
                        }
                    } else if !this.drafts.contains_key(&key) {
                        this.edit_record(&key, None, window, cx);
                    }
                }))
                .into_any_element()
            }
            SettingKind::Data => div().into_any_element(),
            SettingKind::Integer if row.spec.constraints.slider => {
                self.slider(row, item, theme, cx)
            }
            kind => {
                let Some(input) = row.input.clone() else {
                    return div().into_any_element();
                };
                let focus = input.focus_handle(cx);
                let focused = focus.is_focused(window);
                let numeric = kind == SettingKind::Integer;
                self.stop(&focus, Some(item), numeric.then_some(key.as_str()));
                let width = match kind {
                    SettingKind::Integer => 64.,
                    SettingKind::Number => 90.,
                    _ => TEXT_WIDTH,
                };
                // A number keeps its width; a text field narrows to
                // `FIELD_MIN` before the texts beside it give way.
                let mut group = div().flex().items_center().gap(sized(4.)).map(|d| {
                    if numeric || kind == SettingKind::Number {
                        d.flex_none()
                    } else {
                        d.w(sized(width)).min_w(sized(FIELD_MIN)).flex_shrink_1()
                    }
                });
                // Its unit around the field, as its words place the number
                // they agree with, the one typed (`SettingSpec::unit`).
                let unit = row.spec.unit.and_then(|_| {
                    let typed = row
                        .value
                        .trim()
                        .parse()
                        .ok()
                        .or_else(|| row.spec.default.as_integer())
                        .unwrap_or_default();
                    row.spec.written(typed).say_around("n")
                });
                let unit_part = |text: &str| {
                    let text = text.trim().to_owned();
                    (!text.is_empty()).then(|| {
                        div()
                            .flex_none()
                            .text_small()
                            .text_color(theme.text_muted)
                            .child(text)
                    })
                };
                if let Some(before) = unit.as_ref().and_then(|(before, _)| unit_part(before)) {
                    group = group.child(before);
                }
                if numeric {
                    let (less, more) = (key.clone(), key.clone());
                    let (less_focus, more_focus) = (
                        self.handle(&format!("less:{key}"), cx),
                        self.handle(&format!("more:{key}"), cx),
                    );
                    group = group
                        .key_context("SettingNumber")
                        .child(
                            controls::icon_button(
                                format!("less-{key}"),
                                "minus",
                                words!(
                                    settings_less = "Less",
                                    note =
                                        "The button lowering a number in the settings by a step."
                                )
                                .say(),
                                &less_focus,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.adjust_key(&less, -1, cx);
                                },
                            )),
                        )
                        .child(controls::field(
                            &input,
                            Some(width),
                            focused,
                            invalid,
                            None,
                            theme,
                        ))
                        .child(
                            controls::icon_button(
                                format!("more-{key}"),
                                "plus",
                                words!(
                                    settings_more = "More",
                                    note = "The button raising a number in the settings by a step."
                                )
                                .say(),
                                &more_focus,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.adjust_key(&more, 1, cx);
                                },
                            )),
                        );
                } else {
                    let fixed = (kind == SettingKind::Number).then_some(width);
                    group = group.child(controls::field(
                        &input, fixed, focused, invalid, None, theme,
                    ));
                }
                if let Some(after) = unit.as_ref().and_then(|(_, after)| unit_part(after)) {
                    group = group.child(after);
                }
                if kind == SettingKind::Path {
                    let browse = self.handle(&format!("browse:{key}"), cx);
                    self.stop(&browse, Some(item), None);
                    let key = key.clone();
                    group = group.child(
                        controls::button(
                            format!("browse-{key}"),
                            words!(
                                settings_browse = "Browse…",
                                note = "The button choosing a file or a folder for a setting."
                            )
                            .say(),
                            None,
                            ButtonStyle::Plain,
                            &browse,
                            theme,
                        )
                        // Which setting it browses for, as the row says.
                        .when(self.a11y, |d| d.aria_description(row.spec.title.say()))
                        .on_click(cx.listener(move |this, _, _, cx| this.browse(&key, cx))),
                    );
                }
                group.into_any_element()
            }
        }
    }

    /// A whole number as a slider (`SettingSpec::slider`), its value
    /// written after it: the knob's while it is held. Left and Right step
    /// it, Page Up and Page Down a tenth of its range, Home and End to its
    /// ends (`ui.settings_adjust`).
    fn slider(
        &mut self,
        row: &Snapshot,
        item: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = row.spec.key.clone();
        let focus = self.handle(&format!("control:{key}"), cx);
        self.stop(&focus, Some(item), Some(&key));
        let held = self.sliding.as_ref().filter(|sliding| sliding.key == key);
        let value = held.map_or_else(
            || {
                row.value
                    .parse()
                    .ok()
                    .or_else(|| row.spec.default.as_integer())
                    .unwrap_or_default()
            },
            |sliding| sliding.value,
        );
        let at = crate::settings::slider_at(&row.spec, value);
        let (min, max) = row.spec.constraints.integer_range.unwrap_or((0, 0));
        let written = |value: i64| row.spec.written(value).say();
        let said = written(value);
        // The value's room is the longest end's, its figures all as wide
        // (tabular): the knob's value changing moves nothing.
        let widest = [written(min), written(max)]
            .into_iter()
            .max_by_key(|text| text.chars().count())
            .unwrap_or_default();
        let figures = gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
        let on_slide = {
            let (key, focus) = (key.clone(), focus.clone());
            cx.listener(move |this, slid: &controls::Slid, window, cx| {
                this.slide(&key, *slid, &focus, window, cx);
            })
        };
        let control = self
            .named(
                controls::slider(
                    format!("slider-{key}"),
                    at,
                    held.is_some(),
                    theme,
                    std::rc::Rc::new(on_slide),
                ),
                row,
            )
            .track_focus(&focus)
            .key_context("SettingControl SettingSlider")
            .aria_numeric_value(value as f64)
            .aria_min_numeric_value(min as f64)
            .aria_max_numeric_value(max as f64)
            .aria_value(said.clone())
            .w(sized(SLIDER_WIDTH))
            .min_w(sized(SLIDER_MIN))
            .flex_shrink_1();
        div()
            .flex()
            .items_center()
            .gap(sized(8.))
            .w(sized(SLIDER_WIDTH))
            .min_w(sized(SLIDER_MIN))
            .flex_shrink_1()
            .child(control)
            .child(
                div()
                    .flex_none()
                    .relative()
                    .text_body()
                    .font_features(figures)
                    .child(div().text_color(gpui::transparent_black()).child(widest))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .justify_end()
                            .text_color(theme.text)
                            .child(said),
                    ),
            )
            .into_any_element()
    }

    /// A choice as segmented buttons, one per value.
    fn choice_buttons(
        &self,
        row: &Snapshot,
        focus: &gpui::FocusHandle,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = row.spec.key.clone();
        let choices = row.spec.constraints.choices.clone();
        let current = choices.iter().position(|choice| *choice == row.value);
        let cycle_key = key.clone();
        let cycle = choices.clone();
        let unavailable: Vec<String> = row
            .spec
            .constraints
            .unavailable
            .iter()
            .map(|u| u.choice.clone())
            .collect();
        let mut frame = self
            .named(
                controls::segmented(format!("choice-{key}"), focus, theme),
                row,
            )
            .key_context("SettingControl")
            // Space and Enter reach the focused frame as a keyboard
            // click; mouse clicks belong to the segments.
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) && !cycle.is_empty() {
                    // The next that does something here, round again.
                    let from = current.unwrap_or(cycle.len() - 1);
                    let next = (1..=cycle.len())
                        .map(|step| (from + step) % cycle.len())
                        .find(|at| !unavailable.contains(&cycle[*at]));
                    if let Some(next) = next {
                        this.change(&cycle_key, cycle[next].clone(), cx);
                    }
                }
            }));
        // While Automatic (the default) is chosen, what it comes to now is
        // outlined, and Automatic says it to a screen reader.
        let automatic = row.spec.default.as_str() == Some(row.value.as_str());
        let now = &row.spec.constraints.now;
        for (index, choice) in choices.into_iter().enumerate() {
            let choice_words = row.spec.choice_label(&choice);
            let label = choice_words.say();
            // Said while Automatic is chosen: what it gives is the now.
            let said = automatic
                .then(|| row.spec.now_of(&choice))
                .flatten()
                .map(|now| {
                    words!(
                        settings_choice_now_said = "{ $choice }, now { $now }",
                        choice = choice_words,
                        now = now,
                        note = "A setting's default choice as a screen reader names it, with what it comes to here and now: Automatic, now Dark."
                    )
                    .say()
                });
            let key = key.clone();
            let focus = focus.clone();
            let segment = controls::segment(
                format!("choice-{key}-{choice}"),
                label,
                current == Some(index),
                theme,
            )
            .when_some(said, gpui::StatefulInteractiveElement::aria_label);
            let segment = if automatic && *now == choice && current != Some(index) {
                controls::now(segment, theme)
            } else {
                segment
            };
            // One that does nothing here is dimmed, says why, and is never
            // chosen (`SettingConstraints::unavailable`).
            frame = frame.child(match row.spec.unavailable_why(&choice) {
                Some(why) => {
                    let why: SharedString = why.say().into();
                    let tip = why.clone();
                    segment
                        .opacity(0.45)
                        .cursor_default()
                        .aria_disabled(true)
                        .aria_description(why)
                        .tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
                }
                None => segment.on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&focus, cx);
                    this.change(&key, choice.clone(), cx);
                })),
            });
        }
        frame.into_any_element()
    }

    /// A choice as a dropdown of its values.
    /// A choice as a dropdown of its values; on a table's line, as wide as
    /// its column, so the column's dropdowns line up.
    fn choice_dropdown(
        &self,
        row: &Snapshot,
        in_table: bool,
        focus: &gpui::FocusHandle,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = row.spec.key.clone();
        let open = self.dropdown.as_deref() == Some(key.as_str());
        let long = narrows(&row.spec);
        let toggle = key.clone();
        // A font's control is written in the font it gives.
        let written_in = font_role(&key, theme);
        let picture = row
            .spec
            .swatch_of(&row.value)
            .map(|chosen| swatch(&chosen, SWATCH_CONTROL).into_any_element());
        let pictured = picture.is_some();
        let mut element = div().child(
            self.named(
                controls::dropdown_with(
                    format!("choice-{key}"),
                    picture,
                    row.spec.choice_shown(&row.value).say(),
                    focus,
                    theme,
                )
                // Never lower than its picture, at a small text size.
                .when(pictured, |d| {
                    d.min_h(px(SWATCH_CONTROL + 2. * AROUND_PICTURE))
                })
                .when(in_table, |d| d.min_w(sized(TABLE_CHOICE)))
                .when_some(written_in, gpui::Styled::font_family),
                row,
            )
            .aria_expanded(open)
            .key_context("SettingControl")
            .child(row.anchor.marker())
            .on_click(cx.listener(move |this, _, window, cx| {
                if open && long {
                    this.close_choices(window, cx);
                } else if long {
                    this.open_choices(&toggle, window, cx);
                } else {
                    this.dropdown = if open { None } else { Some(toggle.clone()) };
                    cx.notify();
                }
            })),
        );
        if open && long {
            if let Some(panel) = self.long_choices(row, theme, cx) {
                element = element.child(row.anchor.popup(panel));
            }
        } else if open {
            // Its choices scroll in the height the popover leaves them
            // under the row; a long list narrows instead (`long_choices`).
            let mut panel = controls::dropdown_list(format!("choices-{key}"), theme)
                .on_mouse_down_out(row.anchor.outside(cx.listener(|this, _, _, cx| {
                    this.dropdown = None;
                    cx.notify();
                })));
            let part = size_part(&key);
            for choice in row.spec.constraints.choices.clone() {
                let selected = choice == row.value;
                let label = row.spec.choice_shown(&choice).say();
                // A text size's choice written at the size it gives, in its
                // part's font, its row as tall as it needs, the labels on
                // one edge.
                let label: AnyElement = match part.map(|part| written_at(part, &choice, theme)) {
                    Some((rem, font)) => crate::elements::rem::rem(
                        rem,
                        div().text_body().font_family(font).child(label),
                    )
                    .into_any_element(),
                    None => label.into_any_element(),
                };
                let picture = row
                    .spec
                    .swatch_of(&choice)
                    .map(|chosen| swatch(&chosen, SWATCH_ROW));
                let key = key.clone();
                // One that does nothing here is offered dimmed with why,
                // never chosen (`SettingConstraints::unavailable`).
                let why = row.spec.unavailable_why(&choice).map(Words::say);
                let line =
                    controls::dropdown_row(format!("choice-{key}-{choice}"), selected, theme)
                        .when(picture.is_some(), |d| d.min_h(sized(PICTURED_ROW)))
                        .children(picture);
                panel = panel.child(match why {
                    Some(why) => line
                        .cursor_default()
                        .aria_disabled(true)
                        .aria_description(why.clone())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .py_1()
                                .child(div().text_color(theme.text_muted).child(label))
                                .child(
                                    div()
                                        .text_small()
                                        .text_color(theme.text_muted)
                                        .whitespace_normal()
                                        .child(why),
                                ),
                        ),
                    None => line
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dropdown = None;
                            this.change(&key, choice.clone(), cx);
                        })),
                });
            }
            element = element.child(row.anchor.popup(panel));
        }
        element.into_any_element()
    }

    /// A long dropdown's panel: its field, the choices it keeps a row at a
    /// time as they scroll into sight, and for a font the one highlighted
    /// written in itself. Only that one is: a family drawn is loaded and
    /// kept by the text system.
    fn long_choices(
        &self,
        row: &Snapshot,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let narrowed = self.narrowed.as_ref().filter(|n| n.key == row.spec.key)?;
        let key = row.spec.key.clone();
        let count = narrowed.kept.len();
        let field = narrowed.field.focus_handle(cx);
        let (value, a11y) = (row.value.clone(), self.a11y);
        // Each choice's picture, where its owner draws them: `choices` are
        // the spec's, in its order, so its swatches are read by place (a
        // place whose value moved, until the list is made again, has none),
        // and nothing is asked of a list without any (a font's families).
        let constraints = &row.spec.constraints;
        let pictures: std::rc::Rc<[Option<skwir_core::settings::Swatch>]> =
            if constraints.swatches.is_empty() {
                std::rc::Rc::from([])
            } else {
                narrowed
                    .choices
                    .iter()
                    .enumerate()
                    .map(|(at, (choice, _))| {
                        (constraints.choices.get(at) == Some(choice))
                            .then(|| constraints.swatches.get(at).copied().flatten())
                            .flatten()
                    })
                    .collect()
            };
        // In pixels, as the list is counted: its rows' text's height, or
        // their pictures' where taller.
        let row_height = if pictures.iter().any(Option::is_some) {
            row_px(PICTURED_ROW, Some(SWATCH_ROW), theme)
        } else {
            row_px(CHOICE_ROW, None, theme)
        };
        let rows = gpui::uniform_list(
            SharedString::from(format!("choices-{key}-rows")),
            count,
            cx.processor(
                move |this: &mut SettingsView, range: std::ops::Range<usize>, _, cx| {
                    let Some(narrowed) = &this.narrowed else {
                        return Vec::new();
                    };
                    let theme = cx.global::<Theme>().clone();
                    range
                        .filter_map(|at| {
                            let kept = *narrowed.kept.get(at)?;
                            let (choice, label) = &narrowed.choices[kept];
                            let highlighted = at == narrowed.highlighted;
                            let named = a11y.then(|| SharedString::from(label.clone()));
                            let option = div().id(crate::elements::known_by("choice", kept));
                            Some(
                                crate::modal::option(option, named, at, highlighted, &field)
                                    .w_full()
                                    .h(px(row_height))
                                    .px_2()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .when(highlighted, |d| d.chosen(&theme))
                                    .child(
                                        div().w(px(14.)).flex_none().when(*choice == value, |d| {
                                            d.child(controls::glyph("check", theme.accent, 14.))
                                        }),
                                    )
                                    .children(
                                        pictures
                                            .get(kept)
                                            .copied()
                                            .flatten()
                                            .map(|chosen| swatch(&chosen, SWATCH_ROW)),
                                    )
                                    .child(div().min_w_0().truncate().child(label.clone()))
                                    .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                        if let Some(narrowed) = &mut this.narrowed
                                            && narrowed.highlighted != at
                                        {
                                            narrowed.highlighted = at;
                                            narrowed.show_highlighted();
                                            cx.notify();
                                        }
                                    }))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if let Some(narrowed) = &mut this.narrowed {
                                            narrowed.highlighted = at;
                                        }
                                        this.take_choice(window, cx);
                                    }))
                                    .into_any_element(),
                            )
                        })
                        .collect()
                },
            ),
        )
        .track_scroll(&narrowed.scroll)
        .h_full();
        // Up to `LONG_ROWS` rows, fewer where the popover leaves less
        // under the row (`popover::hang`): the list gives way, never the
        // field nor the specimen, which would run past the window's foot.
        let list = crate::modal::options(
            "choices-list",
            words!(
                settings_choices = "Choices",
                note = "What the list of a setting's choices is named to a screen reader."
            )
            .say(),
            count,
            a11y,
        )
            .relative()
            .h(px(row_height * count.clamp(1, LONG_ROWS) as f32))
            .min_h_0()
            .child(rows)
            .when(count == 0, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .px_2()
                        .h(sized(CHOICE_ROW))
                        .flex()
                        .items_center()
                        .text_color(theme.text_muted)
                        .child(
                            words!(
                                settings_choices_none = "None holds what is typed",
                                note = "Said in a setting's list of choices when what is typed in its field keeps none."
                            )
                            .say(),
                        ),
                )
            });
        let specimen = font_role(&key, theme).map(|role| {
            let family: SharedString = match narrowed.highlighted_value() {
                Some(family) if family != crate::settings::FONT_AUTO => family.to_owned().into(),
                _ => role,
            };
            let text = if key == crate::settings::CODE_FONT_KEY {
                SPECIMEN_CODE.to_owned()
            } else {
                specimen().say()
            };
            // Asked whether it loads before it is drawn: a family the
            // index lists may still fail to, and gpui would search a
            // fallback each frame.
            let loads = cx
                .text_system()
                .font_id(&gpui::font(family.clone()))
                .is_ok();
            div()
                .flex_none()
                .border_t_1()
                .border_color(theme.border)
                .mt_1()
                .px_2()
                .pt_2()
                .pb_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_color(theme.text_muted).child(family.clone()))
                .child(if loads {
                    div().font_family(family).text_title().child(text)
                } else {
                    div()
                        .text_color(theme.text_muted)
                        .child(
                            words!(
                                settings_font_not_drawn = "This font cannot be drawn",
                                note = "Said under a list of fonts in place of the specimen, where the font highlighted fails to load."
                            )
                            .say(),
                        )
                })
        });
        Some(
            div()
                .id(SharedString::from(format!("choices-{key}")))
                .key_context("SettingChoices")
                .w(sized(300.))
                .min_h_0()
                .p_1()
                .flex()
                .flex_col()
                .gap_1()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.bg)
                .text_color(theme.text)
                .text_body()
                .font_family(theme.font.clone())
                .shadow_lg()
                .occlude()
                .on_mouse_down_out(row.anchor.outside(cx.listener(|this, _, window, cx| {
                    this.close_choices(window, cx);
                })))
                // The field has the keyboard as long as the list is open.
                .child(div().flex_none().flex().child(controls::field(
                    &narrowed.field,
                    None,
                    true,
                    false,
                    Some("search"),
                    theme,
                )))
                .child(list)
                .children(specimen)
                .into_any_element(),
        )
    }

    fn setting_row(
        &mut self,
        row: &Snapshot,
        edge: Edge,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let item = items.len();
        let key = row.spec.key.clone();
        self.row_items.insert(key.clone(), item);
        let error = self.errors.get(&key).cloned();
        let mut texts = self
            .described(row.spec.title.say(), &row.spec, &key, theme)
            // Beneath the switch it is under.
            .when(!row.spec.under.is_empty(), |d| d.pad_start(sized(24.)));
        if row.spec.restart_required {
            texts = texts.child(
                div().flex().child(controls::badge(
                    words!(
                        settings_after_restart = "Applies after restart",
                        note = "A badge on a setting whose change takes effect at the next start."
                    )
                    .say(),
                    theme.text_muted,
                    theme,
                )),
            );
        }
        // What a choice its owner keeps means for the user, as it says.
        if row.spec.kind == SettingKind::KeptChoice
            && let Some(detail) = kept_answer(&row.value).as_ref().and_then(kept_detail)
        {
            texts = texts.child(div().text_body().text_color(theme.text_muted).child(detail));
        }
        if let Some(error) = error {
            texts = texts.child(Self::error_line(error, theme));
        }
        // What its owner warns of now (an index past its room), as it
        // says it.
        if !row.spec.warning.is_empty() {
            texts = texts.child(
                controls::noted("warning", theme.warning, 13., row.spec.warning.say())
                    .text_body()
                    .text_color(theme.text_muted),
            );
        }
        // A value that does nothing here (set in the file, by an agent, a
        // tool gone since) is kept, and says so.
        if let Some(why) = row.spec.unavailable_why(&row.value) {
            texts = texts.child(
                controls::noted(
                    "warning",
                    theme.warning,
                    13.,
                    words!(
                        settings_does_nothing = "Does nothing here. { $why }.",
                        why = why.clone(),
                        note = "Under a setting whose value does nothing on this system: why is the reason, a sentence without its full stop (X11's window manager keeps its frame)."
                    )
                    .say(),
                )
                .text_body()
                .text_color(theme.text_muted),
            );
        }
        // Left of the control, so controls stay aligned on the right edge,
        // in a slot every row keeps (`revert_slot`).
        let revert = self.revert_button(row, item, theme, cx);
        // Built after the revert button: traversal follows the visual order.
        // It gives way before the texts' least width: a choice's buttons
        // become its dropdown, a field narrows (`elements::adaptive::Fit`,
        // `FIELD_MIN`); where even that leaves the texts less than their
        // widest word, it goes under them (`elements::beside`).
        let control = div()
            .flex_shrink_1()
            .when(!row.available, |d| d.opacity(0.5))
            .child(self.control(row, item, false, theme, window, cx));
        let end = div()
            .flex()
            .items_center()
            .gap_4()
            .child(revert_slot(controls::HEIGHT, revert))
            .child(control);
        let highlighted = self.highlight.as_deref() == Some(key.as_str());
        // A list's records are rows of the same card, under its own.
        let records = row.spec.kind == SettingKind::Records;
        let below = records
            && (!self.parsed_records(&key, &row.value).is_empty()
                || self.drafts.contains_key(&key));
        items.push(
            card_row(
                theme,
                Edge {
                    first: edge.first,
                    last: edge.last && !below,
                },
            )
            .when(highlighted, |d| d.bg(theme.highlight))
            .child(crate::elements::beside::beside(texts, end, TEXTS_SHARE))
            .into_any_element(),
        );
        if records {
            self.record_rows(&key, &row.value, edge.last, item, items, theme, window, cx);
        }
    }

    /// A setting's title and the first sentence of its description
    /// (`SettingSpec::description`): what follows it (`more`) is the
    /// sentence's tooltip, under it as its own paragraph, and both are what
    /// the control's description says to a screen reader (ADR-072).
    fn described(
        &self,
        title: impl Into<SharedString>,
        spec: &SettingSpec,
        key: &str,
        theme: &Theme,
    ) -> gpui::Div {
        let shown = spec.description.say();
        let whole: Option<SharedString> =
            spec.more.as_ref().map(|_| whole_description(spec).into());
        Self::texts(title, "", theme).when(!shown.is_empty(), |d| {
            d.child(
                div()
                    .id(SharedString::from(format!("description-{key}")))
                    .text_body()
                    .text_color(theme.text_muted)
                    .child(shown)
                    .when_some(whole, |d, whole| {
                        d.tooltip(move |_, cx| crate::toolbar::tooltip(whole.clone(), cx))
                    }),
            )
        })
    }

    /// Why a change was refused, under the texts of its row.
    fn error_line(error: Words, theme: &Theme) -> gpui::Div {
        controls::noted("warning", theme.error, 13., error.say())
            .text_body()
            .text_color(theme.error)
    }

    /// The button restoring a setting's default, while it differs from it.
    fn revert_button(
        &mut self,
        row: &Snapshot,
        item: usize,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !row.modified {
            return None;
        }
        let key = row.spec.key.clone();
        let focus = self.handle(&format!("revert:{key}"), cx);
        self.stop(&focus, Some(item), None);
        let tip: SharedString = if row.default_text.is_empty() {
            words!(
                settings_restore_unset = "Restore the default (not set)",
                note =
                    "The tooltip of a setting's revert button where its default is to be not set."
            )
            .say()
            .into()
        } else {
            words!(
                settings_restore_default = "Restore the default: { $default }",
                default = row.spec.choice_shown(&row.default_text),
                note =
                    "The tooltip of a setting's revert button: default is the value it gives back."
            )
            .say()
            .into()
        };
        Some(
            controls::icon_button(
                format!("revert-{key}"),
                "revert",
                words!(
                    settings_revert = "Revert",
                    note = "The button restoring a setting's default value."
                )
                .say(),
                &focus,
                theme,
            )
            .when(self.a11y, |d| d.aria_description(row.label.clone()))
            .tooltip(move |_, cx| crate::toolbar::tooltip(tip.clone(), cx))
            .on_click(cx.listener(move |this, _, _, cx| this.reset(&key, cx)))
            .into_any_element(),
        )
    }

    /// The header of a table: its columns' titles over their controls.
    fn table_header(columns: &[(String, SettingKind)], items: &mut Vec<AnyElement>, theme: &Theme) {
        let mut header = div()
            .flex_none()
            .pt_5()
            .pb_2()
            .px_4()
            .flex()
            .gap_4()
            .text_small()
            .text_color(theme.text_muted)
            .child(div().flex_1().min_w(sized(TEXTS_MIN)));
        for (title, kind) in columns {
            header = header.child(
                div()
                    .flex_none()
                    .w(sized(column_width(*kind)))
                    .flex()
                    .justify_end()
                    .child(title.clone()),
            );
        }
        items.push(header.into_any_element());
    }

    /// A line of a table: its section's title and its first setting's
    /// description, then a cell a setting, each with its way back.
    #[allow(clippy::too_many_arguments)] // a row's, with its cells
    fn table_line(
        &mut self,
        title: &str,
        cells: &[Snapshot],
        edge: Edge,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let item = items.len();
        let Some(first) = cells.first() else { return };
        for cell in cells {
            self.row_items.insert(cell.spec.key.clone(), item);
        }
        let mut texts = self.described(title.to_owned(), &first.spec, &first.spec.key, theme);
        for cell in cells {
            if let Some(error) = self.errors.get(&cell.spec.key).cloned() {
                texts = texts.child(Self::error_line(error, theme));
            }
        }
        let highlighted = cells
            .iter()
            .any(|cell| self.highlight.as_deref() == Some(cell.spec.key.as_str()));
        let mut line = card_row(theme, edge)
            .when(highlighted, |d| d.bg(theme.highlight))
            .child(texts);
        for cell in cells {
            let revert = self.revert_button(cell, item, theme, cx);
            let control = div()
                .flex_none()
                .when(!cell.available, |d| d.opacity(0.5))
                .child(self.control(cell, item, true, theme, window, cx));
            line = line.child(
                div()
                    .flex_none()
                    .w(sized(column_width(cell.spec.kind)))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(revert_slot(controls::HEIGHT, revert))
                    .child(control),
            );
        }
        items.push(line.into_any_element());
    }

    /// The editable settings shown on a page, grouped by section: while
    /// it is folded, its essentials and what it reveals (ADR-072), then the
    /// fold. Returns how many settings the page has.
    fn page_rows(
        &mut self,
        page: &Page,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> usize {
        let folds = self
            .rows
            .iter()
            .any(|row| row.spec.essential && row.page() == *page);
        let folded = self.folded(page);
        let on_page: Vec<&Row> = self.rows.iter().filter(|row| row.page() == *page).collect();
        let count = on_page.len();
        let hidden = if folded {
            fold_holds(
                on_page.iter().map(|row| &row.spec),
                &self.revealed,
                &self.warned,
            )
        } else {
            0
        };
        let rows: Vec<Snapshot> = on_page
            .into_iter()
            .filter(|row| !folded || shown_folded(&row.spec, &self.revealed, &self.warned))
            .map(|row| Snapshot::of(row, self))
            .collect();
        self.section_rows(&rows, items, theme, window, cx);
        if folds && (!folded || hidden > 0) {
            self.fold_row(page, folded, hidden, items, theme, cx);
        }
        count
    }

    /// What the Index page says first of each index that answers no search
    /// here (`NameIndex::absent`: its program not installed), in its words,
    /// beside its button (the page it is got from): asked from memory,
    /// nothing looked up as the page draws; gone once the index finds it
    /// again, at a look at the window or a search. A note, never asked.
    fn index_absent(&mut self, items: &mut Vec<AnyElement>, theme: &Theme, cx: &mut Context<Self>) {
        for (n, absent) in self.app.names.absent(None).into_iter().enumerate() {
            let focus = self.handle(&format!("index-absent:{n}"), cx);
            self.stop(&focus, Some(items.len()), None);
            let url: SharedString = absent.url.into();
            items.push(
                card_row(
                    theme,
                    Edge {
                        first: true,
                        last: true,
                    },
                )
                .mt_4()
                .child(crate::elements::beside::beside(
                    controls::noted("info", theme.accent, 13., absent.why.say())
                        .text_body()
                        .text_color(theme.text),
                    div().child(
                        controls::button(
                            format!("index-absent-{n}"),
                            absent.label.say(),
                            Some("external"),
                            ButtonStyle::Plain,
                            &focus,
                            theme,
                        )
                        .tooltip({
                            let url = url.clone();
                            move |_, cx| crate::toolbar::tooltip(url.clone(), cx)
                        })
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(SettingsEvent::OpenAddress(url.to_string()));
                        })),
                    ),
                    TEXTS_SHARE,
                ))
                .into_any_element(),
            );
        }
    }

    /// The fold at a page's end: More settings while it shows only its
    /// essentials, Fewer settings once unfolded.
    fn fold_row(
        &mut self,
        page: &Page,
        folded: bool,
        hidden: usize,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) {
        let item = items.len();
        let word = page.word();
        let focus = self.handle(&format!("fold:{word}"), cx);
        self.stop(&focus, Some(item), None);
        // A chevron points where the page goes: down as it unfolds, up as
        // it folds back (never right, which in a settings window opens a
        // page of its own).
        let (label, icon) = if folded {
            (
                words!(
                    settings_more_settings = "More settings ({ $count })",
                    count = hidden,
                    note = "The button at a page's end showing the settings it folds: count is how many."
                ),
                "chevron",
            )
        } else {
            (
                words!(
                    settings_fewer_settings = "Fewer settings",
                    note = "The button at a page's end folding its settings back to the few most people come for."
                ),
                "chevron-up",
            )
        };
        let page = page.clone();
        items.push(
            div()
                .flex_none()
                .pt_4()
                .flex()
                .child(
                    controls::button(
                        format!("settings-fold-{word}"),
                        label.say(),
                        Some(icon),
                        ButtonStyle::Plain,
                        &focus,
                        theme,
                    )
                    .aria_expanded(!folded)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.fold(&page, !folded, cx);
                    })),
                )
                .into_any_element(),
        );
    }

    /// Settings grouped under their sections' captions, as a page shows
    /// them, sections alike as a table (`settings::blocks`).
    fn section_rows(
        &mut self,
        rows: &[Snapshot],
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let specs: Vec<&SettingSpec> = rows.iter().map(|row| &row.spec).collect();
        for (n, block) in crate::settings::blocks(&specs).into_iter().enumerate() {
            match block {
                Block::Section { title, rows: at } => {
                    if title.is_empty() {
                        items.push(
                            div()
                                .flex_none()
                                .h(px(if n == 0 { 0. } else { 16. }))
                                .into_any_element(),
                        );
                    } else {
                        Self::caption(items, title, theme);
                    }
                    for (index, row) in at.iter().enumerate() {
                        let edge = Edge {
                            first: index == 0,
                            last: index + 1 == at.len(),
                        };
                        self.setting_row(&rows[*row], edge, items, theme, window, cx);
                    }
                }
                Block::Table { columns, lines } => {
                    Self::table_header(&columns, items, theme);
                    for (index, (title, at)) in lines.iter().enumerate() {
                        let edge = Edge {
                            first: index == 0,
                            last: index + 1 == lines.len(),
                        };
                        let cells: Vec<Snapshot> = at
                            .iter()
                            .map(|row| {
                                let mut cell = rows[*row].clone();
                                // Transitional: a table's line names its
                                // section said (`Block::Table`, ADR-139).
                                cell.label = words!(
                                    settings_table_cell = "{ $section }: { $setting }",
                                    section = title.clone(),
                                    setting = cell.spec.title.clone(),
                                    note = "A control on a line of a table of settings, as a screen reader names it: section is the line's, setting the column's (Read: Tags in attributes)."
                                )
                                .say()
                                .into();
                                cell
                            })
                            .collect();
                        self.table_line(title, &cells, edge, items, theme, window, cx);
                    }
                }
            }
        }
    }

    /// Settings from several pages, each group under its page's title and
    /// section, in the pages' order: what a search finds, what was
    /// changed.
    fn grouped_rows(
        &mut self,
        rows: Vec<Snapshot>,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let mut groups: Vec<((Page, String), Vec<Snapshot>)> = Vec::new();
        for row in rows {
            let at = (Page::of_spec(&row.spec), row.spec.section.clone());
            match groups.last_mut() {
                Some((last, rows)) if *last == at => rows.push(row),
                _ => groups.push((at, vec![row])),
            }
        }
        for ((page, _), rows) in groups {
            let section = &rows[0].spec.section_title;
            let mut caption = self.page_title(&page);
            if !section.is_empty() {
                caption = words!(
                    settings_found_on = "{ $page } › { $section }",
                    page = caption,
                    section = section.clone(),
                    note = "The caption over settings found or changed: the page they are on, then their section."
                )
                .say();
            }
            Self::caption(items, caption, theme);
            for (index, row) in rows.iter().enumerate() {
                let edge = Edge {
                    first: index == 0,
                    last: index + 1 == rows.len(),
                };
                self.setting_row(row, edge, items, theme, window, cx);
            }
        }
    }

    fn plugin_row(
        &mut self,
        plugin: &PluginInfo,
        link: bool,
        edge: Edge,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) {
        let item = items.len();
        let id = plugin.id;
        let pending = self.toggling.contains_key(id);
        let shown = self.toggling.get(id).copied().unwrap_or(plugin.ticked);
        let title = if link {
            plugin.title.say()
        } else {
            words!(
                settings_plugin_enabled = "Enabled",
                note = "The switch atop a plugin's own page, turning the plugin on or off."
            )
            .say()
        };
        let texts = {
            let mut texts = Self::texts(title, plugin.description.say(), theme);
            // What it may do (ADR-044), a list said as the reader's
            // language joins one, and where one from outside Skwir is.
            let may = (!plugin.capabilities.is_empty()).then(|| {
                let what = plugin
                    .capabilities
                    .iter()
                    .map(skwir_core::permissions::Capability::said);
                words!(
                    settings_plugin_may = "May: { $what }",
                    what = skwir_core::words::List::and(what),
                    note = "Under a plugin from outside Skwir: what it is allowed to do, a list of what each permission lets it do, each beginning in lower case (reads what files hold and starts programs)."
                )
                .say()
            });
            let from = plugin.origin.as_ref().map(|origin| {
                words!(
                    settings_plugin_from = "From { $origin }",
                    origin = origin.clone(),
                    note =
                        "Under a plugin from outside Skwir: where it was installed from, a path."
                )
                .say()
            });
            for (icon, text) in [("lock", may), ("plugin", from)] {
                if let Some(text) = text {
                    texts = texts.child(
                        controls::noted(icon, theme.text_muted, 13., text)
                            .text_body()
                            .text_color(theme.text_muted),
                    );
                }
            }
            // Its group off (ADR-153, 2): ticked, it waits for its group.
            if plugin.ticked && !plugin.group_enabled {
                texts = texts.child(
                    controls::noted(
                        "info",
                        theme.text_muted,
                        13.,
                        words!(
                            settings_plugin_with_group = "Comes on with its group",
                            note = "Under a plugin whose group of plugins is switched off on the Plugins page: it is ticked, and turns on once its group does."
                        )
                        .say(),
                    )
                    .text_body()
                    .text_color(theme.text_muted),
                );
            }
            if plugin.new {
                texts = texts.child(
                    div()
                        .flex()
                        .child(controls::badge(new_word(), theme.accent, theme).text_small()),
                );
            }
            if let Some(requirements) = &self.requirements {
                for status in requirements.iter().filter(|status| status.plugin == id) {
                    let (icon, color, text) = if status.found {
                        (
                            "check",
                            theme.text_muted,
                            words!(
                                settings_plugin_requirement_found = "{ $program } found",
                                program = status.name.clone(),
                                note = "Under a plugin: a program or library it uses was found; program is its name (ffmpeg), a program's or a library's, which is not known: where a word would agree with it, choose one that need not (available)."
                            )
                            .say(),
                        )
                    } else {
                        (
                            "warning",
                            match (plugin.enabled, status.required) {
                                (true, true) => theme.error,
                                (true, false) => theme.warning,
                                (false, _) => theme.text_muted,
                            },
                            // With what installs it, where its package or
                            // flag can be named (ADR-041 amended).
                            match &status.installer {
                                Some(Installer::Package(package)) => words!(
                                    settings_plugin_requirement_missing_package = "{ $program } not found — { $purpose }: { $package } installs it",
                                    program = status.name.clone(),
                                    purpose = status.purpose.clone(),
                                    package = package.clone(),
                                    note = "Under a plugin: one of Skwir's helpers is missing; program is its name (skwir-mermaid-worker), purpose what it is needed for, package the package of this system's that installs it (skwir-documents), as written."
                                ),
                                Some(Installer::NixFlag(flag)) => words!(
                                    settings_plugin_requirement_missing_nix = "{ $program } not found — { $purpose }: turn on { $flag } in Skwir's Nix package",
                                    program = status.name.clone(),
                                    purpose = status.purpose.clone(),
                                    flag = flag.clone(),
                                    note = "Under a plugin, in a Skwir built by Nix: one of Skwir's helpers is missing; program is its name (skwir-mermaid-worker), purpose what it is needed for, flag the option of Skwir's Nix package that builds it (withMermaid), as written."
                                ),
                                None => words!(
                                    settings_plugin_requirement_missing = "{ $program } not found — { $purpose }",
                                    program = status.name.clone(),
                                    purpose = status.purpose.clone(),
                                    note = "Under a plugin: a program or library it uses is missing; program is its name (ffmpeg), purpose what it is needed for."
                                ),
                            }
                            .say(),
                        )
                    };
                    texts = texts.child(
                        controls::noted(icon, color, 13., text)
                            .text_body()
                            .text_color(color),
                    );
                }
            }
            texts
        };
        // Its Settings button and its switch, beside the texts or under
        // them (`elements::beside`).
        let mut end = div().flex().items_center().gap_4();
        // To where its settings are, by their subject.
        if link && plugin.enabled && self.rows.iter().any(|row| row.spec.owner() == id) {
            let focus = self.handle(&format!("plugin-settings:{id}"), cx);
            self.stop(&focus, Some(item), None);
            end = end.child(
                controls::button(
                    format!("plugin-settings-{id}"),
                    words!(
                        settings_plugin_settings = "Settings",
                        note = "The button on a plugin's row going to where its settings are."
                    )
                    .say(),
                    None,
                    ButtonStyle::Plain,
                    &focus,
                    theme,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.nav, cx);
                    this.go_to_plugin(id, cx);
                })),
            );
        }
        let focus = self.handle(&format!("plugin:{id}"), cx);
        self.stop(&focus, Some(item), None);
        end = end.child(
            controls::switch(format!("plugin-{id}"), shown, &focus, theme)
                .when(self.a11y, |d| d.aria_label(plugin.title.say()))
                .when(pending, |d| d.opacity(0.5))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.toggling.contains_key(id) {
                        this.set_plugin(id, !shown, cx);
                    }
                })),
        );
        items.push(
            card_row(theme, edge)
                .when(!plugin.group_enabled, |row| row.opacity(0.6))
                .child(crate::elements::beside::beside(texts, end, TEXTS_SHARE))
                .into_any_element(),
        );
    }

    /// A group's heading on the Plugins page (ADR-153, 7): its name, a
    /// button folding its plugins, how many are on, New, what it brings
    /// and what it lacks (ADR-153, 8); its switch, but for Essentials and
    /// the plugins from outside, which have none. The first row of the
    /// card its plugins end, unfolded.
    fn plugins_heading(
        &mut self,
        heading: Option<Group>,
        all: &[PluginInfo],
        unfolded: bool,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) {
        let item = items.len();
        let gid = heading.map_or("outside", Group::id);
        let title = heading_title(heading).say();
        let fold = self.handle(&format!("plugins-group:{gid}"), cx);
        self.stop(&fold, Some(item), None);
        let on = all.iter().filter(|plugin| plugin.enabled).count();
        let count = words!(
            settings_plugins_group_count = "{ $on } of { $of } on",
            on = on,
            of = all.len(),
            note = "Beside a group's name on the Plugins page: how many of its plugins are on, of how many."
        )
        .say();
        let new = heading.is_some_and(|group| self.app.plugins.group_is_new(group));
        let mut name = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                controls::button(
                    format!("plugins-group-{gid}"),
                    title.clone(),
                    Some(if unfolded { "chevron" } else { "chevron-right" }),
                    ButtonStyle::Plain,
                    &fold,
                    theme,
                )
                .aria_expanded(unfolded)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.plugins_unfolded.remove(&heading) {
                        this.plugins_unfolded.insert(heading);
                    }
                    cx.notify();
                })),
            )
            .child(
                div()
                    .text_small()
                    .text_color(theme.text_muted)
                    .whitespace_nowrap()
                    .child(count),
            );
        if new {
            name = name.child(controls::badge(new_word(), theme.accent, theme).text_small());
        }
        let mut texts = div()
            .flex_1()
            .min_w(gpui::relative(TEXTS_SHARE))
            .flex()
            .flex_col()
            .gap(sized(3.))
            .child(name);
        if let Some(line) = heading_line(heading) {
            texts = texts.child(div().text_color(theme.text_muted).child(line.say()));
        }
        if let (Some(group), Some(probed)) = (heading, &self.requirements) {
            // Said as a plugin's row says what it lacks, muted where the
            // group is off, as a row of a plugin off is.
            let off = group.has_switch() && all.first().is_some_and(|plugin| !plugin.group_enabled);
            let color = if off { theme.text_muted } else { theme.warning };
            for lack in skwir_core::plugin::lacks(group, &self.plugins, probed) {
                texts = texts.child(
                    controls::noted("warning", color, 13., lack_said(&lack).say())
                        .text_body()
                        .text_color(color),
                );
            }
        }
        let mut end = div().flex().items_center().gap_4();
        if let Some(group) = heading.filter(|group| group.has_switch()) {
            let actual = all.first().is_none_or(|plugin| plugin.group_enabled);
            let pending = self.group_toggling.contains_key(&group);
            let shown = self.group_toggling.get(&group).copied().unwrap_or(actual);
            let focus = self.handle(&format!("plugins-group-switch:{gid}"), cx);
            self.stop(&focus, Some(item), None);
            end = end.child(
                controls::switch(format!("plugins-group-switch-{gid}"), shown, &focus, theme)
                    .when(self.a11y, |d| d.aria_label(title.clone()))
                    .when(pending, |d| d.opacity(0.5))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.group_toggling.contains_key(&group) {
                            this.set_group(group, !shown, cx);
                        }
                    })),
            );
        }
        items.push(
            card_row(
                theme,
                Edge {
                    first: true,
                    last: !unfolded,
                },
            )
            .child(crate::elements::beside::beside(texts, end, TEXTS_SHARE))
            .into_any_element(),
        );
    }

    // ------------------------------------------------------------ pages

    /// What the Plugins page shows above its list: its filter.
    fn plugins_toolbar(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = self.plugins_filter.focus_handle(cx);
        self.stop(&focus, None, None);
        let focused = self.plugins_filter.read(cx).is_focused(window);
        div()
            .flex_none()
            .px_6()
            .pb_3()
            .flex()
            .items_center()
            .child(controls::field(
                &self.plugins_filter,
                None,
                focused,
                false,
                Some("search"),
                theme,
            ))
            .into_any_element()
    }

    /// The plugins by group (`headings`), plugins by name (`by_name`),
    /// those the filter keeps (`plugin_found`).
    fn page_plugins(
        &mut self,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // Its own settings first: what later versions add (ADR-153, 3).
        self.page_rows(&Page::Plugins, items, theme, window, cx);
        let typed = self.plugins_filter.read(cx).text().trim().to_owned();
        let words = collate::Words::new(&typed);
        let mut shown = 0;
        for heading in headings() {
            let all: Vec<PluginInfo> = self
                .plugins
                .iter()
                .filter(|plugin| plugin.group == heading)
                .cloned()
                .collect();
            let mut plugins: Vec<PluginInfo> = all
                .iter()
                .filter(|plugin| plugin_found(plugin, &words))
                .cloned()
                .collect();
            if plugins.is_empty() {
                continue;
            }
            shown += plugins.len();
            by_name(&mut plugins);
            // Folded as the dialog opens; a filter unfolds what it keeps.
            let unfolded = !words.is_empty() || self.plugins_unfolded.contains(&heading);
            // Each group a card of its own, apart from the next.
            items.push(div().flex_none().pt_3().into_any_element());
            self.plugins_heading(heading, &all, unfolded, items, theme, cx);
            if unfolded {
                for (index, plugin) in plugins.iter().enumerate() {
                    let edge = Edge {
                        first: false,
                        last: index + 1 == plugins.len(),
                    };
                    self.plugin_row(plugin, true, edge, items, theme, cx);
                }
            }
        }
        if shown == 0 && !words.is_empty() {
            Self::note(
                items,
                words!(
                    settings_no_plugin = "No plugin matches { $typed }.",
                    typed = skwir_core::words::Name(typed.clone()),
                    note = "Said on the Plugins page when its filter keeps none: typed is what was typed."
                )
                .say(),
                theme,
            );
        }
    }

    fn page_general(
        &mut self,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.page_rows(&Page::General, items, theme, window, cx);
        Self::caption(
            items,
            words!(
                settings_file = "Settings file",
                note = "A caption on the General page, above where the settings file is."
            )
            .say(),
            theme,
        );
        let item = items.len();
        let location = self.app.settings.path().map_or_else(
            || {
                words!(
                    settings_in_memory = "Settings are kept in memory for this session.",
                    note = "Said where the settings file would be named, when there is none."
                )
                .say()
            },
            |path| {
                words!(
                    settings_file_at = "{ $path }. It lists only what differs from the defaults.",
                    path = crate::settings::home_shown(path),
                    note = "Where the settings file is, from ~ where it is under the home folder."
                )
                .say()
            },
        );
        let edit_as_text = words!(
            settings_edit_as_text = "Edit as text",
            note = "The row opening the settings file in an editor."
        );
        let open = self.handle("open-file", cx);
        self.stop(&open, Some(item), None);
        items.push(
            card_row(
                theme,
                Edge {
                    first: true,
                    last: true,
                },
            )
            .child(Self::texts(edit_as_text.say(), location, theme))
            .child(
                controls::button(
                    "settings-open-file",
                    words!(
                        settings_open_file = "Open",
                        note = "The button opening the settings file in an editor."
                    )
                    .say(),
                    Some("external"),
                    ButtonStyle::Plain,
                    &open,
                    theme,
                )
                .aria_description(edit_as_text.say())
                .on_click(cx.listener(|this, _, _, _| this.open_file())),
            )
            .into_any_element(),
        );
    }

    /// Changed by you: what a page reached revealed (every setting that
    /// differed from its default, every plugin switched from how skwir
    /// comes), then Restore all.
    fn page_changed(
        &mut self,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let rows: Vec<Snapshot> = self
            .rows
            .iter()
            .filter(|row| self.revealed.contains(&row.spec.key))
            .map(|row| Snapshot::of(row, self))
            .collect();
        let mut plugins: Vec<PluginInfo> = self
            .plugins
            .iter()
            .filter(|plugin| self.revealed_plugins.contains(plugin.id))
            .cloned()
            .collect();
        by_name(&mut plugins);
        if rows.is_empty() && plugins.is_empty() {
            Self::note(
                items,
                words!(
                    settings_nothing_changed =
                        "Every setting has its default value, and every plugin is as Skwir comes.",
                    note = "Said on Changed by you when nothing differs from how skwir comes."
                )
                .say(),
                theme,
            );
            return;
        }
        self.grouped_rows(rows, items, theme, window, cx);
        if !plugins.is_empty() {
            Self::caption(items, plugins_caption().say(), theme);
            for (index, plugin) in plugins.iter().enumerate() {
                let edge = Edge {
                    first: index == 0,
                    last: index + 1 == plugins.len(),
                };
                self.plugin_row(plugin, true, edge, items, theme, cx);
            }
        }
        items.push(div().flex_none().h(sized(24.)).into_any_element());
        let item = items.len();
        let modified = self.rows.iter().filter(|row| row.modified()).count();
        let reset = self.handle("reset-all", cx);
        let description = match modified {
            0 => words!(
                settings_all_default = "Every setting already has its default value.",
                note = "Beside Restore all, when no setting differs from its default."
            ),
            n => words!(
                settings_differ = "{ $count ->
        [one] { $count } setting differs from its default. Plugins stay enabled or disabled as they are.
       *[other] { $count } settings differ from their defaults. Plugins stay enabled or disabled as they are.
    }",
                count = n,
                note = "Beside Restore all: count is how many settings it gives back their defaults."
            ),
        }
        .say();
        let mut row = card_row(
            theme,
            Edge {
                first: true,
                last: true,
            },
        )
        .child(Self::texts(
            words!(
                settings_restore_defaults = "Restore defaults",
                note =
                    "The row at the end of Changed by you giving every setting back its default."
            )
            .say(),
            description,
            theme,
        ));
        if modified > 0 {
            self.stop(&reset, Some(item), None);
            row = row.child(
                controls::button(
                    "settings-reset-all",
                    if self.reset_armed {
                        words!(
                            settings_restore_confirm = "Click again to restore",
                            note = "Restore all, once clicked, asking to be clicked again to give every setting back its default."
                        )
                    } else {
                        words!(
                            settings_restore_all = "Restore all…",
                            note = "The button giving every setting back its default, after a second click."
                        )
                    }
                    .say(),
                    None,
                    ButtonStyle::Danger,
                    &reset,
                    theme,
                )
                .on_click(cx.listener(|this, _, _, cx| this.reset_all(cx))),
            );
        }
        items.push(row.into_any_element());
    }

    fn page_plugin(
        &mut self,
        id: &str,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(plugin) = self.plugins.iter().find(|plugin| plugin.id == id).cloned() else {
            Self::note(
                items,
                words!(
                    settings_plugin_absent = "This plugin is not part of this build.",
                    note = "Said on a plugin's page when skwir was built without it."
                )
                .say(),
                theme,
            );
            return;
        };
        self.plugin_row(
            &plugin,
            false,
            Edge {
                first: true,
                last: true,
            },
            items,
            theme,
            cx,
        );
        if !plugin.enabled {
            Self::note(
                items,
                words!(
                    settings_plugin_off = "Turn the plugin on to change its settings.",
                    note = "Said on a plugin's page while the plugin is off."
                )
                .say(),
                theme,
            );
            return;
        }
        items.push(div().flex_none().h(sized(16.)).into_any_element());
        self.page_rows(&Page::Plugin(id.to_owned()), items, theme, window, cx);
    }

    /// What the search finds for `query`: the rows, by their place among
    /// `rows`, and the plugins in the order shown. Found once for each
    /// query, words said and listing (`SearchFound`).
    fn search_found(&mut self, query: &str) -> (Rc<[usize]>, Rc<[PluginInfo]>) {
        let asked = SearchAsked::now(query, self.listed);
        if let Some(found) = self.search_found.kept_for(&asked) {
            return found;
        }
        let words = collate::Words::new(query);
        // Each plugin's title said once, not once a row.
        let titles: HashMap<&str, String> = self
            .plugins
            .iter()
            .map(|plugin| (plugin.id, plugin.title.say()))
            .collect();
        let plugin_title = |id: &str| titles.get(id).cloned().unwrap_or_else(|| id.to_owned());
        // Every setting, folded or not, under its page and section.
        let rows: Rc<[usize]> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                let page = row.page();
                let page_title = match (page.builtin(), &page) {
                    (Some(builtin), _) => builtin.title().say(),
                    (None, Page::Plugin(id)) => plugin_title(id),
                    (None, _) => String::new(),
                };
                let owner = plugin_title(row.spec.owner());
                spec_matches(&words, &row.spec, [&page_title, &owner])
            })
            .map(|(at, _)| at)
            .collect();
        let mut plugins: Vec<PluginInfo> = self
            .plugins
            .iter()
            .filter(|plugin| plugin_found(plugin, &words))
            .cloned()
            .collect();
        by_name(&mut plugins);
        let plugins: Rc<[PluginInfo]> = plugins.into();
        self.search_found
            .keep(asked, Rc::clone(&rows), Rc::clone(&plugins));
        (rows, plugins)
    }

    fn search_results(
        &mut self,
        query: &str,
        items: &mut Vec<AnyElement>,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let (rows, plugins) = self.search_found(query);
        // Their values as they are now: found once, drawn each frame.
        let rows: Vec<Snapshot> = rows
            .iter()
            .filter_map(|at| self.rows.get(*at))
            .map(|row| Snapshot::of(row, self))
            .collect();
        let mut found = rows.len();
        self.grouped_rows(rows, items, theme, window, cx);
        if !plugins.is_empty() {
            found += plugins.len();
            Self::caption(items, plugins_caption().say(), theme);
            for (index, plugin) in plugins.iter().enumerate() {
                let edge = Edge {
                    first: index == 0,
                    last: index + 1 == plugins.len(),
                };
                self.plugin_row(plugin, true, edge, items, theme, cx);
            }
        }
        found += self.keys_found(query, items, theme, window, cx);
        found += self.exclusions_found(query, items, theme, cx);
        if found == 0 {
            Self::note(
                items,
                words!(
                    settings_nothing_found = "Nothing matches { $typed }.",
                    typed = skwir_core::words::Name(query.to_string()),
                    note = "Said when the settings' search finds nothing: typed is what was typed."
                )
                .say(),
                theme,
            );
        }
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.a11y = window.is_a11y_active();
        let theme = cx.global::<Theme>().clone();
        self.stops.clear();
        self.row_items.clear();
        self.record_stops.clear();
        self.record_picks.clear();
        // The list of pages beside the page, or in a narrow dialog the
        // page menu in the header, the search field under it: the stops
        // follow them as they are drawn.
        let lists = lists_pages(window);
        // The page menu is the narrow dialog's alone: left open as the
        // window widens, nothing would show it, and Escape would close it
        // rather than the dialog.
        if lists && self.dropdown.as_deref() == Some(PAGES_MENU) {
            self.dropdown = None;
        }
        let search_focus = self.search.focus_handle(cx);
        let nav = self.nav.clone();
        if lists {
            self.stop(&search_focus, None, None);
            self.stop(&nav, None, None);
        } else {
            self.stop(&nav, None, None);
            self.stop(&search_focus, None, None);
        }
        let sidebar = lists.then(|| self.render_sidebar(&theme, window, cx));

        let query = self.query(cx);
        let mut items: Vec<AnyElement> = Vec::new();
        // What the Keyboard page shows above its list, and the list, or the
        // form of a new shortcut, in place of the page's scrolling items.
        let mut toolbar: Option<AnyElement> = None;
        let mut content: Option<AnyElement> = None;
        if self.read_only {
            items.push(
                controls::noted(
                    "lock",
                    theme.warning,
                    14.,
                    words!(
                        settings_read_only = "Your settings file is read-only (Home Manager links it, say): a change here is not kept. Change them where they are declared.",
                        note = "Above every page of the settings when the settings file cannot be written."
                    )
                    .say(),
                )
                .flex_none()
                .mt_4()
                .text_body()
                .text_color(theme.warning)
                .into_any_element(),
            );
        }
        let (title, subtitle): (String, String) = if query.is_empty() {
            let page = self.page.clone();
            let subtitle = page
                .builtin()
                .map_or_else(String::new, |b| b.intro(&self.pages()).say());
            match &page {
                Page::General => self.page_general(&mut items, &theme, window, cx),
                Page::Changed => self.page_changed(&mut items, &theme, window, cx),
                Page::Plugins => {
                    toolbar = Some(self.plugins_toolbar(&theme, window, cx));
                    self.page_plugins(&mut items, &theme, window, cx);
                }
                Page::Keyboard => {
                    toolbar = Some(self.keys_toolbar(&theme, window, cx));
                    if self.keys.new.is_some() {
                        content = Some(self.new_shortcut_page(&theme, window, cx));
                    } else if self.keys.as_records {
                        self.page_rows(&Page::Keyboard, &mut items, &theme, window, cx);
                    } else {
                        content = Some(self.keys_list(window, cx));
                    }
                }
                Page::Exclusions => {
                    toolbar = Some(self.exclusions_toolbar(&theme, window, cx));
                    content = Some(self.exclusions_list(&theme, window, cx));
                }
                // What the indexes leave out is the Exclusions page's.
                Page::Index => {
                    self.index_absent(&mut items, &theme, cx);
                    self.index_exclusions(&mut items, &theme, cx);
                    self.page_rows(&Page::Index, &mut items, &theme, window, cx);
                }
                // Its private folders are the Exclusions page's, on Agents.
                Page::Privacy => {
                    self.privacy_folders(&mut items, &theme, cx);
                    self.page_rows(&Page::Privacy, &mut items, &theme, window, cx);
                }
                Page::Plugin(id) => self.page_plugin(id, &mut items, &theme, window, cx),
                page => {
                    if self.page_rows(page, &mut items, &theme, window, cx) == 0 {
                        Self::note(
                            &mut items,
                            words!(
                                settings_page_empty = "Nothing to adjust here now.",
                                note = "Said on a page of the settings that has none to show."
                            )
                            .say(),
                            &theme,
                        );
                    }
                }
            }
            (self.page_title(&page), subtitle)
        } else {
            self.search_results(&query, &mut items, &theme, window, cx);
            (
                words!(
                    settings_search_results = "Search results",
                    note = "The title of the settings while their search shows what it found."
                )
                .say(),
                String::new(),
            )
        };

        if let Some(key) = self.take_scroll_target()
            && let Some(item) = self.row_items.get(&key)
        {
            self.scroll.scroll_to_item(*item);
        }

        let bar = self.key_editor_bar(&theme, window, cx);
        let close = self.handle("close", cx);
        self.stop(&close, None, None);
        // What the Exclusions page has open over the dialog takes Tab alone.
        let modal = if self.page == Page::Exclusions && query.is_empty() {
            self.exclusions_modal(&theme, window, cx)
        } else {
            None
        };
        // The save's status follows the title, in the line it already
        // takes: a save never narrows the subtitle.
        let status = if self.saving() {
            Some((
                None,
                words!(
                    settings_saving = "Saving…",
                    note = "After a page's title while a change of the settings is being saved."
                ),
            ))
        } else if self.saved_flash {
            Some((
                Some("check"),
                words!(
                    settings_saved = "Saved",
                    note = "After a page's title, for a moment, once a change of the settings is saved."
                ),
            ))
        } else {
            None
        }
        .map(|(icon, text)| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(sized(5.))
                .text_small()
                .text_color(theme.text_muted)
                .children(icon.map(|name| controls::glyph(name, theme.text_muted, 13.)))
                .child(text.say())
        });
        let header = div()
            .flex_none()
            .px_6()
            .pt_5()
            .pb_3()
            .flex()
            .items_start()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(if lists {
                                div().text_title().child(title).into_any_element()
                            } else {
                                self.page_menu(title, &theme, window, cx)
                            })
                            .children(status),
                    )
                    .when(!subtitle.is_empty(), |d| {
                        d.child(
                            div()
                                .text_body()
                                .text_color(theme.text_muted)
                                .child(subtitle),
                        )
                    }),
            )
            .child(
                controls::icon_button(
                    "settings-close",
                    "close",
                    words!(
                        settings_close = "Close",
                        note = "The button closing the settings."
                    )
                    .say(),
                    &close,
                    &theme,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close))),
            );
        let search = (!lists).then(|| {
            div()
                .flex_none()
                .px_6()
                .pb_3()
                .child(self.search_field(&theme, window, cx))
        });
        // The read-only warning stays above a page that is not its items.
        let warning = (content.is_some() && !items.is_empty()).then(|| {
            div()
                .flex_none()
                .px_6()
                .pb_2()
                .children(items.drain(..))
                .into_any_element()
        });
        let content = content.unwrap_or_else(|| {
            let body = div()
                .id("settings-page")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .flex()
                .flex_col()
                .px_6()
                .pb_6()
                .children(items);
            // A column, like the one the body used to sit in directly: the
            // page keeps the height it scrolls within.
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(body)
                .child(crate::elements::scrollbar::vertical(
                    "settings-scrollbar",
                    crate::elements::scrollbar::Scrolls::Offset(self.scroll.clone()),
                ))
                .into_any_element()
        });
        let panel = div()
            .id("settings")
            .role(gpui::Role::Dialog)
            .aria_modal()
            .aria_label(
                words!(
                    settings_dialog = "Settings",
                    note = "What the settings dialog is named to a screen reader."
                )
                .say(),
            )
            .w(relative(DIALOG_SHARE))
            .max_w(sized(DIALOG_MAX))
            .h(relative(0.9))
            .max_h(sized(680.))
            .flex()
            .overflow_hidden()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.bg)
            .shadow_lg()
            // Whole-pixel line heights keep every row height integral, so the
            // one-pixel dividers between rows never fall between two pixels.
            .line_height(sized(20.))
            .track_focus(&self.root)
            .key_context("Settings")
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(sidebar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(search)
                    .children(warning)
                    .children(toolbar)
                    .child(content)
                    .children(bar),
            )
            .children(modal);
        // The backdrop closes the dialog: nothing is lost, every change is
        // already applied.
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .occlude()
            .bg(theme.scrim)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close)),
            )
            .child(panel)
    }
}

/// What a group's line says it lacks (ADR-153, 8): the helper, or the
/// engines any one of which would do, what stops without them, and what
/// installs them where their packages or Nix's flags can be named
/// (ADR-041 amended).
fn lack_said(lack: &Lack) -> Words {
    let purposes = skwir_core::words::List::and(lack.purposes.iter().cloned());
    let programs =
        || skwir_core::words::List::and(lack.programs.iter().cloned().map(Words::as_written));
    let packages: Vec<String> = lack
        .installers
        .iter()
        .filter_map(|installer| match installer {
            Installer::Package(package) => Some(package.clone()),
            Installer::NixFlag(_) => None,
        })
        .collect();
    let flags: Vec<String> = lack
        .installers
        .iter()
        .filter_map(|installer| match installer {
            Installer::NixFlag(flag) => Some(flag.clone()),
            Installer::Package(_) => None,
        })
        .collect();
    if lack.one_of() {
        if !packages.is_empty() && packages.len() == lack.installers.len() {
            words!(
                settings_plugins_group_lacks_one_of_packages =
                    "{ $programs } not found — { $purposes }: install { $packages }",
                programs = programs(),
                purposes = purposes,
                packages = skwir_core::words::List::or(packages.into_iter().map(Words::as_written)),
                note = "Under a group's name on the Plugins page: none of a plugin's engines (Skwir's helpers) is installed, any one of which would do; programs are their names, purposes what stops, as the plugin is named, packages the packages of this system's that install them, any one of them (skwir-documents, skwir-poppler or skwir-mupdf)."
            )
        } else if !flags.is_empty() && flags.len() == lack.installers.len() {
            words!(
                settings_plugins_group_lacks_one_of_nix = "{ $programs } not found — { $purposes }: turn on { $flags } in Skwir's Nix package",
                programs = programs(),
                purposes = purposes,
                flags = skwir_core::words::List::or(flags.into_iter().map(Words::as_written)),
                note = "Under a group's name on the Plugins page, in a Skwir built by Nix: none of a plugin's engines (Skwir's helpers) is built, any one of which would do; programs are their names, purposes what stops, as the plugin is named, flags the options of Skwir's Nix package that build them, any one of them (withPdfium, withPoppler or withMupdf), as written."
            )
        } else {
            words!(
                settings_plugins_group_lacks_one_of =
                    "{ $programs } not found — { $purposes }: install one of them",
                programs = programs(),
                purposes = purposes,
                note = "Under a group's name on the Plugins page: none of a plugin's engines (Skwir's helpers) is installed, any one of which would do; programs are their names, purposes what stops, as the plugin is named."
            )
        }
    } else {
        let program = lack.programs.first().cloned().unwrap_or_default();
        match lack.installers.as_slice() {
            [Installer::Package(package)] => words!(
                settings_plugins_group_lacks_package =
                    "{ $program } not found — { $purposes }: { $package } installs it",
                program = program,
                purposes = purposes,
                package = package.clone(),
                note = "Under a group's name on the Plugins page, as under a plugin: one of Skwir's helpers is not installed; program is its name, purposes a list of what stops, each as its plugin says it, package the package of this system's that installs it (skwir-documents), as written."
            ),
            [Installer::NixFlag(flag)] => words!(
                settings_plugins_group_lacks_nix = "{ $program } not found — { $purposes }: turn on { $flag } in Skwir's Nix package",
                program = program,
                purposes = purposes,
                flag = flag.clone(),
                note = "Under a group's name on the Plugins page, as under a plugin, in a Skwir built by Nix: one of Skwir's helpers is not built; program is its name, purposes a list of what stops, each as its plugin says it, flag the option of Skwir's Nix package that builds it (withMermaid), as written."
            ),
            _ => words!(
                settings_plugins_group_lacks = "{ $program } not found — { $purposes }",
                program = program,
                purposes = purposes,
                note = "Under a group's name on the Plugins page, as under a plugin: one of Skwir's helpers is not installed; program is its name, purposes a list of what stops, each as its plugin says it."
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Warned, fold_holds, lists_pages_at, shown_folded, size_part, written_at};
    use crate::sizes::{Part, Text};
    use crate::theme::{Base, Contrast, Theme};
    use skwir_core::words::Words;

    /// A page folded shows its essentials, what the page reached revealed,
    /// and a setting whose owner warns of something now (an index past its
    /// room), which waits under More settings otherwise: what it says must
    /// be seen; and once it warned, until another page is reached, so its
    /// row does not go as its warning does.
    #[test]
    fn a_setting_that_warns_is_shown_while_its_page_is_folded() {
        use skwir_core::settings::SettingSpec;
        let room = || {
            SettingSpec::integer(
                "probe.mb",
                Words::as_written("Room"),
                Words::as_written("In megabytes."),
                256,
                (16, 1024),
            )
        };
        let none = std::collections::BTreeSet::new();
        let it = std::collections::BTreeSet::from(["probe.mb".to_owned()]);
        let quiet = Warned::default();
        assert!(!shown_folded(&room(), &none, &quiet), "under More settings");
        assert!(shown_folded(&room().essential(), &none, &quiet));
        assert!(shown_folded(&room(), &it, &quiet));
        let warning = room().warning(Words::as_written("Full: raise the room."));
        assert!(shown_folded(&warning, &none, &quiet), "its warning seen");
        let mut warned = Warned::default();
        warned.note([&warning]);
        assert!(shown_folded(&room(), &none, &warned), "warned since");

        // The fold holds one setting fewer while one warns.
        let other = || {
            SettingSpec::integer(
                "probe.other",
                Words::as_written("Other"),
                Words::as_written("In megabytes."),
                8,
                (1, 64),
            )
        };
        let (essential, small, plain) = (room().essential(), other(), room());
        assert_eq!(fold_holds([&essential, &small, &plain], &none, &quiet), 2);
        assert_eq!(fold_holds([&essential, &small, &warning], &none, &quiet), 1);

        // Its warning taken back, it stays until another page is reached;
        // then only what warns then is.
        warned.note([&plain]);
        assert!(shown_folded(&plain, &none, &warned), "kept on this page");
        warned.reached([&plain]);
        assert!(
            !shown_folded(&plain, &none, &warned),
            "another page reached"
        );
        warned.reached([&warning]);
        assert!(shown_folded(&room(), &none, &warned));
    }

    /// A group's line names what installs what it lacks, where it can be
    /// named (ADR-041 amended): the package, the packages any one of
    /// which would do, Nix's flag, or the helper alone.
    #[test]
    fn a_lack_says_what_installs_it() {
        use skwir_core::plugin::{Installer, Lack};
        let lack = |programs: &[&str], installers: Vec<Installer>| Lack {
            programs: programs.iter().map(|p| (*p).to_owned()).collect(),
            purposes: vec![Words::as_written("Mermaid diagrams")],
            installers,
        };
        let package = |name: &str| Installer::Package(name.to_owned());
        let said = |lack: Lack| super::lack_said(&lack).english();
        assert_eq!(
            said(lack(
                &["skwir-mermaid-worker"],
                vec![package("skwir-documents")]
            )),
            "skwir-mermaid-worker not found — Mermaid diagrams: skwir-documents installs it"
        );
        assert_eq!(
            said(lack(
                &["skwir-mermaid-worker"],
                vec![Installer::NixFlag("withMermaid".to_owned())]
            )),
            "skwir-mermaid-worker not found — Mermaid diagrams: turn on withMermaid in Skwir's Nix package"
        );
        assert_eq!(
            said(lack(&["skwir-mermaid-worker"], vec![])),
            "skwir-mermaid-worker not found — Mermaid diagrams"
        );
        let engines = [
            "skwir-pdf-worker",
            "skwir-poppler-worker",
            "skwir-mupdf-worker",
        ];
        assert_eq!(
            said(lack(
                &engines,
                vec![
                    package("skwir-documents"),
                    package("skwir-poppler"),
                    package("skwir-mupdf")
                ]
            )),
            "skwir-pdf-worker, skwir-poppler-worker, and skwir-mupdf-worker not found — Mermaid diagrams: install skwir-documents, skwir-poppler, or skwir-mupdf"
        );
        assert!(said(lack(&engines, vec![])).ends_with(": install one of them"));
    }

    /// The Plugins page heads Essentials first, the other groups by name,
    /// the plugins from outside last (ADR-153, 7), and lists plugins by
    /// name, as file names are.
    #[test]
    fn plugins_and_their_groups_stand_by_name() {
        use skwir_core::plugin::{Group, PluginInfo};
        let titles: Vec<String> = super::headings()
            .into_iter()
            .map(|heading| super::heading_title(heading).english())
            .collect();
        assert_eq!(
            titles,
            [
                "Essentials",
                "Audio and video",
                "Documents and reading",
                "Finding and overview",
                "Maps, 3D and circuits",
                "Power tools",
                "Remote folders",
                "Tags and notes",
                "From outside Skwir",
            ]
        );
        let plugin = |title: &str| PluginInfo {
            id: "x",
            title: Words::as_written(title.to_owned()),
            description: Words::as_written(""),
            group: Some(Group::Tools),
            enabled: true,
            ticked: true,
            group_enabled: true,
            new: false,
            enabled_by_default: true,
            capabilities: skwir_core::permissions::Capabilities::NONE,
            origin: None,
        };
        let mut plugins = vec![
            plugin("Zip"),
            plugin("éditeur"),
            plugin("Audio 10"),
            plugin("Audio 9"),
        ];
        super::by_name(&mut plugins);
        let names: Vec<String> = plugins.iter().map(|p| p.title.english()).collect();
        assert_eq!(names, ["Audio 9", "Audio 10", "éditeur", "Zip"]);
    }

    /// What the search found is kept for its query, the words said and the
    /// rows listed: found again once any moves, a language chosen too.
    #[test]
    fn what_the_search_found_is_kept_while_its_words_are_said() {
        use super::{SearchAsked, SearchFound};
        use std::rc::Rc;
        let mut found = SearchFound::default();
        let asked = || SearchAsked::now("trash", 1);
        assert!(found.kept_for(&asked()).is_none());
        found.keep(asked(), Rc::from([3, 5]), Rc::from([]));
        assert_eq!(found.kept_for(&asked()).unwrap().0[..], [3, 5], "kept");
        assert!(found.kept_for(&SearchAsked::now("tras", 1)).is_none());
        assert!(found.kept_for(&SearchAsked::now("trash", 2)).is_none());
        skwir_core::locale::set_chosen(Some(skwir_core::words::PSEUDO.into()));
        let in_other_words = found.kept_for(&asked());
        skwir_core::locale::set_chosen(None);
        assert!(in_other_words.is_none(), "found again in the words said");
    }

    /// The Plugins page's filter keeps a plugin whose name, words, id,
    /// origin or group hold every word typed, case ignored.
    #[test]
    fn the_plugins_filter_keeps_what_holds_every_word() {
        use skwir_core::plugin::{Group, PluginInfo};
        let plugin = PluginInfo {
            id: "pdf-reader",
            title: Words::as_written("PDF reader"),
            description: Words::as_written("Reads documents page by page, as an éditeur would"),
            group: Some(Group::Documents),
            enabled: true,
            ticked: true,
            group_enabled: true,
            new: false,
            enabled_by_default: true,
            capabilities: skwir_core::permissions::Capabilities::NONE,
            origin: Some("Somewhere Else".into()),
        };
        let found =
            |typed: &str| super::plugin_found(&plugin, &skwir_core::collate::Words::new(typed));
        assert!(found(""));
        assert!(found("pdf"));
        assert!(found("READS page"), "words from its name and what it does");
        assert!(found("pdf-reader"), "its id");
        assert!(found("somewhere"), "where it comes from");
        assert!(found("documents and reading"), "its group's name");
        assert!(found("office comics"), "what its group brings");
        assert!(!found("pdf audio"), "every word");
        assert!(!found("player"));
        assert!(
            found("EDITEUR"),
            "case and accents folded, as names are ordered"
        );
    }

    /// The dialog's search finds a setting as a page's filter finds what
    /// it lists: every word in one of its texts (its title, what it says,
    /// its key, its page's title, a choice's label), folded alike.
    #[test]
    fn the_search_finds_a_setting_by_each_word() {
        use skwir_core::collate;
        use skwir_core::settings::SettingSpec;
        let spec = SettingSpec::choice(
            "ui.cards",
            Words::as_written("Draw the panes as cards"),
            "Each pane on a ground of its own.",
            "light",
            &[("light", "Légère"), ("none", "None")],
        );
        let found = |typed: &str| {
            super::spec_matches(&collate::Words::new(typed), &spec, ["Appearance", ""])
        };
        assert!(found("cards appearance"), "its title and its page's");
        assert!(found("ground PANES"));
        assert!(found("legere"), "a choice's label, accents folded");
        assert!(!found("cards sidebar"), "every word");
    }

    /// The dialog lists its pages while the page keeps its least width
    /// beside the list, at any text size; narrower, the page's title opens
    /// them as a menu (a 460 px window cut its rows' words, 2026-11-12).
    #[test]
    fn a_narrow_dialog_gives_its_list_of_pages_up() {
        use crate::sizes::Scale;
        assert!(lists_pages_at(1280., Scale::ONE));
        assert!(lists_pages_at(640., Scale::ONE));
        assert!(!lists_pages_at(560., Scale::ONE));
        assert!(!lists_pages_at(460., Scale::ONE));
        // At 150 %, the list and the page's least grow with the text.
        assert!(lists_pages_at(1280., Scale(1.5)));
        assert!(!lists_pages_at(800., Scale(1.5)));
    }

    #[test]
    fn a_text_size_s_choices_are_written_at_the_size_each_gives() {
        let mut theme = Theme::derive(&Base::own(false), Contrast::Normal);
        theme.reading_font = "Reading Serif".into();
        theme.code_font = "Code Mono".into();
        for part in Part::ALL {
            assert_eq!(size_part(part.key()), Some(part));
        }
        assert_eq!(size_part(crate::settings::FONT_KEY), None);
        // Each step's body text is its part's size at that step.
        let body = |part: Part, choice: &str| {
            f32::from(written_at(part, choice, &theme).0) * Text::Body.rems()
        };
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        for part in Part::ALL {
            let hundred = theme.sizes.with_step(part, 100).of(part);
            assert!(close(body(part, "100"), hundred));
            assert!(close(body(part, "200"), hundred * 2.));
            assert!(close(body(part, "80"), hundred * 0.8));
        }
        // In the part's font.
        assert_eq!(written_at(Part::Files, "110", &theme).1, theme.font);
        assert_eq!(written_at(Part::Reading, "110", &theme).1, "Reading Serif");
        assert_eq!(written_at(Part::Code, "110", &theme).1, "Code Mono");
    }

    /// A choice whose values look like something opens as the list that
    /// wears the one highlighted, however few its values.
    #[test]
    fn a_choice_of_looks_opens_as_the_list_that_previews() {
        use skwir_core::settings::{SettingSpec, Swatch};
        let few = || {
            SettingSpec::choice(
                "ui.x",
                Words::as_written("X"),
                "",
                "a",
                &[("a", "A"), ("b", "B")],
            )
        };
        assert!(!super::narrows(&few()));
        let swatch = Swatch {
            ground: 0,
            chrome: 0,
            text: 0xff_ffff,
            muted: 0,
            line: 0,
            accent: 0,
            selection: 0,
            selection_text: 0,
            success: 0,
            warning: 0,
            error: 0,
            dark: true,
        };
        assert!(super::narrows(&few().swatches(vec![Some(swatch), None])));
    }
}
