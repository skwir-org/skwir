//! The covers the Games view draws (ADR-184): pictures a launcher keeps on
//! this disk, read on workers at about the size they are drawn, a few at a
//! time, and kept within a budget of bytes as files' own icons are
//! (`icons::Pictures`): what this frame and the one before drew is never
//! let go of, what no frame draws any more is not read, and once no view
//! draws a cover none is kept.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use gpui::RenderImage;
use skwir_core::App;
use skwir_core::games::Art;
use skwir_core::location::Waker;
use skwir_core::lru::ByteLru;

/// The covers kept, decoded: a large window's, and as many again to
/// scroll back to.
const KEPT: usize = 64 << 20;
/// What an answer without a picture weighs.
const NO_PICTURE: usize = 256;
/// The longer sides pictures are decoded at: a cover drawn a little larger
/// or smaller (the window resized) is the same picture.
const SIDES: [u32; 6] = [192, 288, 384, 576, 864, 1280];
/// Frames none was drawn in before all are let go of.
const IDLE_FRAMES: u64 = 3;

/// Read a few at once: hundreds of covers, or a sleeping disk, take few
/// workers. Each drive has a lane of its own, so that covers on one that
/// does not answer hold back no other's.
fn lane(path: &std::path::Path) -> skwir_core::scheduler::Lane {
    use std::hash::BuildHasher as _;
    let drive = skwir_core::fs::reach::volume_of(path);
    let key = std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default();
    skwir_core::scheduler::Lane::keyed(key.hash_one(("game-art", drive)))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    art: Art,
    side: u32,
}

#[derive(Clone)]
enum Seen {
    Read(Arc<RenderImage>),
    /// None could be read, in this round (`GameArt::ask_again`): its file
    /// changed is another picture (`Art::modified`).
    Unread(u64),
}

struct Reading {
    cancel: skwir_core::CancelToken,
    drawn: u64,
}

type Answers = Arc<Mutex<Vec<(Key, Option<(Arc<RenderImage>, usize)>)>>>;

/// What a cover asked for is now.
#[derive(Clone)]
pub enum Drawn {
    Ready(Arc<RenderImage>),
    /// On its way.
    Pending,
    /// There is none to read.
    Missing,
}

/// A window's covers.
pub struct GameArt {
    lru: ByteLru<Key, Seen>,
    retired: Vec<Arc<RenderImage>>,
    /// The recency clock when this frame and the one before began.
    frame: u64,
    before: u64,
    /// Frames begun, and the last a cover was drawn in.
    frames: u64,
    drawn: u64,
    wanted: Vec<Key>,
    reading: HashMap<Key, Reading>,
    answers: Answers,
    round: u64,
}

impl Default for GameArt {
    fn default() -> Self {
        GameArt {
            lru: ByteLru::new(KEPT),
            retired: Vec::new(),
            frame: 0,
            before: 0,
            frames: 0,
            drawn: 0,
            wanted: Vec::new(),
            reading: HashMap::new(),
            answers: Arc::default(),
            round: 0,
        }
    }
}

/// The side `px`, a picture's longer one as drawn, is decoded at.
fn side_for(px: f32) -> u32 {
    SIDES
        .into_iter()
        .find(|side| *side as f32 >= px)
        .unwrap_or(SIDES[SIDES.len() - 1])
}

impl GameArt {
    /// `art` to draw with its longer side `px` screen pixels long; asked of
    /// a worker once the frame is drawn (`request`), at another size
    /// meanwhile where one is kept.
    pub fn draw(&mut self, art: &Art, px: f32) -> Drawn {
        self.drawn = self.frames;
        let key = Key {
            art: art.clone(),
            side: side_for(px),
        };
        match self.lru.get(&key).cloned() {
            Some(Seen::Read(image)) => return Drawn::Ready(image),
            Some(Seen::Unread(round)) if round == self.round => return Drawn::Missing,
            _ => {}
        }
        if let Some(reading) = self.reading.get_mut(&key) {
            reading.drawn = self.frames;
        } else if !self.wanted.contains(&key) {
            self.wanted.push(key);
        }
        SIDES
            .into_iter()
            .rev()
            .find_map(|side| {
                let other = Key {
                    art: art.clone(),
                    side,
                };
                match self.lru.get(&other) {
                    Some(Seen::Read(image)) => Some(Drawn::Ready(Arc::clone(image))),
                    _ => None,
                }
            })
            .unwrap_or(Drawn::Pending)
    }

    /// The place is read again: so is each picture that could not be.
    pub fn ask_again(&mut self) {
        self.round += 1;
    }

    /// A frame begins: what the window gives back.
    pub fn begin_frame(&mut self) -> Vec<Arc<RenderImage>> {
        self.frames += 1;
        self.before = self.frame;
        self.frame = self.lru.now() + 1;
        let frames = self.frames;
        self.reading.retain(|_, reading| {
            let drawn = frames - reading.drawn <= 2;
            if !drawn {
                reading.cancel.cancel();
            }
            drawn
        });
        if !self.lru.is_empty() && frames - self.drawn > IDLE_FRAMES {
            let gone = self.lru.set_budget(0);
            self.lru.set_budget(KEPT);
            self.retire(gone);
        }
        std::mem::take(&mut self.retired)
    }

    fn retire(&mut self, gone: Vec<Seen>) {
        self.retired
            .extend(gone.into_iter().filter_map(|seen| match seen {
                Seen::Read(image) => Some(image),
                Seen::Unread(_) => None,
            }));
    }

