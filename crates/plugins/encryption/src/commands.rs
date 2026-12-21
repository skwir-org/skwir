//! Encrypt and Decrypt Here as commands and menu items (ADR-172, 8, 15):
//! encrypting is a plan an agent may propose; decrypting is the user's
//! own, unless they let agents ask for it (`AGENTS`).

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context as _;
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::op::{self, Operation, Plan};
use skwir_core::os_path::PathArg;
use skwir_core::registry::{MenuItem, Submenu};
use skwir_core::words::Name;
use skwir_core::workspace::PaneId;
use skwir_core::{App, words};

use crate::originals::Offered;
use crate::steps::{Decrypt, Encrypt, Unmake};
use crate::tools::{Lock, Tool};
use crate::{ENCRYPTED, ENCRYPTED_WHEN, ID, TOOL};

/// `encryption.encrypt`.
#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct EncryptArgs {
    /// The files, by absolute path; the pane's selection when omitted.
    #[serde(default)]
    entries: Vec<op::EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
    /// With a passphrase asked in the window when the plan runs.
    #[serde(default)]
    passphrase: bool,
    /// For the user: their age identity, or their own OpenPGP key.
    #[serde(default)]
    me: bool,
    /// For these recipients: age recipients (`age1…`, an SSH public key)
    /// or OpenPGP keys of the keyring here (id, fingerprint, address).
    #[serde(default)]
    to: Vec<String>,
    /// `age` or `gpg`; the setting's where both are installed when
    /// omitted.
    #[serde(default)]
    tool: Option<Tool>,
    /// The folder to write into, an absolute path; each file's own when
    /// omitted.
    #[serde(default)]
    dest: Option<PathArg>,
}

/// `encryption.decrypt`.
#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
struct DecryptArgs {
    /// The encrypted files, by absolute path; the pane's selection when
    /// omitted.
    #[serde(default)]
    entries: Vec<op::EntryArg>,
    #[serde(default)]
    pane: Option<PaneId>,
    /// The folder to write into, an absolute path; each file's own when
    /// omitted.
    #[serde(default)]
    dest: Option<PathArg>,
}

fn identity(app: &App) -> Option<PathBuf> {
    crate::identity_of(app)
}

/// The tool asked, else the setting's where it is installed, else the
/// other one installed: for `lock`, the one that can (age encrypts for the
/// user only with an identity set).
fn tool_for(app: &App, asked: Option<Tool>, lock: &Lock) -> anyhow::Result<Tool> {
    if let Some(tool) = asked {
        return Ok(tool);
    }
    let installed = |tool: Tool| skwir_core::os_path::find_program(tool.program()).is_some();
    let chosen = match app.settings.text(TOOL).as_deref() {
        Some("gpg") => Tool::Gpg,
        _ => Tool::Age,
    };
    let other = match chosen {
        Tool::Age => Tool::Gpg,
        Tool::Gpg => Tool::Age,
    };
    let can = |tool: Tool| match (tool, lock) {
        (Tool::Age, Lock::Me) => identity(app).is_some_and(|p| p.is_file()),
        _ => true,
    };
    [chosen, other]
        .into_iter()
        .find(|tool| installed(*tool) && can(*tool))
        .or_else(|| [chosen, other].into_iter().find(|tool| installed(*tool)))
        .with_context(|| {
            words!(
                encryption_no_tool = "Neither age nor GnuPG is installed",
                note = "An error encrypting a file: no program that encrypts is installed. age and GnuPG are programs' names."
            )
        })
}

fn dest_of(dest: Option<PathArg>) -> anyhow::Result<Option<PathBuf>> {
    dest.map(|d| -> anyhow::Result<PathBuf> {
        let d = d.into_inner();
        skwir_core::os_path::absolute(&d)?;
        Ok(d)
    })
    .transpose()
}

fn folder_of(entry: &op::EntryRef, dest: Option<&PathBuf>) -> anyhow::Result<PathBuf> {
    match dest {
        Some(dest) => Ok(dest.clone()),
        None => Ok(entry
            .path
            .parent()
            .with_context(|| {
                words!(
                    encryption_in_a_folder = "a file is in a folder",
                    note = "An error an agent or a script reads: the file named has no folder (a root)."
                )
            })?
            .to_path_buf()),
    }
}

fn encrypt(args: EncryptArgs, app: &App, offered: &Offered) -> anyhow::Result<Outcome> {
    let lock = match (args.passphrase, args.me, args.to.is_empty()) {
        (true, false, true) => Lock::Passphrase,
        (false, true, true) => Lock::Me,
        (false, false, false) => Lock::To(args.to),
        _ => anyhow::bail!(words!(
            encryption_one_lock = "say one of `passphrase`, `me` or `to`",
            note = "An error an agent or a script reads: who opens the file encrypted is said by one argument, as written."
        )),
    };
    let tool = tool_for(app, args.tool, &lock)?;
    let dest = dest_of(args.dest)?;
    let identity = identity(app);
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    let targets = app.targets_typed(args.pane, args.entries)?;
    let originals = offered.of_plan(targets.len());
    for (entry, typed) in targets {
        anyhow::ensure!(
            typed.file().is_some(),
            words!(
                encryption_only_files = "{ $name } is not a file: only files are encrypted yet",
                name = Name::of(&entry.path),
                note = "An error: a folder (or a device) was asked to be encrypted."
            )
        );
        let dest_dir = folder_of(&entry, dest.as_ref())?;
        steps.push(Box::new(Encrypt {
            entry,
            dest_dir,
            tool,
            lock: lock.clone(),
            identity: identity.clone(),
            name: None,
            originals: originals.clone(),
        }));
    }
    let title = words!(
        encryption_encrypt_plan = "{ $count ->
            [1] encrypt a file
           *[other] encrypt { $count } files
        }",
        count = steps.len(),
        note = "A plan's title, in its review, Activity and the History. Begins in lower case: said inside other words too (undo encrypt 3 files)."
    );
    Ok(Outcome::Plan(Plan::with_steps(title, steps)))
}

