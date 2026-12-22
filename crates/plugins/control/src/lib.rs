//! Agents and scripts drive the running window (ADR-043). While this
//! plugin is on, the window listens on a channel of the user's alone
//! (`channel`) and speaks MCP there, through `rmcp`, on a runtime of its
//! own: each command of the registry is a tool. A command that gives a
//! plan proposes it for review, and the tool answers once the user has:
//! applied, with what applied, or dismissed. `skwir mcp` carries an
//! agent's standard input and output to the channel, and `skwir cmd` runs
//! one command through it (`client`).

pub mod channel;
pub mod client;

use std::sync::{Arc, Weak};
use std::time::Duration;

use parking_lot::Mutex;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData as McpError, RoleServer, ServerHandler, ServiceExt as _};
use serde_json::{Value, json};
use skwir_core::app::NotifyLevel;
use skwir_core::command::{Effect, Invocation, NoArgs, Outcome, Topic};
use skwir_core::op::Verdict;
use skwir_core::permissions::{self, AgentGate};
use skwir_core::plugin::Plugin;
use skwir_core::words;
use skwir_core::words::{Named, Words};
use skwir_core::{App, Plan};

pub const ID: &str = "control";

/// The script endpoint's `_meta` key for `print` or `apply`. Agent
/// connections always propose, regardless of request metadata (ADR-085).
pub const PLAN_META: &str = "skwir/plan";

/// How long a tool waits for the user to review its plan before saying
/// it still waits: the plan stays in the window.
const PATIENCE: Duration = Duration::from_mins(10);

/// A command's tool: its dots written `__`, which MCP clients accept.
pub fn tool_name(command: &str) -> String {
    command.replace('.', "__")
}

/// The command a tool runs.
pub fn command_name(tool: &str) -> String {
    tool.replace("__", ".")
}

/// What a call does with a plan its command gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanMode {
    /// For review in the window; the answer waits for the user.
    Propose,
    /// Described, never applied: what each step would change.
    Print,
    /// Applied whole, as the user's own action; one that asks for review
    /// (`Plan::asks_review`) is proposed as [`PlanMode::Propose`] does,
    /// refused where no window can show it.
    Apply,
}

impl PlanMode {
    pub fn as_str(self) -> &'static str {
        match self {
            PlanMode::Propose => "propose",
            PlanMode::Print => "print",
            PlanMode::Apply => "apply",
        }
    }

    fn of(meta: Option<&Value>) -> PlanMode {
        match meta.and_then(Value::as_str) {
            Some("print") => PlanMode::Print,
            Some("apply") => PlanMode::Apply,
            _ => PlanMode::Propose,
        }
    }
}

/// The plugin: off until the user turns it on (ADR-043: until the
/// permission layer keeps folders from an agent).
#[derive(Default)]
pub struct Control {
    running: Mutex<Option<Running>>,
}

/// The thread that listens, and what ends it.
struct Running {
    stop: tokio::sync::watch::Sender<()>,
    thread: std::thread::JoinHandle<()>,
}

/// What the window's channel is doing: listening, or why not.
#[derive(Default)]
struct Status {
    listening: bool,
    /// Why it does not listen: another skwir does, or the system refused.
    not: Option<Words>,
}

type Shared = Arc<Mutex<Status>>;

