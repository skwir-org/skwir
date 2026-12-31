//! Whether a game is installed here, asked once a start while the plugin
//! is off, for it to be offered (ADR-153, 11; ADR-184): each launcher's
//! library read by its parts, each on the disk it is on, until one game is
//! found. Nothing of it is kept.

use std::sync::Arc;

use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::plugin::Found;
use skwir_core::scheduler::{Priority, Scheduler};

use crate::launcher::Part;
use crate::place::State;

struct Seek {
    state: Arc<State>,
    scheduler: Scheduler,
    /// Cancelled with the app, and once a game is found.
    over: CancelToken,
    found: Found,
}

impl State {
    /// Tell `found` once a game is found that the place would list.
    pub fn find_one(self: &Arc<Self>, app: &App, found: Found) {
        let Some(machine) = self.machine() else {
            return;
        };
        let seek = Arc::new(Seek {
            state: Arc::clone(self),
            scheduler: app.scheduler.clone(),
            over: app.lifetime().child(),
            found,
        });
        for source in machine.known() {
            seek.read(Part::Launcher(Arc::new(source)));
        }
    }
}

impl Seek {
    fn read(self: &Arc<Self>, part: Part) {
        let seek = Arc::clone(self);
        let on = part.reads().to_path_buf();
        self.state.spawn_at(
            &self.scheduler,
            &on,
            Priority::Background,
            "games-offer",
            self.over.clone(),
            move || {
                let read = part.read(&seek.over);
                if seek.over.is_cancelled() {
                    return;
                }
                if !read.games.is_empty() {
                    seek.over.cancel();
                    seek.found.tell();
                    return;
                }
                match part {
                    Part::Launcher(source) if read.there.is_some() => {
                        seek.read(Part::Library(source));
                    }
                    _ => read.more.into_iter().for_each(|part| seek.read(part)),
                }
            },
        );
    }
}
