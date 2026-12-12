//! `skwir mcp` and `skwir cmd` (ADR-043): the command line's ways to the
//! running window. Both run before anything logs: `skwir mcp` speaks the
//! protocol on its standard output, and `skwir cmd` prints JSON there.

use std::ffi::OsString;

use serde_json::{Map, Value};
use skwir_core::App;
use skwir_core::app::AppConfig;
use skwir_core::command::Invocation;
use skwir_plugin_control::{Answer, PlanMode, channel, client};

const USAGE: &str = "usage: skwir cmd [--apply] <command> [<arguments, a JSON object>]";

const HELP: &str = "\
skwir, a file manager

usage: skwir [<folder>]        open a window on the folder (the last one, or home),
                               in the skwir already running if one is
       skwir --new-instance [<folder>]
                               the same, in a skwir of its own
       skwir cmd [--apply] <command> [<arguments, a JSON object>]
                               run a command in the open window, print its result
       skwir mcp               serve an agent's MCP to the open window
       skwir index             read the indexed folders without a window, while
                               the session is idle (what Settings › Index's
                               \"Also while Skwir is closed\" runs)
       skwir view [<file>…]    a file's preview in a window of its own (skw for short)
       skwir --version         say which version this is

Agents and scripts reach the window once Settings › Plugins › Agents and
scripts is on. The palette (Ctrl+Shift+P) lists every command.";

/// Run the command line's subcommand, if `args` (after the program's name)
/// name one: its exit code. `None`: the window opens as before.
pub fn run(args: &[OsString]) -> Option<i32> {
    match args.first()?.to_str()? {
        "mcp" => Some(mcp()),
        "cmd" => Some(cmd(&args[1..])),
        "index" => Some(index()),
        "--version" | "-V" => {
            println!("skwir {}", env!("SKWIR_BUILD"));
            Some(0)
        }
        "--help" | "-h" => {
            println!("{HELP}");
            Some(0)
        }
        _ => None,
    }
}

/// `skwir mcp`: what an agent's configuration starts. It carries the
/// agent's standard input and output to the window's channel, and with no
/// window listening says so and starts nothing.
fn mcp() -> i32 {
    let Some(address) = channel::address() else {
        eprintln!("skwir: no channel for agents on this system");
        return 1;
    };
    match client::bridge(&address) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("skwir: {error:#}");
            1
        }
    }
}

/// `skwir cmd [--apply] <command> [<arguments>]`: one command, in the
/// window when it listens, else in a skwir of its own without a window. Its
/// result as JSON on standard output; a plan printed, or applied with
/// `--apply`. Exit code 0, 1 when the command failed, 2 for a wrong usage.
fn cmd(args: &[OsString]) -> i32 {
    let apply = args.iter().any(|arg| arg == "--apply");
    let rest: Vec<&OsString> = args.iter().filter(|arg| *arg != "--apply").collect();
    let (Some(name), true) = (rest.first(), rest.len() <= 2) else {
        eprintln!("{USAGE}");
        return 2;
    };
    let name = name.to_string_lossy().into_owned();
    let mut arguments = Map::new();
    if let Some(text) = rest.get(1) {
        let Ok(Value::Object(given)) = serde_json::from_str::<Value>(&text.to_string_lossy())
        else {
            eprintln!("skwir: the arguments are a JSON object\n{USAGE}");
            return 2;
        };
        arguments = given;
    }
    let mode = if apply {
        PlanMode::Apply
    } else {
        PlanMode::Print
    };
    let in_window =
        channel::address().map(|address| client::call(&address, &name, arguments.clone(), mode));
    let answer = match in_window {
        Some(Ok(answer)) => Ok(answer),
        Some(Err(error)) if !client::not_listening(&error) => Err(error),
        _ => without_window(&name, arguments, mode),
    };
    // A command refused says why on standard error, whether the window or
    // a skwir of its own refused it.
    let answer = answer.and_then(|answer| match &answer.value {
        Value::Object(object) if answer.failed && object.len() == 1 => match object.get("error") {
            Some(Value::String(error)) => Err(anyhow::anyhow!("{error}")),
            _ => Ok(answer),
        },
        _ => Ok(answer),
    });
    match answer {
        Ok(answer) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&answer.value).unwrap_or_default()
            );
            i32::from(answer.failed)
        }
        Err(error) => {
            eprintln!("skwir: {error:#}");
            1
        }
    }
}

/// `skwir index` (ADR-089, 4): what the service manager's entry runs, a
/// skwir without a window that reads the indexed folders while the session
/// says it is idle, ends when a window takes the harvest over, and prints
/// what it did as JSON. Nothing where the index plugin is off.
fn index() -> i32 {
    let app = match App::new(AppConfig::default()) {
        Ok(app) => app,
        Err(error) => {
            eprintln!("skwir: {error:#}");
            return 1;
        }
    };
    let indexing = std::sync::Arc::new(skwir_plugin_index::IndexPlugin::default());
    // What a later version added is on or off as in the window (ADR-153).
    app.plugins
        .take_stock_apart(&app, env!("CARGO_PKG_VERSION"));
    for plugin in crate::at_start(&app, crate::Told::StandardError) {
        if !matches!(
            plugin.id(),
            skwir_plugin_control::ID | "mpris" | skwir_plugin_index::ID
        ) {
            app.plugins.add(plugin, &app);
        }
    }
    app.plugins.add(
        std::sync::Arc::clone(&indexing) as std::sync::Arc<dyn skwir_core::plugin::Plugin>,
        &app,
    );
    app.plugins.found_all(&app);
    if !app.plugins.is_enabled(skwir_plugin_index::ID) {
        eprintln!("skwir: the index plugin is off: nothing to read");
        return 0;
    }
    skwir_platform::shell_environment::follow(&app);
    let summary = indexing.windowless(&app);
    println!(
        "{}",
        serde_json::json!({
            "read": summary.read,
            "unread": summary.unread,
            "forgotten": summary.forgotten,
            "whole": summary.whole,
            "ended_by": summary.ended_by.map(|why| format!("{why:?}").to_lowercase()),
        })
    );
    0
}

/// No window listens: `name` runs in a skwir of its own without a window,
/// its plugins but those that would answer the desktop or listen
/// themselves (agents and scripts, media controls).
fn without_window(
    name: &str,
    arguments: Map<String, Value>,
    mode: PlanMode,
) -> anyhow::Result<Answer> {
    anyhow::ensure!(
        !name.starts_with("ui."),
        "{name} acts on skwir's window: open skwir and turn on Agents and scripts in Settings, Plugins"
    );
    let app = App::new(AppConfig::default())?;
    // What a later version added is on or off as in the window (ADR-153).
    app.plugins
        .take_stock_apart(&app, env!("CARGO_PKG_VERSION"));
    for plugin in crate::at_start(&app, crate::Told::StandardError) {
        if !matches!(plugin.id(), skwir_plugin_control::ID | "mpris") {
            app.plugins.add(plugin, &app);
        }
    }
    app.plugins.found_all(&app);
    // The window's own settings (how it looks, how it reads, its state),
    // declared as the window declares them: then a script sets or checks
    // them with no window open.
    skwir_ui::settings::declare(&app);
    skwir_ui::session::declare(&app);
    // What the window's run learned of the login shell, for the private
    // folders a path starting at a variable names.
    skwir_platform::shell_environment::follow(&app);
    let invocation = Invocation {
        name: name.into(),
        args: Value::Object(arguments),
    };
    skwir_plugin_control::run(&app, &invocation, mode, &|| false)
}