impl Plugin for Control {
    fn id(&self) -> &'static str {
        ID
    }
    fn title(&self) -> skwir_core::words::Words {
        skwir_core::words!(control_plugin_title = "Agents and scripts")
    }
    fn description(&self) -> skwir_core::words::Words {
        skwir_core::words!(
            control_plugin_description = "Let AI agents (over MCP: skwir mcp) and scripts (skwir cmd) drive this window. What they would change is proposed for your review. Any program running as you can then use it."
        )
    }
    fn group(&self) -> Option<skwir_core::plugin::Group> {
        Some(skwir_core::plugin::Group::Tools)
    }
    fn enabled_by_default(&self) -> bool {
        false
    }
    fn register(&self, app: &App) {
        let address = channel::address();
        let shared = Shared::default();
        let status = (address.clone(), Arc::clone(&shared));
        app.commands.register::<NoArgs, _>(
            ID, Topic::Skwir,
            "control.status",
            words!(
                control_status = "Agents and scripts",
                note = "A command's title: whether this window listens for AI agents and scripts."
            ),
            words!(
                control_status_description = "Whether this window listens for agents and scripts, where, and how an agent reaches it",
                note = "Read by agents and in F1's list of actions."
            ),
            move |_, _| {
                let (address, shared) = &status;
                let status = shared.lock();
                Ok(Outcome::Value(json!({
                    "listening": status.listening,
                    "not_listening": status.not,
                    "address": address.as_ref().map(|a| a.0.display().to_string()),
                    // Read by agents and scripts: in English (ADR-139, 7).
                    "agent": words!(
                        control_status_agent = "an MCP server started as: skwir mcp",
                        note = "Read by agents: how an AI agent reaches the window. skwir mcp is a command line, as typed."
                    ),
                    "script": words!(
                        control_status_script = "skwir cmd [--apply] <command> [<arguments, a JSON object>]",
                        note = "Read by agents: how a script runs a command, as typed; only what is between < and > is words."
                    ),
                })))
            },
        )
        .data();
        let Some(address) = address else {
            tracing::warn!("no channel for agents and scripts on this system");
            return;
        };
        if let Some(running) = start(app.weak(), address, shared, true) {
            *self.running.lock() = Some(running);
        }
    }
    fn on_disable(&self, _app: &App) {
        if let Some(running) = self.running.lock().take() {
            stop(running);
        }
    }
}

/// Listen at `address` for `app`, on a thread with a runtime of its own,
/// until the returned handle is stopped. With `after_window`, once the
/// window is shown (`App::wait_window_shown`): a command that comes before
/// would race the window's own start, which shows the location it was
/// given over a search a script asked for meanwhile.
fn start(
    app: Weak<App>,
    address: channel::Address,
    shared: Shared,
    after_window: bool,
) -> Option<Running> {
    let (stop, stopped) = tokio::sync::watch::channel(());
    let thread = std::thread::Builder::new()
        .name("skwir-control".into())
        .spawn(move || {
            if after_window {
                loop {
                    let Some(app) = app.upgrade() else { return };
                    if app.wait_window_shown(std::time::Duration::from_millis(200)) {
                        break;
                    }
                    // Turned off, or skwir ends, before the window was shown.
                    if stopped.has_changed().is_err() {
                        return;
                    }
                }
            }
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    tracing::warn!("agents and scripts cannot start: {error}");
                    return;
                }
            };
            runtime.block_on(listen(app, address, stopped, &shared));
            shared.lock().listening = false;
        })
        .ok()?;
    Some(Running { stop, thread })
}

fn stop(running: Running) {
    drop(running.stop);
    let _ = running.thread.join();
}

/// A server listening at an address of the caller's, until dropped: for
/// tests, which never use the user's own channel.
pub struct Server(Option<Running>);

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(running) = self.0.take() {
            stop(running);
        }
    }
}

/// Listen at `address` for `app` until the returned server is dropped.
pub fn serve(app: &Arc<App>, address: channel::Address) -> Server {
    Server(start(
        Arc::downgrade(app),
        address,
        Shared::default(),
        false,
    ))
}

