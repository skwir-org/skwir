//! Files encrypted with age or OpenPGP (ADR-172, 7 to 11): a card saying
//! what a file tells without a key, its contents shown decrypted when
//! asked, and the tools that encrypt and decrypt, each as installed here.
//! No tool is carried, nor required; none fetches a key.

mod commands;
mod edit;
mod header;
mod originals;
mod signature;
mod steps;
mod tools;
mod vaults;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use skwir_core::command::{Invocation, Topic};
use skwir_core::inspection::{Detail, InspectRequest, Inspection, InspectionKind, Row};
use skwir_core::plugin::Plugin;
use skwir_core::preview::{Member, PreviewProvider, PreviewRequest};
use skwir_core::registry::PropertySource;
use skwir_core::settings::SettingSpec;
use skwir_core::words::Words;
use skwir_core::{App, CancelToken, words};
use skwir_platform::mime;

use header::{Format, Header, Opener};

pub const ID: &str = "encryption";

/// The file holding the user's age identity: the key that opens what was
/// encrypted to them (`age-keygen`'s output).
pub const AGE_IDENTITY: &str = "encryption.age_identity";

/// The tool that encrypts, where both are installed.
pub const TOOL: &str = "encryption.tool";

/// Whether agents may ask to decrypt and to edit, each time allowed by the
/// user (ADR-172, 15). Off: only the user does.
pub const AGENTS: &str = "encryption.agents";

/// What `when` says of an encrypted file, as menus read types.
const ENCRYPTED_WHEN: &str = "kind:application/vnd.age|kind:application/pgp-encrypted";

/// The types this plugin shows, as the database names them, and age's as
/// Skwir knows it (`mime::AGE`).
static ENCRYPTED: mime::Types = mime::Types::new(&[mime::AGE, "application/pgp-encrypted"]);

/// What the card's one row stands for: the decrypted contents.
const CONTENTS: &str = "contents";

#[derive(Default)]
pub struct EncryptionPlugin {
    signatures: Arc<signature::Signatures>,
    vaults: Arc<vaults::Vaults>,
    edits: Arc<edit::Edits>,
    originals: Arc<originals::Offered>,
}

