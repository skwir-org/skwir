//! skwir plugin: games. The games installed by this computer's launchers
//! (Steam, Heroic, Lutris, Bottles, `RetroArch`, Epic's on Windows and a
//! Mac), all in one place with their covers, played by their launcher
//! (ADR-184). What the launchers write for themselves is read, never
//! written; nothing is asked of the network, and no file a login is in is
//! opened, but for the play times and the hidden games in one of Steam's
//! that may hold a key (`steam`). The view that shows them is the shell's (`games` in
//! `skwir-ui`), which knows a game by what its row says
//! (`skwir_core::games`).

mod bottles;
mod epic;
mod heroic;
pub mod launcher;
mod lutris;
pub mod machine;
mod place;
mod retroarch;
mod seek;
pub mod start;
mod steam;
mod vdf;

use std::sync::Arc;
use std::time::Duration;

use skwir_core::app::{App, NotifyLevel};
use skwir_core::command::{Invocation, Outcome, Topic};
use skwir_core::entry::EntryId;
use skwir_core::fs::reach::Reads;
use skwir_core::games;
use skwir_core::location::Location;
use skwir_core::plugin::{Group, Plugin, Suggestion};
use skwir_core::registry::{MenuItem, MenuSource, Place, ViewSpec, groups};
use skwir_core::scheduler::Priority;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;

use crate::launcher::Game;
use crate::machine::Machine;
use crate::place::State;
use crate::start::{Start, Starter};

pub const ID: &str = "games";

/// What the place is called.
fn title() -> Words {
    words!(
        games_title = "Games",
        noun,
        note = "The place that lists the games installed on this computer: in the sidebar, its tab, its heading."
    )
}

fn sidebar_place() -> Place {
    Place::new(
        groups::PLACES.id,
        title(),
        "input-gaming",
        place::everywhere(),
    )
}

/// The plugin.
pub struct GamesPlugin {
    state: Arc<State>,
    starter: Starter,
}

impl Default for GamesPlugin {
    fn default() -> Self {
        GamesPlugin {
            state: Arc::default(),
            starter: Arc::new(start::here),
        }
    }
}

impl GamesPlugin {
    /// Of the computer `machine`, starting games as `starter` does: a
    /// test's, so that none reads this one's launchers nor starts them.
    pub fn of(machine: Machine, starter: Starter) -> Self {
        GamesPlugin {
            state: Arc::new(State::on(machine)),
            starter,
        }
    }

    /// Waiting `within` at most for its libraries' first answers.
    #[must_use]
    pub fn answers_within(mut self, within: Duration) -> Self {
        if let Some(state) = Arc::get_mut(&mut self.state) {
            state.answers_within = within;
        }
        self
    }
}

/// A game, or the one selected.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct GameArgs {
    /// The pane showing the games; the active pane when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
    /// The game, by its entry; the pane's selection when omitted.
    #[serde(default)]
    ids: Vec<EntryId>,
}

impl GameArgs {
    /// The games asked for, in the pane's order.
    fn games(&self, state: &State, app: &App) -> Vec<Arc<Game>> {
        let ids = if self.ids.is_empty() {
            let pane = app.pane_or_active(self.pane);
            let workspace = app.workspace.read();
            workspace.pane(pane).map_or_else(Vec::new, |pane| {
                skwir_core::app::chosen(pane).iter().collect()
            })
        } else {
            self.ids.clone()
        };
        ids.into_iter().filter_map(|id| state.game(id)).collect()
    }

    /// The one game asked for.
    fn game(&self, state: &State, app: &App) -> anyhow::Result<Arc<Game>> {
        let mut games = self.games(state, app);
        anyhow::ensure!(
            games.len() < 2,
            words!(
                games_one_at_a_time = "Select one game",
                note = "Why nothing was started: several games are selected."
            )
        );
        games.pop().ok_or_else(|| {
            words!(
                games_none_selected = "Select a game first",
                note = "Why nothing was started: no game is selected."
            )
            .into()
        })
    }
}