async fn listen(
    app: Weak<App>,
    address: channel::Address,
    mut stopped: tokio::sync::watch::Receiver<()>,
    shared: &Mutex<Status>,
) {
    // Bind scripts first: once the agent address is visible both are ready.
    // If either is taken or refused, drop the other listener too.
    let listeners = || -> anyhow::Result<Option<_>> {
        let Some(scripts) = channel::listen(&address.scripts())? else {
            return Ok(None);
        };
        let Some(agents) = channel::listen(&address)? else {
            return Ok(None);
        };
        Ok(Some((agents, scripts)))
    };
    let (mut agents, mut scripts) = match listeners() {
        Ok(Some(listeners)) => listeners,
        Ok(None) => {
            tracing::info!("another skwir listens for agents and scripts");
            shared.lock().not = Some(words!(
                control_another_listens = "another Skwir window listens",
                note = "Read by agents: why this window does not listen for agents and scripts. In lower case."
            ));
            return;
        }
        Err(error) => {
            // Turned on and refused: the user is told, not only the log.
            tracing::warn!("agents and scripts cannot listen: {error:#}");
            let error = Arc::new(error);
            if let Some(app) = app.upgrade() {
                app.notify(
                    NotifyLevel::Warning,
                    words!(
                        control_cannot_listen = "Agents and scripts cannot listen: { $error }",
                        error = &error,
                        note = "A notification once Agents and scripts (a plugin) is turned on: the window cannot listen for them, and why."
                    ),
                );
            }
            shared.lock().not = Some(Words::of_error_from(&error, 0));
            return;
        }
    };
    *shared.lock() = Status {
        listening: true,
        not: None,
    };
    loop {
        let (accepted, script) = tokio::select! {
            _ = stopped.changed() => break,
            accepted = agents.accept() => (accepted, false),
            accepted = scripts.accept() => (accepted, true),
        };
        let stream = match accepted {
            Ok(stream) => stream,
            Err(error) => {
                tracing::warn!("agents and scripts: {error}");
                continue;
            }
        };
        let tools = Tools {
            app: app.clone(),
            script,
        };
        tokio::spawn(async move {
            if let Ok(service) = tools.serve(stream).await {
                let _ = service.waiting().await;
            }
        });
    }
}

/// The commands, as MCP tools.
struct Tools {
    app: Weak<App>,
    /// Fixed by the accepted endpoint, never by the caller's payload.
    script: bool,
}

impl Tools {
    /// Every command an agent may run, as a tool (ADR-044): one that
    /// answers the user's own dialogs is left out; one that acts without a
    /// plan says it asks the user first; one that changes nothing says so.
    fn tools(&self) -> ListToolsResult {
        let Some(app) = self.app.upgrade() else {
            return ListToolsResult::default();
        };
        let tools = app
            .commands
            .list()
            .into_iter()
            .filter_map(|spec| {
                let gate = permissions::for_agent(&app.settings, &spec);
                if gate == AgentGate::Refused {
                    return None;
                }
                // Agents read English (ADR-139, 7): MCP clients keep tool
                // lists, which must not move with the window's language.
                let description = if gate == AgentGate::Asks {
                    words!(
                        control_tool_asks = "{ $description } (asks the user in Skwir's window first)",
                        description = spec.description.clone(),
                        note = "Read by agents: a command's description, for a command an agent runs only once the user allows it."
                    )
                    .english()
                } else {
                    spec.description.english()
                };
                let mut tool = Tool::new(
                    tool_name(&spec.name),
                    description,
                    input_schema(&spec.args_schema),
                );
                tool.title = Some(spec.title.english());
                // Whose arguments may make it act, it may change more.
                let read_only = matches!(spec.effect, Effect::Reads | Effect::Shows)
                    && spec.effect_by.is_none();
                Some(tool.annotate(ToolAnnotations::new().read_only(read_only)))
            })
            .collect();
        ListToolsResult::with_all_items(tools)
    }
}

