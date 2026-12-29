//! JPEG's dialog (ADR-179, 2): the only format with something to choose,
//! its quality, asked as a form the window draws (`skwir_core::form`),
//! saying what JPEG cannot keep before it is chosen. It opens on what was
//! chosen last, kept in memory until Skwir quits or the plugin is turned
//! off, never a setting.
use std::sync::{Arc, Mutex, PoisonError};

use skwir_core::App;
use skwir_core::cancel::CancelToken;
use skwir_core::convert::{JPEG_QUALITIES, JPEG_QUALITY};
use skwir_core::form::{Answer, Choice, Field, Form, Kind};
use skwir_core::words;
use skwir_core::words::{Name, Words};

/// The last quality chosen: the plugin's own, for the app it is added to.
#[derive(Clone, Default)]
pub(crate) struct Last(Arc<Mutex<Option<u8>>>);

impl Last {
    fn get(&self) -> Option<u8> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, quality: u8) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(quality);
    }

    /// Forget the last choice: the plugin turned off leaves no trace.
    pub(crate) fn forget(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

const QUALITY: &str = "quality";

/// The quality asked for `count` files, the first named `first`: `None`
/// when the dialog was cancelled, or no window can show it.
pub(crate) fn ask(
    app: &App,
    count: usize,
    first: &str,
    last: &Last,
    cancel: &CancelToken,
) -> Option<u8> {
    let opened = last.get().unwrap_or(JPEG_QUALITY);
    let Some(Answer::Accepted(values)) = app.fill(form(count, first, opened), cancel) else {
        return None;
    };
    let quality = values
        .get(QUALITY)
        .parse()
        .ok()
        .filter(|quality| JPEG_QUALITIES.contains(quality))
        .unwrap_or(opened);
    last.set(quality);
    Some(quality)
}

fn form(count: usize, first: &str, quality: u8) -> Form {
    let cards = JPEG_QUALITIES
        .into_iter()
        .map(|quality| {
            Choice::new(quality.to_string(), title_of(quality)).detail(detail_of(quality))
        })
        .collect();
    Form::new(
        words!(
            convert_dialog_title = "{ $count ->
                [1] Convert { $name } to JPEG
               *[other] Convert { $count } files to JPEG
            }",
            count = count,
            name = Name(first.to_owned()),
            note = "The title of the dialog asking a JPEG copy's quality. JPEG is the format's name, as written."
        ),
        words!(
            convert_dialog_accept = "Convert",
            note = "The dialog's button: makes the JPEG copy, or copies."
        ),
    )
    .intro(words!(
        convert_dialog_intro = "{ $count ->
            [1] A copy is made beside it; the file stays as it is. JPEG keeps no transparency, which is put on white, and only the first frame of an animation.
           *[other] A copy is made beside each file; the files stay as they are. JPEG keeps no transparency, which is put on white, and only the first frame of an animation.
        }",
        count = count,
        note = "Said before a JPEG copy is made: what the format cannot keep. JPEG is the format's name, as written."
    ))
    .field(
        Field::new(
            QUALITY,
            words!(
                convert_quality = "Quality",
                note = "A field of the dialog: three cards, Best, High and Medium."
            ),
            Kind::Row { choices: cards },
        )
        .value(quality.to_string()),
    )
}

/// A quality's card's title.
fn title_of(quality: u8) -> Words {
    match quality {
        95 => words!(
            convert_quality_best = "Best",
            note = "A card of the JPEG dialog: quality 95."
        ),
        90 => words!(
            convert_quality_high = "High",
            note = "A card of the JPEG dialog: quality 90."
        ),
        _ => words!(
            convert_quality_medium = "Medium",
            note = "A card of the JPEG dialog: quality 80."
        ),
    }
}

/// What a card says under its title.
fn detail_of(quality: u8) -> Words {
    match quality {
        95 => words!(
            convert_quality_best_detail = "Hardly told from the original; the largest file",
            note = "Under the Best card of the JPEG dialog."
        ),
        90 => words!(
            convert_quality_high_detail = "What a camera writes",
            note = "Under the High card of the JPEG dialog."
        ),
        _ => words!(
            convert_quality_medium_detail = "Smaller, for the web and messages",
            note = "Under the Medium card of the JPEG dialog."
        ),
    }
}
