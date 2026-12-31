//! What a Mac's Finder calls its seven tags, in its language: "Rouge" where
//! it speaks French, or what its user named it. They are the tags it offers
//! in every file's menu, and what is written in a file is their name: a
//! file given "Red" there has another tag than the Finder's "Rouge".
//!
//! `AppKit` says them as the labels a file may have, by their number, which
//! is the digit a Finder tag's color is written by. Compiled only.

/// The names of the Finder's tags, by the digit their color is written by:
/// the digit 1's first (gray, green, purple, blue, yellow, red, orange).
/// `None` off a Mac, or where the system does not name each. Asks the
/// system: once, as a program starts.
pub fn names() -> Option<[String; 7]> {
    #[cfg(target_os = "macos")]
    return objc2::rc::autoreleasepool(|_| {
        let labels = objc2_app_kit::NSWorkspace::sharedWorkspace().fileLabels();
        of_labels(labels.iter().map(|label| label.to_string()).collect())
    });
    // There is no Finder.
    #[cfg(not(target_os = "macos"))]
    None
}

/// The seven among a Mac's file labels, whose first is no label ("None"):
/// all of them, each named and told apart, or none.
#[cfg(any(target_os = "macos", test))]
fn of_labels(labels: Vec<String>) -> Option<[String; 7]> {
    let named: Vec<String> = labels
        .into_iter()
        .skip(1)
        .map(|label| label.trim().to_owned())
        .filter(|label| !label.is_empty())
        .collect();
    let apart: std::collections::HashSet<String> =
        named.iter().map(|name| name.to_lowercase()).collect();
    let named: [String; 7] = named.try_into().ok()?;
    (apart.len() == named.len()).then_some(named)
}

#[cfg(test)]
mod tests {
    use super::of_labels;

    /// Seven names after the one of no label, or none: English is then
    /// written, as anywhere else.
    #[test]
    fn the_seven_are_named_or_none_is() {
        let labels = |names: &[&str]| of_labels(names.iter().map(|n| (*n).to_owned()).collect());
        let french = [
            "Aucune", "Gris", "Vert", "Violet", "Bleu", "Jaune", "Rouge", "Orange",
        ];
        let named = labels(&french).expect("seven");
        assert_eq!(named[5], "Rouge", "the digit 6 is red's");
        assert_eq!(labels(&french[..7]), None, "one is missing");
        assert_eq!(labels(&[]), None);
        let mut one = french;
        one[3] = " ";
        assert_eq!(labels(&one), None, "one has no name");
        one[3] = "vert";
        assert_eq!(labels(&one), None, "two are one tag");
    }
}