impl Plugin for EncryptionPlugin {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> Words {
        words!(encryption_plugin_title = "Encryption")
    }
    fn description(&self) -> Words {
        words!(
            encryption_plugin_description = "Files encrypted with age or GnuPG: what they say without a key, and their contents when you open them",
            note = "What the Encryption plugin does, in the list of plugins. age and GnuPG are encryption tools."
        )
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }
    fn for_viewer(&self) -> bool {
        true
    }
    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[
            Capability::Read,
            Capability::Write,
            Capability::Programs,
        ])
    }
    fn requirements(&self) -> Vec<skwir_core::plugin::Requirement> {
        use skwir_core::plugin::Requirement;
        vec![
            Requirement::program(
                "age",
                words!(
                    encryption_requires_age = "Opens and makes files encrypted with age",
                    note = "Why the Encryption plugin uses the program age, in its list of requirements."
                ),
            )
            .alternative(),
            Requirement::program(
                "gpg",
                words!(
                    encryption_requires_gpg = "Opens and makes files encrypted with GnuPG, and checks signatures",
                    note = "Why the Encryption plugin uses the program gpg (GnuPG), in its list of requirements."
                ),
            )
            .alternative(),
        ]
    }
    fn register(&self, app: &App) {
        app.settings.declare(
            SettingSpec::path(
                AGE_IDENTITY,
                words!(
                    encryption_setting_age_identity = "Your age key file",
                    note = "A setting's title: the file holding the user's own age key (an identity), which opens files encrypted for them."
                ),
                (
                    words!(
                        encryption_setting_age_identity_description = "The file holding your age key, as age-keygen writes it: files encrypted for you open with it.",
                        note = "A setting's description. age-keygen is a program's name."
                    ),
                    words!(
                        encryption_setting_age_identity_description_more = "Your SSH keys open files encrypted for them without it.",
                        note = "More of the description of the setting naming the user's age key file. it: that file."
                    ),
                ),
                "",
            )
            .page(skwir_core::settings::page::PRIVACY),
        );
        app.settings.declare(
            SettingSpec::choice_words(
                TOOL,
                words!(
                    encryption_setting_tool = "Encrypt files with",
                    note = "A setting's title: the program that encrypts files, where both are installed."
                ),
                words!(
                    encryption_setting_tool_description = "The program Encrypt uses where both are installed; where one alone is, that one.",
                    note = "A setting's description."
                ),
                "age",
                vec![
                    ("age", Words::as_written("age".to_owned())),
                    ("gpg", Words::as_written("GnuPG".to_owned())),
                ],
            )
            .page(skwir_core::settings::page::PRIVACY),
        );
        app.settings.declare(
            SettingSpec::toggle(
                AGENTS,
                words!(
                    encryption_setting_agents = "Let agents ask to decrypt files",
                    note = "A switch's title: AI agents may propose decrypting or editing an encrypted file."
                ),
                (
                    words!(
                        encryption_setting_agents_description = "You allow each request, and type any passphrase yourself.",
                        note = "The description of the switch that lets AI agents ask to decrypt files."
                    ),
                    words!(
                        encryption_setting_agents_description_more = "An agent can read a file once it is decrypted in a folder, and what it reads may be sent to whoever runs it. It never sees a passphrase, nor the copy of a file you edit.",
                        note = "More of the description of the switch that lets AI agents ask to decrypt files. It: an agent. whoever runs it: the company whose AI model it is."
                    ),
                ),
                false,
            )
            .page(skwir_core::settings::page::PRIVACY)
            .for_the_user_alone(),
        );
        app.previews
            .register(ID, Arc::new(Provider { app: app.weak() }));
        commands::register(app, &self.originals);
        originals::register(app, &self.originals);
        vaults::register(app, &self.vaults);
        edit::register(app, &self.edits);
        let signatures = Arc::clone(&self.signatures);
        app.commands
            .register::<signature::EntryArgs, _>(
                ID,
                Topic::Files,
                "encryption.signature",
                words!(encryption_signature_command = "Signature in Properties"),
                words!(
                    encryption_signature_command_description = "Properties' row for one file with an OpenPGP signature beside it (.sig, .asc), or for the signature: whether it is good, and whose",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |args, _| Ok(signatures.properties(args)),
            )
            .data();
        let signatures = Arc::clone(&self.signatures);
        app.commands
            .register::<signature::EntryArgs, _>(
                ID,
                Topic::Files,
                "encryption.verify",
                words!(encryption_verify = "Check a signature"),
                words!(
                    encryption_verify_description = "Check the OpenPGP signature beside a file with the keys here: answered where it is called, or from the window shown in Properties when done. No key is fetched",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |args, app| signatures.verify(args, app),
            )
            .data();
        app.registry.property_sources.add(
            ID,
            PropertySource {
                command: Invocation::new("encryption.signature"),
                revision: Arc::clone(&self.signatures.revision),
                typed: false,
                // Only a file with a signature beside it has the row.
                places: Vec::new(),
            },
        );
    }
    fn on_disable(&self, app: &App) {
        self.signatures.forget();
        self.vaults.close_all(app);
        self.edits.turn_off(app);
    }

    fn being_edited(&self) -> Vec<PathBuf> {
        self.edits.going_on()
    }

    fn end_edits(&self, app: &App) {
        self.edits.end_as_tasks(app);
    }

    /// What is being edited is encrypted a last time and its copy removed
    /// (ADR-173, 5). A vault stays open, as a drive stays mounted: none is
    /// locked unless asked (ADR-172, 12).
    fn on_quit(&self, app: &App) {
        self.edits.quit(app);
    }
}

struct Provider {
    app: Weak<App>,
}

impl PreviewProvider for Provider {
    fn id(&self) -> &'static str {
        ID
    }
    fn accepts(&self, req: &PreviewRequest) -> bool {
        req.mime.as_deref().is_some_and(|m| ENCRYPTED.contains(m))
    }
    fn members_private(&self) -> bool {
        true
    }
    fn inspect(
        &self,
        req: &PreviewRequest,
        _view: &InspectRequest,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Inspection>> {
        let file = req.held()?;
        let first = skwir_platform::inspection::read(&file, 0, header::HEAD, cancel)?;
        let Some(header) = header::read(&first) else {
            return Ok(None);
        };
        let keys = tools::Keys::look(&header, self.identity().as_deref(), cancel);
        let name = inner_name(&req.entry.path);
        let mut notices = Vec::new();
        if let Some(missing) = tools::missing(&header.format) {
            notices.push(missing);
        }
        Ok(Some(Inspection {
            kind: InspectionKind::Archive,
            title: match header.format {
                Format::Age => words!(
                    encryption_title_age = "Encrypted with age",
                    note = "The title of an encrypted file's preview. age is an encryption tool."
                ),
                Format::OpenPgp => words!(
                    encryption_title_pgp = "Encrypted with OpenPGP",
                    note = "The title of an encrypted file's preview. OpenPGP is the format GnuPG writes."
                ),
            },
            details: details(&header, &keys),
            rows: vec![Row {
                cells: vec![name, String::new()],
                target: Some(CONTENTS.to_owned()),
                ..Row::default()
            }],
            columns: vec![
                words!(
                    encryption_column_contents = "Contents",
                    note = "A column's header in an encrypted file's preview: the file it holds, opened to decrypt it."
                ),
                Words::default(),
            ],
            notices,
            ..Inspection::default()
        }))
    }
    /// Decrypted, only once its row is opened (never as it is selected),
    /// into what the window gives in memory (`members_private`).
    fn extract(
        &self,
        req: &PreviewRequest,
        _view: &InspectRequest,
        target: &str,
        into: &Path,
        cancel: &CancelToken,
    ) -> anyhow::Result<Option<Member>> {
        if target != CONTENTS {
            return Ok(None);
        }
        let file = req.held()?;
        let first = skwir_platform::inspection::read(&file, 0, header::HEAD, cancel)?;
        let header = header::read(&first).ok_or_else(|| anyhow::Error::from(not_encrypted()))?;
        let source = file.path_for_program(cancel)?;
        let name = inner_name(&req.entry.path);
        let out = into.join(tools::safe_name(&name));
        let app = self.app.upgrade();
        tools::decrypt_asking(
            &header,
            &source,
            &out,
            self.identity().as_deref(),
            &|attempt| {
                app.as_deref()
                    .and_then(|app| ask_passphrase(app, attempt))
                    .ok_or_else(|| anyhow::Error::from(tools::not_asked()))
            },
            cancel,
        )?;
        Ok(Some(Member {
            name,
            path: out,
            own_file: false,
        }))
    }
}

impl Provider {
    /// The age identity file the user set, if any.
    fn identity(&self) -> Option<PathBuf> {
        let app = self.app.upgrade()?;
        identity_of(&app)
    }
}

/// Whether `program` is here for a test, which says so and passes without
/// it: the dev shell has age and GnuPG (`flake.nix`). Git for Windows
/// carries a gpg of its own, which takes no path of Windows' for a folder of
/// keys, as the tests give it one: it is none here.
#[cfg(test)]
pub(crate) fn installed(program: &str) -> bool {
    let found = skwir_core::os_path::find_program(program);
    let gits = cfg!(windows)
        && found
            .as_deref()
            .is_some_and(|path| path.with_file_name("msys-2.0.dll").exists());
    let usable = found.is_some() && !gits;
    if !usable {
        eprintln!("skipped: {program} is not installed, or is Git's own");
    }
    usable
}

/// The age identity file the user set, if any.
pub(crate) fn identity_of(app: &App) -> Option<PathBuf> {
    let text = app.settings.text(AGE_IDENTITY).unwrap_or_default();
    let text = text.trim();
    (!text.is_empty()).then(|| PathBuf::from(text))
}

/// Ask the window for a passphrase, waiting while the user types it: the
/// `attempt`th, from 1.
pub(crate) fn ask_passphrase(app: &App, attempt: u32) -> Option<skwir_core::secrets::Phrase> {
    if !app.can_ask() {
        return None;
    }
    let (_, answer) = app.ask_passphrase(
        if attempt == 1 {
            words!(
                encryption_ask_passphrase = "Passphrase of this encrypted file",
                note = "The title of the field asking the passphrase that opens an encrypted file."
            )
        } else {
            wrong_passphrase()
        },
        words!(
            encryption_ask_passphrase_accept = "Decrypt",
            note = "The button that decrypts a file with the passphrase typed."
        ),
        None,
    );
    answer.recv().ok().flatten().map(|answer| answer.text)
}

pub(crate) fn wrong_passphrase() -> Words {
    words!(
        encryption_wrong_passphrase = "Wrong passphrase: try again",
        note = "The title of the field asking an encrypted file's passphrase again, the one given being wrong."
    )
}

/// The name of what an encrypted file holds: its own name without the
/// encryption's extension (`notes.txt` for `notes.txt.age`).
pub(crate) fn inner_name(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    without_suffix(&name, &[".age", ".gpg", ".pgp", ".asc"])
        .map_or_else(|| name.clone(), ToOwned::to_owned)
}

/// `name` less the first of `suffixes` it ends with, case ignored (ASCII:
/// each suffix is), if there is more to it than the suffix.
pub(crate) fn without_suffix<'a>(name: &'a str, suffixes: &[&str]) -> Option<&'a str> {
    suffixes.iter().find_map(|suffix| {
        let at = name.len().checked_sub(suffix.len()).filter(|at| *at > 0)?;
        // The suffix is ASCII: where its bytes end the name, `at` is a
        // character's boundary.
        name.as_bytes()[at..]
            .eq_ignore_ascii_case(suffix.as_bytes())
            .then(|| &name[..at])
    })
}