impl ServerHandler for Tools {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::new(ServerCapabilities::builder().enable_tools().build());
        info.server_info = Implementation::new("skwir", env!("CARGO_PKG_VERSION"));
        // Read by agents: in English (ADR-139, 7).
        info.instructions = Some(
            words!(
                control_instructions = "Skwir, a file manager. Each tool is one of its commands, its dots written as two underscores. Name the files a command acts on in its `entries`, by absolute path: the selection is the user's, and can change between two calls (the `entries` tool lists what a pane shows, or with `location` a folder, without changing what the user sees). A command that would change files proposes a plan the user reviews in Skwir's window; its answer says whether the user applied it, and how, or dismissed it. One that acts otherwise asks the user first. Private folders are never shown to you.",
                note = "Read by agents: what an AI agent is told of Skwir as it connects. entries and location are arguments' names, as typed."
            )
            .english(),
        );
        info
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, McpError>> + Send + '_ {
        std::future::ready(Ok(self.tools()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let Some(app) = self.app.upgrade() else {
            return Ok(failed(
                &words!(
                    control_closing = "Skwir is closing",
                    note = "Read by agents: why a command was not run."
                )
                .english(),
            )
            .into());
        };
        let meta = request
            .meta
            .as_ref()
            .and_then(|meta| meta.0.0.get(PLAN_META))
            .or_else(|| context.meta.0.0.get(PLAN_META))
            .cloned();
        let mode = if self.script {
            PlanMode::of(meta.as_ref())
        } else {
            PlanMode::Propose
        };
        let invocation = Invocation {
            name: command_name(&request.name).into(),
            args: request.arguments.map_or_else(|| json!({}), Value::Object),
        };
        let cancelled = context.ct.clone();
        let answer = tokio::task::spawn_blocking(move || {
            run(&app, &invocation, mode, &|| cancelled.is_cancelled())
        })
        .await;
        Ok(match answer {
            Ok(Ok(answer)) => answered(&answer),
            Ok(Err(error)) => failed(&Words::of_error(error).english()),
            Err(error) => failed(&error.to_string()),
        }
        .into())
    }
}

/// A command's argument schema as MCP wants a tool's: an object.
fn input_schema(schema: &rmcp::schemars::Schema) -> serde_json::Map<String, Value> {
    let mut object = match serde_json::to_value(schema) {
        Ok(Value::Object(object)) => object,
        _ => serde_json::Map::new(),
    };
    object
        .entry("type")
        .or_insert_with(|| Value::String("object".into()));
    object
}

/// What a call answers: the outcome as JSON, and whether it failed.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub value: Value,
    pub failed: bool,
}

fn answered(answer: &Answer) -> CallToolResult {
    let text = serde_json::to_string_pretty(&answer.value).unwrap_or_default();
    if answer.failed {
        CallToolResult::error(vec![ContentBlock::text(text)])
    } else {
        CallToolResult::success(vec![ContentBlock::text(text)])
    }
}

fn failed(message: &str) -> CallToolResult {
    answered(&Answer {
        value: json!({ "error": message }),
        failed: true,
    })
}

/// Run `invocation` in `app`, and say what came of it: a value, a text for
/// the clipboard, or what became of its plan, as `mode` says. Blocks while
/// the user reviews a plan, until `cancelled` says to stop waiting.
/// Shared by the window's tools and `skwir cmd` without a window.
///
/// A call that proposes is an agent's, which goes through the permission
/// layer (ADR-044): what it names must not be private, a command that
/// acts without a plan waits for the user to allow it, one that answers
/// the user's own dialogs is refused, what it counts leaves private files
/// out (`permissions::as_agent`), and what it answers names nothing
/// private. A call that prints or applies is the user's own (`skwir cmd`).
pub fn run(
    app: &App,
    invocation: &Invocation,
    mode: PlanMode,
    cancelled: &dyn Fn() -> bool,
) -> anyhow::Result<Answer> {
    app.commands.check(invocation)?;
    // Another program's dialog is answered by the user alone (ADR-141, 8):
    // its window is neither an agent's nor a script's to act in.
    if app.names_a_dialog(&invocation.args) {
        anyhow::bail!(words!(
            control_names_dialog = "`{ $command }` names the window answering another program's Open or Save dialog, which only the user answers in Skwir's window",
            command = invocation.name.to_string(),
            note = "Read by agents and scripts: why their command is refused. The command's id, as typed; Open and Save are what programs call their dialogs for choosing a file."
        ));
    }
    if mode != PlanMode::Propose {
        // A script's call: the user's own, from elsewhere than the window.
        return permissions::as_script(|| dispatched(app, invocation, mode, cancelled));
    }
    let privacy = app.privacy();
    let mut check = privacy.checker();
    // Why a call is refused is said as it is, for the agent, in English:
    // it names nothing the agent did not (a path a lookup would reach
    // another machine for, which redacting would say private and leave
    // the agent no reason).
    admit(app, invocation, &mut check, cancelled)
        .map_err(|refused| anyhow::anyhow!(Words::of_error(refused).english()))?;
    // What it counts of a pane's entries leaves the private ones out.
    let answer = permissions::as_agent(privacy.clone(), || {
        dispatched(app, invocation, mode, cancelled)
    });
    match answer {
        Ok(answer) => Ok(Answer {
            value: check.redact(answer.value),
            failed: answer.failed,
        }),
        // Refused where what it reads was resolved (a relative path read in
        // the pane's folder, a location's folders): the agent is told why,
        // never the path resolved, which it did not write (`admit` refused
        // what it wrote), nor what was said around it, which may name it.
        Err(error) => match refused_in(&error) {
            Some(refused) => Err(anyhow::anyhow!(refused_unnamed(refused).english())),
            // An error can name what the command touched: said for the
            // agent, in English, then redacted.
            None => match check.redact(Value::String(Words::of_error(error).english())) {
                Value::String(said) => Err(anyhow::anyhow!(said)),
                // A text is redacted as a text.
                other => Err(anyhow::anyhow!(other.to_string())),
            },
        },
    }
}