impl Plugin for GamesPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> Words {
        title()
    }

    fn description(&self) -> Words {
        words!(
            games_description = "The games Steam, Heroic, Lutris and other launchers installed, in one place with their covers",
            note = "What the plugin does, on the Plugins page of the settings."
        )
    }

    fn group(&self) -> Option<Group> {
        Some(Group::Tools)
    }

    /// Off until it is asked for: it reads what other programs keep for
    /// themselves, and not everyone plays.
    fn enabled_by_default(&self) -> bool {
        false
    }

    /// Where a game is installed here, the place is of use: offered once.
    fn suggested(&self) -> Option<Suggestion> {
        let state = Arc::clone(&self.state);
        Some(Suggestion {
            question: words!(
                games_offer = "There are games on this computer. Show them all in one place, by their covers?",
                note = "A question in a toast, once, where Steam or another launcher has a game installed and the Games plugin is off. Its button: Show Games."
            ),
            accept: words!(
                games_offer_accept = "Show Games",
                note = "The button of that question: turns the Games plugin on, which adds Games to the sidebar."
            ),
            look: Box::new(move |app, found| state.find_one(app, found)),
        })
    }

    fn capabilities(&self) -> skwir_core::permissions::Capabilities {
        use skwir_core::permissions::Capability;
        skwir_core::permissions::Capabilities::of(&[Capability::Read, Capability::Programs])
    }

    fn register(&self, app: &App) {
        self.state.attach(app.weak());
        app.register_provider(ID, Arc::new(place::Provider(Arc::clone(&self.state))));
        app.registry.views.add(
            ID,
            ViewSpec::named(
                games::VIEW,
                words!(
                    games_view = "Covers",
                    note = "A view among List and Grid, for the games alone: large covers."
                ),
                "games",
                Arc::default(),
            )
            .of_place(),
        );
        self.commands(app);
        app.registry.menu_sources.add(
            ID,
            MenuSource::new(
                "context",
                Some("place"),
                Invocation::new("games.menu"),
                Vec::new(),
            ),
        );
        self.state.look(app);
    }

    /// A launcher may have been installed, or its first game, meanwhile:
    /// nothing watches for it.
    fn on_looked_at(&self, app: &App) {
        self.state.look(app);
    }

    fn on_disable(&self, _app: &App) {
        self.state.forget();
    }
}