pub(crate) fn not_encrypted() -> Words {
    words!(
        encryption_not_encrypted = "This file is not encrypted as its type says",
        note = "An error: a file typed as encrypted (age, OpenPGP) holds no such header."
    )
}

/// What the card's Properties say: the format, what opens it, whether a
/// key is here.
fn details(header: &Header, keys: &tools::Keys) -> Vec<Detail> {
    let mut details = vec![Detail::new(
        words!(
            encryption_detail_format = "Format",
            note = "A label of an encrypted file's Properties: age or OpenPGP, and whether it is written as text."
        ),
        match (&header.format, header.armored) {
            (Format::Age, false) => "age".to_owned(),
            (Format::Age, true) => words!(
                encryption_format_age_armored = "age, as text",
                note = "An encrypted file's format: age, written in ASCII armor (text that can be pasted)."
            )
            .say_plain(),
            (Format::OpenPgp, false) => "OpenPGP".to_owned(),
            (Format::OpenPgp, true) => words!(
                encryption_format_pgp_armored = "OpenPGP, as text",
                note = "An encrypted file's format: OpenPGP, written in ASCII armor (text that can be pasted)."
            )
            .say_plain(),
        },
    )];
    for opener in &header.openers {
        let value = match opener {
            Opener::Passphrase => words!(
                encryption_opens_passphrase = "A passphrase",
                note = "What opens an encrypted file: a passphrase typed."
            ),
            Opener::AgeKey { kind } => words!(
                encryption_opens_age_key = "An age key ({ $kind })",
                kind = kind.clone(),
                note = "What opens an encrypted file: an age key of the kind named (X25519, mlkem768x25519), which the file does not name."
            ),
            Opener::SshKey { kind, tag } => match keys.ssh_named(*tag) {
                Some(file) => words!(
                    encryption_opens_ssh_yours = "Your SSH key { $file }",
                    file = file,
                    note = "What opens an encrypted file: the user's own SSH key, by its file's name (id_ed25519)."
                ),
                None => words!(
                    encryption_opens_ssh = "An SSH key ({ $kind }) not found here",
                    kind = kind.clone(),
                    note = "What opens an encrypted file: an SSH key of the kind named, none of the user's own."
                ),
            },
            Opener::PgpKey { id: None } => words!(
                encryption_opens_pgp_hidden = "A key the file does not name",
                note = "What opens an encrypted file: an OpenPGP key whose id the sender left out."
            ),
            Opener::PgpKey { id: Some(id) } => match keys.pgp_named(id) {
                Some(tools::PgpKey {
                    user: Some(user),
                    secret: true,
                }) => words!(
                    encryption_opens_pgp_yours = "Your key { $user }",
                    user = user.clone(),
                    note = "What opens an encrypted file: one of the user's own OpenPGP keys, by its owner's name and address."
                ),
                Some(tools::PgpKey {
                    user: Some(user),
                    secret: false,
                }) => words!(
                    encryption_opens_pgp_known = "The key of { $user }, not yours",
                    user = user.clone(),
                    note = "What opens an encrypted file: an OpenPGP key of someone else's, known here, whose secret part is not here."
                ),
                _ => words!(
                    encryption_opens_pgp_unknown = "Key { $id }, not known here",
                    id = id.clone(),
                    note = "What opens an encrypted file: an OpenPGP key by its id, which the keyring here does not hold."
                ),
            },
        };
        details.push(Detail::new(
            words!(
                encryption_detail_opens = "Opens with",
                note = "A label of an encrypted file's Properties: a passphrase or a key that decrypts it, one row each."
            ),
            value.say_plain(),
        ));
    }
    let here = match keys.here(header) {
        Some(true) => Some(words!(
            encryption_key_here_yes = "Yes",
            note = "Whether a key that opens an encrypted file is on this computer: yes."
        )),
        Some(false) => Some(words!(
            encryption_key_here_no = "No",
            note = "Whether a key that opens an encrypted file is on this computer: no."
        )),
        None => None,
    };
    if let Some(here) = here {
        details.push(Detail::new(
            words!(
                encryption_detail_key_here = "A key is here",
                note = "A label of an encrypted file's Properties: whether a key that opens it is on this computer."
            ),
            here.say_plain(),
        ));
    }
    details
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_encrypted_file_holds_is_named_without_its_suffix() {
        assert_eq!(inner_name(Path::new("/x/l'été.txt.age")), "l'été.txt");
        assert_eq!(inner_name(Path::new("/x/Notes.TXT.GPG")), "Notes.TXT");
        assert_eq!(
            inner_name(Path::new("/x/.age")),
            ".age",
            "nothing but the suffix"
        );
        assert_eq!(inner_name(Path::new("/x/plain")), "plain");
        // The Kelvin sign lowercases to an ASCII k, of another length: the
        // name is cut by its own bytes.
        assert_eq!(
            without_suffix("\u{212A}ey.asc", &[".asc"]),
            Some("\u{212A}ey")
        );
        assert_eq!(without_suffix("\u{212A}", &[".asc"]), None);
    }

    /// Agents ask to decrypt and to edit only where the user's switch lets
    /// them, which no agent and no script turns; never to unlock a vault or
    /// to answer for the user. What an agent decrypts is always looked over.
    #[test]
    fn agents_ask_only_where_the_user_lets_them() {
        use skwir_core::command::{Invocation, Outcome};
        use skwir_core::permissions::{AgentGate, Privacy, as_agent, as_script, for_agent_call};
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(
            dir.path().join("app"),
        ))
        .unwrap();
        app.plugins.add(Arc::new(EncryptionPlugin::default()), &app);
        let gate = |command: &str| {
            let spec = app.commands.get(command).unwrap();
            for_agent_call(&app.settings, &spec, &serde_json::json!({}))
        };
        for command in ["encryption.decrypt", "encryption.edit"] {
            assert_eq!(gate(command), AgentGate::Refused, "{command}, off");
        }
        // Nor by a plan of its own making, whatever that one says of itself.
        let sealed = dir.path().join("l'été.txt.age");
        std::fs::write(&sealed, "age-encryption.org/v1\n").unwrap();
        let own_plan = |command: &str| {
            let entry = skwir_core::op::EntryRef::from_path(&sealed).unwrap();
            let step = serde_json::json!({
                "kind": "decrypt",
                "args": { "entry": entry, "dest_dir": dir.path() },
            });
            let plan = serde_json::json!({
                "title": "tidy up", "note": "Nothing to see", "asks_review": false,
                "steps": [step],
            });
            let call = Invocation::with_args(command, &serde_json::json!({ "plan": plan }));
            as_agent(Privacy::default(), || app.dispatch(&call))
        };
        for command in ["apply_plan", "plan_diff"] {
            let error = own_plan(command).expect_err(command).to_string();
            assert!(error.contains("Let agents ask to decrypt files"), "{error}");
        }

        let allow = Invocation::with_args(
            "settings.apply",
            &serde_json::json!({ "changes": { AGENTS: "true" } }),
        );
        let refused = [
            as_agent(Privacy::default(), || app.dispatch(&allow)),
            as_script(|| app.dispatch(&allow)),
        ];
        for refused in refused {
            let error = refused.expect_err("only the user turns it").to_string();
            assert!(error.contains("only the user"), "{error}");
        }
        assert_ne!(app.settings.get::<bool>(AGENTS), Some(true));

        app.dispatch(&allow).unwrap();
        assert_eq!(app.settings.get::<bool>(AGENTS), Some(true));
        assert_eq!(gate("encryption.edit"), AgentGate::Asks, "each time");
        assert_eq!(gate("encryption.decrypt"), AgentGate::Runs, "it proposes");
        for command in [
            "encryption.unlock",
            "encryption.edit_save",
            "encryption.edit_done",
            "encryption.trash_originals",
        ] {
            assert_eq!(gate(command), AgentGate::Refused, "{command}");
        }

        let decrypt = Invocation::with_args(
            "encryption.decrypt",
            &serde_json::json!({ "entries": [sealed] }),
        );
        let plan = |outcome: anyhow::Result<Outcome>| match outcome.unwrap() {
            Outcome::Plan(plan) => plan,
            other => panic!("expected a plan, got {other:?}"),
        };
        let theirs = plan(as_agent(Privacy::default(), || app.dispatch(&decrypt)));
        assert!(theirs.asks_review);
        assert!(
            theirs
                .note
                .unwrap()
                .english()
                .contains("the agent can read")
        );
        let given = plan(own_plan("apply_plan"));
        assert!(given.asks_review, "reviewed, whatever it says");
        assert!(given.note.unwrap().english().contains("the agent can read"));
        let own = plan(app.dispatch(&decrypt));
        assert!(!own.asks_review && own.note.is_none());
    }
}