/// The refusal of what a call would read (`permissions::Refused`) among
/// the links of `error`'s chain.
fn refused_in(error: &anyhow::Error) -> Option<&permissions::Refused> {
    error
        .chain()
        .find_map(|link| link.downcast_ref::<permissions::Refused>())
}

/// Why `refused` was refused, as an agent is told: its path left out.
fn refused_unnamed(refused: &permissions::Refused) -> Words {
    match refused {
        permissions::Refused::Elsewhere(_) => words!(
            control_reads_elsewhere = "looking up a path this call reads would make the system reach another machine, which an agent may not do unasked: the user opens it in Skwir first",
            note = "Read by agents: why their command is refused, a path being found from what they gave (a name in the folder shown, a location), which is not said."
        ),
        permissions::Refused::Private(_) => words!(
            control_reads_private =
                "a path this call reads is private: Skwir keeps it from agents (Settings, Privacy)",
            note = "Read by agents: why their command is refused, a path being found from what they gave (a name in the folder shown, a location), which is not said. Settings, Privacy is where the user keeps folders from agents."
        ),
    }
}

/// Whether an agent may run `invocation` (ADR-044): nothing it names is
/// private, and what the command does with its arguments allows it, the
/// user asked first for what acts without a plan.
fn admit(
    app: &App,
    invocation: &Invocation,
    check: &mut permissions::Checker<'_>,
    cancelled: &dyn Fn() -> bool,
) -> anyhow::Result<()> {
    if let Some(path) = check.elsewhere_in(&invocation.args) {
        anyhow::bail!(words!(
            control_elsewhere = "looking up { $path } would make the system reach another machine, which an agent may not do unasked: the user opens it in Skwir first",
            path = path.display().to_string(),
            note = "Read by agents: why their command is refused. The path is one the agent named."
        ));
    }
    anyhow::ensure!(
        check.named_in(&invocation.args).is_none(),
        words!(
            control_private =
                "this names a private folder, which Skwir keeps from agents (Settings, Privacy)",
            note = "Read by agents: why their command is refused. Settings, Privacy is where the user keeps folders from agents."
        )
    );
    let spec = app.commands.get(&invocation.name).ok_or_else(|| {
        anyhow::anyhow!(words!(
            control_unknown_command = "unknown command `{ $command }`",
            command = invocation.name.to_string(),
            note = "Read by agents and scripts: no command has the id they named, as typed."
        ))
    })?;
    match permissions::for_agent_call(&app.settings, &spec, &invocation.args) {
        AgentGate::Runs => Ok(()),
        // Only the system asks it of Skwir (the end of a move Windows'
        // clipboard asks): said so.
        AgentGate::Refused if spec.never_from_elsewhere() => {
            Err(skwir_core::command::CommandError::FromElsewhere(spec.name.clone()).into())
        }
        // The user may let agents run it, in Settings: which one says so.
        AgentGate::Refused
            if let Some(setting) = spec.agents_where.and_then(|key| app.settings.spec(key)) =>
        {
            anyhow::bail!(words!(
                control_agents_off = "`{ $command }` is the user's alone: they can let agents ask for it with { $setting }, in Skwir's Settings",
                command = spec.name.to_string(),
                setting = Named(setting.title),
                note = "Read by agents: why their command is refused. The command's id, as typed, and the title of the setting, off, that would let agents run it."
            ))
        }
        AgentGate::Refused => anyhow::bail!(words!(
            control_user_only =
                "`{ $command }` answers the user in Skwir's window: only the user runs it",
            command = spec.name.to_string(),
            note = "Read by agents: why their command is refused. The command's id, as typed."
        )),
        AgentGate::Asks => {
            // What the user's yes would not change is not asked of them.
            if let Some(refuses) = spec.refuses_first
                && let Err(why) =
                    permissions::as_agent(app.privacy(), || refuses(&invocation.args, app))
            {
                // It may name a folder kept from agents.
                let why = check.redact(Value::String(Words::of_error(why).english()));
                anyhow::bail!("{}", why.as_str().unwrap_or_default());
            }
            allowed(app, &spec, invocation, cancelled)
        }
    }
}

