//! What the command and types fields of a custom action take (ADR-137):
//! listed by their `?` and F1, offered as they are typed.

use skwir_core::reference::{Group, Item, Reference};
use skwir_core::words;
use skwir_platform::mime::Kind;

/// The command line's grammar: the codes that name the files, how to
/// write what a shell would read, and whole examples.
pub fn line() -> Reference {
    Reference::new(words!(
        custom_actions_line_reference = "Command",
        note = "The heading of what a custom action's command line takes, listed by its ? button."
    ))
    .starts(&["%"])
    .escapes(&["%%"])
    .group(
        Group::new(words!(
            custom_actions_line_files = "The chosen files",
            note = "A heading of what a custom action's command takes: the codes that stand for the files chosen."
        ))
        .item(Item::new(
            "%F",
            words!(custom_actions_line_many = "Every chosen path, in one run"),
        ))
        .item(Item::new(
            "%f",
            words!(
                custom_actions_line_one = "One path: the command runs once for each",
                note = "What %f stands for in a custom action's command."
            ),
        ))
        .item(Item::new(
            "%U",
            words!(
                custom_actions_line_many_uris = "Every chosen file as an address (file://…), in one run",
                note = "What %U stands for in a custom action's command; file://… is written as is."
            ),
        ))
        .item(Item::new(
            "%u",
            words!(
                custom_actions_line_one_uri = "One address: the command runs once for each",
                note = "What %u stands for in a custom action's command."
            ),
        ))
        .note(words!(
            custom_actions_line_files_note = "One of them at most, outside quotes. A command for files names them: nothing is added where it does not. On a folder's background, %f is the folder.",
            note = "Under the codes of a custom action's command. %f is a code, kept as written."
        )),
    )
    .group(
        Group::new(words!(
            custom_actions_line_writing = "Writing",
            note = "A heading of what a custom action's command takes: how its words are written."
        ))
        .item(Item::new(
            "%%",
            words!(custom_actions_line_percent = "A percent sign"),
        ))
        .item(
            Item::new(
                "\"…\"",
                words!(
                    custom_actions_line_quoted = "One argument, spaces and all; inside, \\ keeps \", `, $ and \\ as they are",
                    note = "What double quotes do in a custom action's command; the signs are kept as written."
                ),
            )
            .read_only(),
        )
        .item(
            Item::new(
                "'…'",
                words!(
                    custom_actions_line_single = "One argument, every character as it is",
                    note = "What single quotes do in a custom action's command."
                ),
            )
            .read_only(),
        )
        .note(words!(
            custom_actions_line_shell = "No shell reads the command: | > < ; & $ * ? ~ # ( ) and ` are refused outside quotes. To run a shell, write sh -c \"…\" sh %F.",
            note = "Under how a custom action's command is written; the signs and sh -c \"…\" sh %F are kept as written."
        )),
    )
    .group(
        Group::new(words!(
            custom_actions_line_examples = "Examples",
            note = "A heading of whole commands given as examples; choosing one writes it in the field."
        ))
        .item(
            Item::new(
                "code %F",
                words!(custom_actions_line_example_editor = "Open what is chosen in one editor window"),
            )
            .whole_in("line"),
        )
        .item(
            Item::new(
                "meld %F",
                words!(custom_actions_line_example_compare = "Compare the chosen files"),
            )
            .whole_in("line"),
        )
        .item(
            Item::new(
                "sh -c \"sha256sum \\\"\\$@\\\" > sums.txt\" sh %F",
                words!(
                    custom_actions_line_example_shell = "Run a shell: what it reads in quotes, the paths after sh",
                    note = "An example's meaning: a shell command whose words are quoted, given the paths."
                ),
            )
            .whole_in("line"),
        ),
    )
}

/// The types an action is for: kinds, types and extensions, written after
/// commas; `known`, the types the desktop knows, offered as they are
/// typed.
pub fn types(known: &[String]) -> Reference {
    let mut kinds = Group::new(words!(
        custom_actions_types_kinds = "Kinds",
        note = "A heading of what a custom action's types take: kinds of files, as the search's kind: has them."
    ))
    .note(words!(
        custom_actions_types_note = "After commas, any of them will do; every chosen file is one of them.",
        note = "Under the kinds a custom action's types take."
    ));
    for kind in Kind::ALL {
        kinds = kinds.item(Item::new(kind.name(), kind.words()));
    }
    let mut desktop = Group::new(words!(
        custom_actions_types_known = "Types the desktop knows",
        note = "A heading of the MIME types offered as a custom action's types are typed."
    ))
    .offered_only();
    // What the examples list already is offered once.
    for name in known
        .iter()
        .filter(|name| !["image/*", "application/pdf"].contains(&name.as_str()))
    {
        desktop = desktop.item(Item::new(
            name.clone(),
            skwir_core::words::Words::as_written(String::new()),
        ));
    }
    Reference::new(words!(
        custom_actions_types_reference = "Types",
        note = "The heading of what a custom action's types take, listed by its ? button."
    ))
    .separated(&[","])
    .group(kinds)
    .group(
        Group::new(words!(
            custom_actions_types_types = "Types and extensions",
            note = "A heading of what a custom action's types take: MIME types and extensions."
        ))
        .item(Item::new(
            "image/*",
            words!(custom_actions_types_any = "Any type of pictures: the part before / alone"),
        ))
        .item(Item::new(
            "application/pdf",
            words!(
                custom_actions_types_one = "One type, and those it covers (text/plain covers code)"
            ),
        ))
        .item(
            Item::new(
                ".gpx",
                words!(
                    custom_actions_types_extension = "A name's last extension, whatever its type"
                ),
            )
            .read_only(),
        ),
    )
    .group(desktop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_types_field_offers_kinds_and_known_types_after_commas() {
        let known = ["image/png".to_owned(), "application/pdf".to_owned()];
        let types = types(&known);
        let offered = |text: &str| {
            types
                .offered(text, text.len())
                .map(|o| {
                    o.items
                        .iter()
                        .map(|&(g, i)| types.item(g, i).unwrap().written.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        assert_eq!(offered("im"), ["image", "image/*", "image/png"]);
        assert_eq!(offered("video, appl"), ["application/pdf"]);
        assert!(offered("image, ").is_empty());
        // The command offers its codes after a %.
        let line = line();
        let codes = line.offered("code %", 6).unwrap();
        assert_eq!(codes.items.len(), 5, "%F %f %U %u and %%");
    }
}