impl GamesPlugin {
    fn commands(&self, app: &App) {
        let (state, starter) = (Arc::clone(&self.state), Arc::clone(&self.starter));
        app.commands
            .register::<GameArgs, _>(
                ID,
                Topic::Files,
                "games.play",
                words!(
                    games_play = "Play game",
                    note = "A command: starts the game selected, in the program that installed it."
                ),
                words!(
                    games_play_description = "Start the game selected in Games, with the launcher that installed it",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |args, app| {
                    let game = args.game(&state, app)?;
                    let start = Start::play(&game).ok_or_else(|| {
                        words!(
                            games_no_core = "{ $launcher } has no core chosen for { $name }. Open it there once and choose one: then it plays from here too.",
                            launcher = game.launcher().name(),
                            name = Name(game.name.clone()),
                            note = "Why a game is not started. launcher: RetroArch, whose programs that play a console's games are called cores; name: the game."
                        )
                    })?;
                    let said = words!(
                        games_starting = "Starting { $name } with { $launcher }…",
                        name = Name(game.name.clone()),
                        launcher = game.launcher().name(),
                        note = "A message as a game starts, which may take a while. name: the game; launcher: the program that starts it (Steam)."
                    );
                    app.notify(NotifyLevel::Info, said);
                    run(app, &state, &starter, start, &game);
                    Ok(Outcome::Done)
                },
            )
            .not_in_dialogs()
            .opens_elsewhere();
        let (state, starter) = (Arc::clone(&self.state), Arc::clone(&self.starter));
        app.commands
            .register::<GameArgs, _>(
                ID,
                Topic::Files,
                "games.show_in_launcher",
                words!(
                    games_show_in_launcher = "Show game in its launcher",
                    note = "A command: opens the program that installed the game selected, at the game's page where it has one."
                ),
                words!(
                    games_show_in_launcher_description = "Open the launcher that installed the game selected in Games, at the game's page where the launcher can be asked for it",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |args, app| {
                    let game = args.game(&state, app)?;
                    let told = not_started(app, &game);
                    let start = Start::show(&game);
                    let starter = Arc::clone(&starter);
                    app.scheduler.spawn_reading(
                        Reads::Nothing,
                        Priority::Visible,
                        "games-start",
                        app.lifetime().child(),
                        move || starts(&starter, &start, told),
                    );
                    Ok(Outcome::Done)
                },
            )
            .not_in_dialogs()
            .opens_elsewhere();
        let state = Arc::clone(&self.state);
        app.commands
            .register::<GameArgs, _>(
                ID,
                Topic::Files,
                "games.show_files",
                words!(
                    games_show_files = "Show game files",
                    note = "A command: shows the folder the game selected is installed in."
                ),
                words!(
                    games_show_files_description = "Show the folder the game selected in Games is installed in",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |args, app| {
                    let game = args.game(&state, app)?;
                    let folder = game.folder.as_deref().ok_or_else(|| {
                        words!(
                            games_no_folder = "{ $launcher } does not say where { $name } is installed",
                            launcher = game.launcher().name(),
                            name = Name(game.name.clone()),
                            note = "Why a game's files are not shown. launcher: the program that installed it; name: the game."
                        )
                    })?;
                    let pane = app.pane_or_active(args.pane);
                    app.navigate(pane, &Location::from_path(folder))?;
                    Ok(Outcome::Done)
                },
            )
            .not_in_dialogs()
            .shows();
        let state = Arc::clone(&self.state);
        app.commands
            .register::<GameArgs, _>(
                ID,
                Topic::Files,
                "games.menu",
                words!(games_menu = "A game's menu"),
                words!(
                    games_menu_description = "The context menu's items for the games selected in Games. Answers from memory",
                    note = "Read by agents and in F1's list of actions."
                ),
                move |args, app| {
                    let items = menu(&args.games(&state, app));
                    Ok(Outcome::Value(serde_json::json!({ "items": items })))
                },
            )
            .data();
    }
}

/// Says why `game` did not start.
fn not_started(app: &App, game: &Game) -> impl Fn(Words) + Clone + Send + 'static {
    let (name, weak) = (game.name.clone(), app.weak());
    move |why: Words| {
        if let Some(app) = weak.upgrade() {
            app.notify(
                NotifyLevel::Error,
                words!(
                    games_not_started = "{ $name } did not start: { $error }",
                    name = Name(name.clone()),
                    error = why,
                    note = "name: a game; error: why its launcher did not start it."
                ),
            );
        }
    }
}

/// Start `start`, saying to `tell` what kept it from it. On a worker.
fn starts(starter: &Starter, start: &Start, tell: impl Fn(Words) + Clone + Send + 'static) {
    if let Err(error) = starter(start, Box::new(tell.clone())) {
        tell(Words::of_error(error));
    }
}

/// Play `game` by `start`, on a worker. Its files are looked for first, so
/// that a drive not plugged in is said here, not in a launcher that would
/// install the game again.
fn run(app: &App, state: &Arc<State>, starter: &Starter, start: Start, game: &Arc<Game>) {
    let Some(looked_for) = state.starting(game.id()) else {
        return;
    };
    let (starter, tell) = (Arc::clone(starter), not_started(app, game));
    let folder = game.folder.clone().filter(|_| !game.by_hand);
    let on = folder.clone().unwrap_or_default();
    state.spawn_at(
        &app.scheduler,
        &on,
        Priority::Visible,
        "games-start",
        app.lifetime().child(),
        move || {
            let missing = folder.filter(|folder| !folder.exists());
            drop(looked_for);
            match missing {
                Some(folder) => tell(words!(
                    games_files_missing = "its files are not in { $folder }; is its drive connected?",
                    folder = folder.display().to_string(),
                    note = "Why a game did not start, after “…did not start:”. Begins in lower case. folder: where it is installed."
                )),
                None => starts(&starter, &start, tell),
            }
        },
    );
}

/// The items of the context menu for `games`.
fn menu(games: &[Arc<Game>]) -> Vec<MenuItem> {
    if games.is_empty() {
        return Vec::new();
    }
    let names: Vec<&str> = games.iter().map(|game| game.name.as_str()).collect();
    let copy = MenuItem::new(
        "context",
        words!(
            games_copy_name = "{ $count ->
                [one] Copy Name
               *[other] Copy Names
            }",
            count = names.len(),
            note = "A menu item on the games selected: puts their names on the clipboard."
        ),
        "copy",
        100,
        Invocation::with_args(
            "ui.copy_text",
            &serde_json::json!({ "text": names.join("\n") }),
        ),
    );
    let [game] = games else {
        return vec![copy];
    };
    let of =
        |command: &str| Invocation::with_args(command, &serde_json::json!({ "ids": [game.id()] }));
    let mut items = vec![MenuItem::new(
        "context",
        words!(
            games_menu_play = "Play",
            note = "The first item of a game's menu, and a button: starts the game."
        ),
        "play",
        0,
        // What Enter runs, whose key it says.
        Invocation::new("open"),
    )];
    if game.folder.is_some() {
        items.push(MenuItem::new(
            "context",
            words!(
                games_menu_files = "Show Game Files",
                note = "An item of a game's menu: shows the folder it is installed in."
            ),
            "folder",
            1,
            of("games.show_files"),
        ));
    }
    items.push(MenuItem::new(
        "context",
        words!(
            games_menu_launcher = "Show in { $launcher }",
            launcher = game.launcher().name(),
            note = "An item of a game's menu: opens the program that installed it (Steam, Lutris)."
        ),
        "external",
        20,
        of("games.show_in_launcher"),
    ));
    items.push(copy);
    items
}