fn decrypt(args: DecryptArgs, app: &App) -> anyhow::Result<Outcome> {
    let dest = dest_of(args.dest)?;
    let identity = identity(app);
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    for (entry, typed) in app.targets_typed(args.pane, args.entries)? {
        let encrypted = typed.file().is_some_and(|name| {
            skwir_platform::mime::by_names([name])
                .into_iter()
                .flatten()
                .any(|m| ENCRYPTED.contains(m.as_str()))
        });
        anyhow::ensure!(
            encrypted,
            words!(
                encryption_not_encrypted_file =
                    "{ $name } is not a file encrypted with age or OpenPGP",
                name = Name::of(&entry.path),
                note = "An error: a file that is not encrypted was asked to be decrypted."
            )
        );
        let dest_dir = folder_of(&entry, dest.as_ref())?;
        steps.push(Box::new(Decrypt {
            entry,
            dest_dir,
            identity: identity.clone(),
            name: None,
        }));
    }
    let count = steps.len();
    let title = words!(
        encryption_decrypt_plan = "{ $count ->
            [1] decrypt a file
           *[other] decrypt { $count } files
        }",
        count = count,
        note = "A plan's title, in its review, Activity and the History. Begins in lower case: said inside other words too (undo decrypt 3 files)."
    );
    let plan = Plan::with_steps(title, steps);
    // An agent's is always looked over, saying what allowing it means.
    if skwir_core::permissions::agent_call().is_none() {
        return Ok(Outcome::Plan(plan));
    }
    Ok(Outcome::Plan(
        plan.with_note(agent_note(count)).asking_review(),
    ))
}

/// What allowing an agent to decrypt `count` files means.
fn agent_note(count: usize) -> skwir_core::words::Words {
    words!(
        encryption_decrypt_agent = "{ $count ->
            [one] Once it is decrypted, the agent can read this file, and send what it reads to whoever runs it.
           *[other] Once they are decrypted, the agent can read these files, and send what it reads to whoever runs it.
        }",
        count = count,
        note = "In the review of a plan an AI agent proposes, under its title: decrypting files. whoever runs it: the company whose AI model it is."
    )
}

fn encrypt_submenu() -> Submenu {
    Submenu::new(
        "encryption.encrypt",
        words!(
            encryption_encrypt_menu = "Encrypt",
            note = "A submenu of a file's menu: ways of making an encrypted copy of it."
        ),
    )
}

pub fn register(app: &App, originals: &Arc<Offered>) {
    let originals = Arc::clone(originals);
    app.ops.register::<Encrypt>(ID);
    app.ops.register::<Decrypt>(ID);
    app.ops.for_agents_where(
        <Decrypt as op::Kind>::KIND,
        op::AgentsWhere {
            setting: crate::AGENTS,
            note: agent_note,
        },
    );
    app.ops.register::<Unmake>(ID);
    app.commands
        .register::<EncryptArgs, _>(
            ID,
            Topic::Files,
            "encryption.encrypt",
            words!(encryption_encrypt_command = "Encrypt"),
            words!(
                encryption_encrypt_command_description = "Make an encrypted copy of each file of the selection, or the entries given, beside it or in `dest`, with age or GnuPG: for a passphrase asked in the window (`passphrase`), for the user (`me`), or for recipients (`to`) (plan)",
                note = "Read by agents and in F1's list of actions; `dest`, `passphrase`, `me` and `to` are the command's arguments, as written."
            ),
            move |args, app| encrypt(args, app, &originals),
        )
        .plans();
    let decrypts = app.commands
        .register::<DecryptArgs, _>(
            ID,
            Topic::Files,
            "encryption.decrypt",
            words!(encryption_decrypt_command = "Decrypt here"),
            words!(
                encryption_decrypt_command_description = "Decrypt each file of the selection encrypted with age or OpenPGP, beside it or in `dest`, with the keys here or a passphrase asked in the window (plan). An agent asks for it only where Settings lets agents",
                note = "Read by agents and in F1's list of actions; `dest` is the command's argument, as written."
            ),
            decrypt,
        );
    decrypts.for_agents_where(crate::AGENTS);
    decrypts.plans();
    app.registry.menus.add(
        ID,
        MenuItem::new(
            "context",
            words!(
                encryption_with_passphrase = "With a Passphrase…",
                note = "An item of the Encrypt submenu: an encrypted copy that opens with a passphrase, asked next."
            ),
            "lock",
            330,
            Invocation::new("encryption.encrypt").with("passphrase", true),
        )
        .when("selection file !place")
        .submenu(encrypt_submenu()),
    );
    app.registry.menus.add(
        ID,
        MenuItem::new(
            "context",
            words!(
                encryption_for_me = "For Me",
                note = "An item of the Encrypt submenu: an encrypted copy that only the user's own key opens."
            ),
            "lock",
            331,
            Invocation::new("encryption.encrypt").with("me", true),
        )
        .when("selection file !place")
        .submenu(encrypt_submenu()),
    );
    app.registry.menus.add(
        ID,
        MenuItem::new(
            "context",
            words!(
                encryption_decrypt_here = "Decrypt Here",
                note = "A menu item of an encrypted file: its contents made a file beside it."
            ),
            "lock",
            312,
            Invocation::new("encryption.decrypt"),
        )
        .when(&format!("selection {ENCRYPTED_WHEN} !place")),
    );
}