/// The form of `spec` that `args` run, when they hold all its arguments
/// (a custom action's id, a pinned tag): what the question names beside
/// the command, the arguments alone saying nothing to a person.
fn form_asked<'a>(
    spec: &'a skwir_core::command::CommandSpec,
    args: &Value,
) -> Option<&'a skwir_core::command::Form> {
    let Value::Object(given) = args else {
        return None;
    };
    spec.forms.iter().find(|form| match &form.args {
        Value::Object(wanted) => {
            !wanted.is_empty()
                && wanted
                    .iter()
                    .all(|(key, value)| given.get(key) == Some(value))
        }
        _ => false,
    })
}

/// Ask the user, in the window, whether the agent may run `invocation`,
/// and wait for the answer.
fn allowed(
    app: &App,
    spec: &skwir_core::command::CommandSpec,
    invocation: &Invocation,
    cancelled: &dyn Fn() -> bool,
) -> anyhow::Result<()> {
    let arguments = match &invocation.args {
        Value::Object(object) if object.is_empty() => String::new(),
        args => serde_json::to_string_pretty(args).unwrap_or_default(),
    };
    let detail = if arguments.is_empty() {
        words!(
            control_ask_detail = "{ $command }: { $description }",
            command = spec.name.to_string(),
            description = spec.description.clone(),
            note = "Under the question whether an agent may run a command: the command's id, then what it does."
        )
    } else {
        words!(
            control_ask_detail_arguments = "{ $command }: { $description }
                { $arguments }",
            command = spec.name.to_string(),
            description = spec.description.clone(),
            arguments = arguments,
            note = "Under the question whether an agent may run a command: the command's id, what it does, then on the next line the arguments the agent gave it (JSON)."
        )
    };
    let question = match form_asked(spec, &invocation.args) {
        // Which of its ways: the custom action, the pinned tag.
        Some(form) => words!(
            control_ask_form = "An agent asks to run { $command }: { $form }",
            command = skwir_core::words::Named(spec.title.clone()),
            form = form.title.clone(),
            note = "A question in the window: may an AI agent run this command (its title), in this one of its ways (Run “Open in my editor”, a custom action; Toggle tag “red”)? The user allows or refuses."
        ),
        None => words!(
            control_ask = "An agent asks to run { $command }",
            command = skwir_core::words::Named(spec.title.clone()),
            note = "A question in the window: may an AI agent run this command (its title)? The user allows or refuses."
        ),
    };
    // What the command says in the user's words, where it says (a
    // password forgotten, by the name of what it opens).
    let (question, detail) = spec
        .asks_agents
        .and_then(|asks| asks(&invocation.args, app))
        .unwrap_or((question, detail));
    let (id, answer) = app.ask(question, detail);
    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        match answer.recv_timeout(Duration::from_millis(200)) {
            Ok(true) => return Ok(()),
            Ok(false) => anyhow::bail!(words!(
                control_not_allowed = "the user did not allow this command to run",
                note = "Read by agents: the user refused to let their command run."
            )),
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                anyhow::bail!(words!(
                    control_closed_unasked = "Skwir closed before the user answered",
                    note = "Read by agents: the window closed while the user was asked whether their command may run."
                ))
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout)
                if cancelled() || std::time::Instant::now() > deadline =>
            {
                app.withdraw(id);
                anyhow::bail!(words!(
                    control_unanswered = "the user did not answer: ask again when they are there",
                    note = "Read by agents: the user did not answer whether their command may run."
                ))
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// `invocation` run, and what came of it.
fn dispatched(
    app: &App,
    invocation: &Invocation,
    mode: PlanMode,
    cancelled: &dyn Fn() -> bool,
) -> anyhow::Result<Answer> {
    let outcome = app.dispatch(invocation);
    // What it changed shows at once: run here, off the window's thread, a
    // command that selects, goes somewhere or sorts changes what the window
    // shows and wakes nothing, so the window showed it only at the next
    // input. One that only reads costs no draw.
    if app
        .commands
        .get(&invocation.name)
        .is_some_and(|spec| spec.effect != Effect::Reads)
    {
        app.wake();
    }
    let outcome = match outcome {
        // The selection is the window's: a script or an agent names files.
        Err(error) if skwir_core::command::is_nothing_selected(&error) => {
            anyhow::bail!(words!(
                control_nothing_selected =
                    "nothing is selected: name the files in `entries`, by absolute path",
                note = "Read by agents and scripts: a command needs files, named in its entries argument (as typed)."
            ))
        }
        // The system's clipboard is the user's: never read for an agent.
        Err(error) if skwir_core::command::wants_clipboard(&error) => {
            anyhow::bail!(words!(
                control_nothing_to_paste = "nothing to paste: name the files in `clipboard.entries`, by absolute path, and whether they were cut",
                note = "Read by agents and scripts: Paste needs files, named in its clipboard.entries argument (as typed)."
            ))
        }
        outcome => outcome?,
    };
    let value = match outcome {
        Outcome::Done => json!({ "done": true }),
        Outcome::Value(value) => value,
        Outcome::Clipboard { text, said } => json!({ "text": text, "said": said }),
        Outcome::Files { paths, cut } => json!({
            "paths": paths.into_iter().map(skwir_core::os_path::PathArg::from).collect::<Vec<_>>(),
            "cut": cut,
        }),
        Outcome::Plan(plan) => return Ok(planned(app, plan, mode, cancelled)),
    };
    Ok(Answer {
        value,
        failed: false,
    })
}

/// What became of a plan, as `mode` says.
fn planned(app: &App, plan: Plan, mode: PlanMode, cancelled: &dyn Fn() -> bool) -> Answer {
    // For the agent: in English.
    let title = plan.title.english();
    let verdict = match mode {
        PlanMode::Print => {
            return Answer {
                value: serde_json::to_value(plan.diff(&app.companions)).unwrap_or(Value::Null),
                failed: false,
            };
        }
        // What a plugin found to do over many files (a cleaner's) is the
        // user's to look over wherever it was asked (`Plan::asks_review`):
        // a script's `--apply` proposes it and waits for the verdict, as an
        // agent's call does, where a window can show it.
        PlanMode::Apply if plan.asks_review => {
            if !app.can_ask() {
                return Answer {
                    value: json!({
                        "verdict": "unanswered",
                        "plan": title,
                        "error": words!(
                            control_review_without_window = "{ $plan } is reviewed in Skwir's window before it applies, and no window is open: open skwir, then ask again",
                            plan = Named(plan.title.clone()),
                            note = "Read by scripts (skwir cmd --apply): a plan that asks to be looked over first (what a cleaner found to put in the trash) cannot be applied with no window to show it. plan: its title, which begins in lower case (move 3 duplicate copies to the trash)."
                        ),
                    }),
                    failed: true,
                };
            }
            app.propose_awaiting(plan.proposed_by(words!(
                control_script_proposer = "A script",
                note = "Who proposes a plan, in its review: a script that asked to apply it (skwir cmd --apply), where the plan asks to be looked over first (what a cleaner found to put in the trash)."
            )))
        }
        PlanMode::Apply => {
            let (reply, verdict) = crossbeam_channel::bounded(1);
            app.executor.watch(plan.id, reply);
            app.apply_whole(plan);
            verdict
        }
        PlanMode::Propose => app.propose_awaiting(plan.proposed_by(words!(
            control_proposer = "An agent",
            note = "Who proposes a plan, in its review: an AI agent."
        ))),
    };
    let deadline = std::time::Instant::now() + PATIENCE;
    loop {
        match verdict.recv_timeout(Duration::from_millis(200)) {
            Ok(verdict) => {
                let failed = matches!(verdict, Verdict::Applied { error: Some(_), .. });
                let mut value = serde_json::to_value(&verdict).unwrap_or(Value::Null);
                value["plan"] = Value::String(title);
                return Answer { value, failed };
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                return Answer {
                    value: json!({
                        "verdict": "unanswered",
                        "plan": title,
                        "error": words!(
                            control_closed_unreviewed = "Skwir closed before the plan was answered",
                            note = "Read by agents: the window closed while the plan they proposed waited for the user's review."
                        ),
                    }),
                    failed: true,
                };
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout)
                if cancelled() || std::time::Instant::now() > deadline =>
            {
                return Answer {
                    value: json!({
                        "verdict": "waiting",
                        "plan": title,
                        "note": words!(
                            control_plan_waits = "the plan waits for the user's review in Skwir",
                            note = "Read by agents: the user has not reviewed the plan they proposed yet."
                        ),
                    }),
                    failed: false,
                };
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command only the system asks of Skwir (the end of a move Windows'
    /// clipboard asks, `Declared::never_from_elsewhere`) runs from Skwir's
    /// own code, and from nowhere else: no tool lists it, and an agent's
    /// call is refused, as a script's is, whether it prints or applies,
    /// saying why; nothing of it runs.
    #[test]
    fn what_only_the_system_asks_is_no_agents_nor_scripts() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        let ran = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&ran);
        let declared = app.commands.register::<serde_json::Value, _>(
            "sample",
            skwir_core::command::Topic::Files,
            "sample.asked_by_the_system",
            Words::as_written("End a thing"),
            Words::as_written(""),
            move |_, _| {
                counted.fetch_add(1, Ordering::SeqCst);
                Ok(skwir_core::command::Outcome::Done)
            },
        );
        declared.never_from_elsewhere();
        declared.plans();
        let spec = app.commands.get("sample.asked_by_the_system").unwrap();
        assert!(spec.asked_only, "no list of actions offers it");
        assert_eq!(
            permissions::for_agent(&app.settings, &spec),
            AgentGate::Refused,
            "no tool"
        );
        let asked = Invocation::new("sample.asked_by_the_system");
        for mode in [PlanMode::Propose, PlanMode::Print, PlanMode::Apply] {
            let refused = run(&app, &asked, mode, &|| false).unwrap_err();
            assert_eq!(
                refused.to_string(),
                "`sample.asked_by_the_system` is asked of Skwir by the system alone: no agent or script runs it",
                "{mode:?}"
            );
        }
        assert_eq!(ran.load(Ordering::SeqCst), 0, "nothing of it ran");
        app.dispatch(&asked).unwrap();
        assert_eq!(ran.load(Ordering::SeqCst), 1, "Skwir's own code runs it");
    }

    #[test]
    fn the_question_names_the_form_the_arguments_run() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(skwir_core::app::AppConfig::ephemeral(tmp.path())).unwrap();
        app.commands.register::<serde_json::Value, _>(
            "sample",
            skwir_core::command::Topic::Files,
            "sample.run",
            Words::as_written("Run a thing"),
            Words::as_written(""),
            |_, _| Ok(skwir_core::command::Outcome::Done),
        );
        app.commands.set_forms(
            "sample",
            "sample.run",
            vec![
                skwir_core::command::Form::new(
                    serde_json::json!({ "action": "a1" }),
                    Words::as_written("Run A"),
                ),
                skwir_core::command::Form::new(
                    serde_json::json!({ "action": "b2" }),
                    Words::as_written("Run B"),
                ),
            ],
        );
        let spec = app.commands.get("sample.run").unwrap();
        let named = |args: Value| form_asked(&spec, &args).map(|f| f.title.english());
        assert_eq!(
            named(serde_json::json!({ "action": "b2", "entries": ["/x"], "pane": 0 })),
            Some("Run B".to_owned()),
            "what the agent adds beside the form's arguments is no other form"
        );
        assert_eq!(named(serde_json::json!({ "action": "zz" })), None);
        assert_eq!(named(serde_json::json!({})), None);
    }
}