    /// Read what the frame missed, each in a job of its own; `wake` wakes
    /// the window that draws it.
    pub fn request(&mut self, app: &Arc<App>, wake: &Waker) {
        for key in std::mem::take(&mut self.wanted) {
            let cancel = app.lifetime().child();
            self.reading.insert(
                key.clone(),
                Reading {
                    cancel: cancel.clone(),
                    drawn: self.frames,
                },
            );
            let (answers, weak) = (Arc::clone(&self.answers), app.weak());
            let wake = Arc::clone(wake);
            app.scheduler.spawn_reading_or(
                skwir_core::fs::reach::Reads::path(&key.art.path),
                lane(&key.art.path),
                skwir_core::scheduler::Priority::Visible,
                "game-art",
                cancel,
                move || {
                    let Some(app) = weak.upgrade() else { return };
                    let picture = read(&app, &key.art.path, key.side);
                    if let Ok(mut answers) = answers.lock() {
                        answers.push((key, picture));
                    }
                    wake();
                },
            );
        }
    }

    /// Take what was read. Returns whether anything was.
    pub fn absorb(&mut self) -> bool {
        let answers = self
            .answers
            .lock()
            .map(|mut answers| std::mem::take(&mut *answers))
            .unwrap_or_default();
        let mut changed = false;
        for (key, picture) in answers {
            // Drawn no more meanwhile: not kept.
            if self.reading.remove(&key).is_none() {
                continue;
            }
            changed = true;
            let (seen, bytes) = match picture {
                Some((image, bytes)) => (Seen::Read(image), bytes),
                None => (Seen::Unread(self.round), NO_PICTURE),
            };
            let gone = self
                .lru
                .insert_keeping(key, seen, bytes, self.before.max(1));
            self.retire(gone);
        }
        changed
    }
}

/// The picture at `path`, its longer side at most `side`, and its bytes;
/// none where it cannot be read. Only a regular file, of at most a
/// preview's bytes and a picture's pixels (`inspection::picture`), and on
/// a remote only where its thumbnails are made unasked.
fn read(app: &App, path: &Path, side: u32) -> Option<(Arc<RenderImage>, usize)> {
    use skwir_core::fs::reach::{Met, Reads};
    use skwir_platform::inspection;
    let met = Met::default();
    let reads = Reads::path(path);
    // Before anything is asked of the disk, then for its size.
    if !app.shows_thumbnail_in(&reads, Some(0), &met) {
        return None;
    }
    let meta = std::fs::metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_file)?;
    let limit = inspection::limits::BINARY_INPUT as u64;
    if meta.len() > limit || !app.shows_thumbnail_in(&reads, Some(meta.len()), &met) {
        return None;
    }
    let bytes = skwir_core::fs::file::read_regular(path, limit).ok()?;
    let picture = inspection::picture(&bytes, side).ok()?;
    let weight = picture.rgba.len();
    let image = crate::thumbs::owned_render_image(picture.width, picture.height, picture.rgba)?;
    Some((image, weight))
}

#[cfg(test)]
mod tests {
    use super::*;
    use skwir_core::app::AppConfig;
    use std::time::{Duration, Instant};

    fn cover(dir: &Path, name: &str, width: u32, height: u32) -> Art {
        let path = dir.join(name);
        image::RgbImage::from_pixel(width, height, image::Rgb([20, 90, 140]))
            .save(&path)
            .unwrap();
        Art {
            path,
            modified: None,
        }
    }

    /// Draw `art` until it is answered.
    fn answered(covers: &mut GameArt, app: &Arc<App>, art: &Art, px: f32) -> Drawn {
        let start = Instant::now();
        loop {
            covers.absorb();
            covers.begin_frame();
            match covers.draw(art, px) {
                Drawn::Pending if start.elapsed() < Duration::from_secs(20) => {}
                drawn => return drawn,
            }
            covers.request(app, &app.waker_handle());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A cover is decoded at about the size it is drawn, not at its own;
    /// a file that is no picture, or none, is missing.
    #[test]
    fn a_cover_is_read_at_the_size_drawn() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(dir.path().join("config"))).unwrap();
        let mut covers = GameArt::default();
        let art = cover(dir.path(), "cover.png", 600, 900);
        let Drawn::Ready(image) = answered(&mut covers, &app, &art, 200.) else {
            panic!("no cover");
        };
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (192, 288));
        let broken = dir.path().join("broken.jpg");
        std::fs::write(&broken, b"\xff\xd8\xff half a pict").unwrap();
        for path in [broken, dir.path().join("none.png"), dir.path().into()] {
            let art = Art {
                path,
                modified: None,
            };
            assert!(matches!(
                answered(&mut covers, &app, &art, 200.),
                Drawn::Missing
            ));
            // Not asked for again while drawn, until the place is.
            assert!(matches!(covers.draw(&art, 200.), Drawn::Missing));
            assert!(covers.wanted.is_empty());
            covers.ask_again();
            assert!(matches!(covers.draw(&art, 200.), Drawn::Pending));
        }
    }

    /// Drawn larger, the cover kept is drawn until the larger one is read;
    /// drawn no more, none is kept.
    #[test]
    fn a_cover_stays_while_another_size_is_read_and_goes_when_not_drawn() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(AppConfig::ephemeral(dir.path().join("config"))).unwrap();
        let mut covers = GameArt::default();
        let art = cover(dir.path(), "cover.png", 600, 900);
        assert!(matches!(
            answered(&mut covers, &app, &art, 200.),
            Drawn::Ready(_)
        ));
        let Drawn::Ready(meanwhile) = covers.draw(&art, 800.) else {
            panic!("blank while the larger one is read");
        };
        assert_eq!(meanwhile.size(0).height.0, 288);
        let given: usize = (0..=IDLE_FRAMES + 1)
            .map(|_| covers.begin_frame().len())
            .sum();
        assert_eq!(given, 1, "given back to the window");
        assert!(covers.lru.is_empty());
    }
}
