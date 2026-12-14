//! The system's fonts for what skwir draws itself: a drawing's text
//! (`inspection`), a book's page (`rich_preview::page`), a print job's
//! faces and the folders its helper finds fallbacks in (`print_job`).
//!
//! One font database a process, which only grows as it is asked: the faces
//! of a family named, and the faces of a file drawing a character none read
//! draws, as the system's index of its fonts names them, read once each. On
//! Linux the index is fontconfig's, the one the window reads its fonts
//! through (vendored gpui's 0104) and GTK's and Qt's applications ask: a
//! family named as an alias (`sans-serif`, `monospace`) is the one the
//! user's configuration chooses. Where no index answers (macOS and
//! Windows, which keep fontdb's scan of their font folders; a Linux without
//! fontconfig's library), every font of the system is read the first time
//! any is asked, as before. Every call may read font files: a worker's.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use parking_lot::Mutex;
use resvg::usvg::{self, fontdb};

#[cfg(target_os = "linux")]
// Fontconfig's library takes raw pointers: each `unsafe` block says why
// its call is sound, and nothing unsafe leaves the module.
#[allow(unsafe_code)]
mod fontconfig;

/// What an index of the system's fonts answers without opening a font.
trait Index: Send {
    /// The files holding the faces of `family`.
    fn files_of(&self, family: &str) -> Vec<PathBuf>;
    /// The family `alias` (`sans-serif`, `monospace`) stands for.
    fn matched(&self, alias: &str) -> Option<String>;
    /// For each of `characters`, a file whose font draws it, the fittest
    /// for the first of `languages` (the user's, BCP 47 tags) written in
    /// its script; `None` where no font does. The index may keep what it
    /// works out for the next question.
    fn covering(&mut self, characters: &[char], languages: &[String]) -> Vec<Option<PathBuf>>;
    /// Every file of a font.
    fn files(&self) -> Vec<PathBuf>;
}

#[cfg(target_os = "linux")]
impl Index for fontconfig::Fontconfig {
    fn files_of(&self, family: &str) -> Vec<PathBuf> {
        fontconfig::Fontconfig::files_of(self, family)
    }
    fn matched(&self, alias: &str) -> Option<String> {
        fontconfig::Fontconfig::matched(self, alias)
    }
    fn covering(&mut self, characters: &[char], languages: &[String]) -> Vec<Option<PathBuf>> {
        fontconfig::Fontconfig::covering(self, characters, languages)
    }
    fn files(&self) -> Vec<PathBuf> {
        fontconfig::Fontconfig::files(self)
    }
}

/// The system's index of its fonts, where one answers.
fn index() -> Option<Box<dyn Index>> {
    #[cfg(target_os = "linux")]
    if let Some(index) = fontconfig::Fontconfig::new() {
        return Some(Box::new(index));
    }
    None
}

/// What was read for a question, and the database holding it.
pub(crate) struct Read {
    /// The system's fonts read so far in this process.
    pub db: Arc<fontdb::Database>,
    /// The faces read for the question: every face of a family asked, the
    /// faces of the files drawing the characters asked.
    pub faces: Vec<fontdb::ID>,
}

/// The system's fonts, read as they are asked.
pub(crate) struct SystemFonts {
    shared: Mutex<Shared>,
    /// Whether an index names the fonts to read: without one, every font
    /// is read as the database is made, and nothing asked reads more.
    indexed: bool,
}

static SYSTEM: LazyLock<SystemFonts> = LazyLock::new(|| SystemFonts::over(index()));

/// The system's fonts, one database a process.
pub(crate) fn system() -> &'static SystemFonts {
    &SYSTEM
}

struct Shared {
    /// What was read, grown in place: a face once read keeps its id, so a
    /// later copy holds every face an earlier one did, under the same ids.
    db: Arc<fontdb::Database>,
    index: Option<Box<dyn Index>>,
    /// The families asked of the index, lowercased.
    families: HashSet<String>,
    /// The characters asked of the index, and the file drawing each.
    characters: HashMap<char, Option<PathBuf>>,
    /// The files read, and their faces.
    files: HashMap<PathBuf, Vec<fontdb::ID>>,
}

/// The generic families a text names, as CSS and fontconfig name them.
fn generic(name: &str) -> Option<fontdb::Family<'static>> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "serif" => fontdb::Family::Serif,
        "sans-serif" | "sans" | "system-ui" => fontdb::Family::SansSerif,
        "monospace" | "mono" => fontdb::Family::Monospace,
        "cursive" => fontdb::Family::Cursive,
        "fantasy" => fontdb::Family::Fantasy,
        _ => return None,
    })
}

impl SystemFonts {
    fn over(index: Option<Box<dyn Index>>) -> Self {
        let mut db = fontdb::Database::new();
        match &index {
            // The generic families as the user's configuration chooses them.
            Some(index) => {
                for alias in ["serif", "sans-serif", "monospace", "cursive", "fantasy"] {
                    let Some(name) = index.matched(alias) else {
                        continue;
                    };
                    match generic(alias) {
                        Some(fontdb::Family::Serif) => db.set_serif_family(name),
                        Some(fontdb::Family::SansSerif) => db.set_sans_serif_family(name),
                        Some(fontdb::Family::Monospace) => db.set_monospace_family(name),
                        Some(fontdb::Family::Cursive) => db.set_cursive_family(name),
                        Some(fontdb::Family::Fantasy) => db.set_fantasy_family(name),
                        _ => {}
                    }
                }
            }
            None => db.load_system_fonts(),
        }
        Self {
            indexed: index.is_some(),
            shared: Mutex::new(Shared {
                db: Arc::new(db),
                index,
                families: HashSet::new(),
                characters: HashMap::new(),
                files: HashMap::new(),
            }),
        }
    }

    /// What was read so far: a drawing's database before it asks
    /// (`resolver`).
    pub(crate) fn snapshot(&self) -> Arc<fontdb::Database> {
        Arc::clone(&self.shared.lock().db)
    }

    /// The family `alias` (`sans-serif`, `mono`, `system-ui`) stands for,
    /// as the system's index names it; `None` where no index answers.
    // Asked where fontconfig answers (`fonts::unalias`); tested on every
    // system.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(crate) fn unalias(&self, alias: &str) -> Option<String> {
        let family = generic(alias)?;
        if !self.indexed {
            return None;
        }
        Some(self.shared.lock().db.family_name(&family).to_owned())
    }

    /// The faces of `names`, a generic name (`sans-serif`) as the family
    /// it stands for, each family's files read the first time it is asked.
    pub(crate) fn families(&self, names: &[&str]) -> Read {
        let (db, wanted) = self.read_families(names);
        // The faces of a copy no one changes, found with the lock let go
        // of: the database may hold every face of the system.
        let faces = db
            .faces()
            .filter(|face| {
                face.families
                    .iter()
                    .any(|(family, _)| wanted.iter().any(|name| name.eq_ignore_ascii_case(family)))
            })
            .map(|face| face.id)
            .collect();
        Read { db, faces }
    }

    /// The database once the files of `names` are read, and the families
    /// they name, a generic one as the family it stands for.
    fn read_families(&self, names: &[&str]) -> (Arc<fontdb::Database>, Vec<String>) {
        let mut guard = self.shared.lock();
        let shared = &mut *guard;
        let mut wanted = Vec::with_capacity(names.len());
        for name in names {
            let name = match generic(name) {
                Some(family) => shared.db.family_name(&family).to_owned(),
                None => name.trim().to_owned(),
            };
            if name.is_empty() {
                continue;
            }
            let files = if shared.families.insert(name.to_lowercase()) {
                shared.index.as_ref().map(|index| index.files_of(&name))
            } else {
                None
            };
            if let Some(files) = files {
                shared.read(files);
            }
            wanted.push(name);
        }
        (Arc::clone(&shared.db), wanted)
    }

    /// The faces of the files drawing `characters`, each asked of the
    /// index once, its file read the first time. Without an index every
    /// face is read already, and none is named: what draws a character is
    /// found among them where it is drawn (usvg's fallback).
    pub(crate) fn covering(&self, characters: &[char]) -> Read {
        let mut guard = self.shared.lock();
        let shared = &mut *guard;
        let characters: BTreeSet<char> = characters.iter().copied().collect();
        let Some(index) = shared.index.as_mut() else {
            return Read {
                db: Arc::clone(&shared.db),
                faces: Vec::new(),
            };
        };
        let asked: Vec<char> = characters
            .iter()
            .copied()
            .filter(|c| !shared.characters.contains_key(c))
            .collect();
        if !asked.is_empty() {
            let found = index.covering(&asked, &crate::locale::languages());
            let files: Vec<PathBuf> = found.iter().flatten().cloned().collect();
            for (character, file) in asked.into_iter().zip(found) {
                shared.characters.insert(character, file);
            }
            shared.read(files);
        }
        let files: BTreeSet<&PathBuf> = characters
            .iter()
            .filter_map(|c| shared.characters.get(c)?.as_ref())
            .collect();
        let faces = files
            .into_iter()
            .filter_map(|file| shared.files.get(file))
            .flatten()
            .copied()
            .collect();
        Read {
            db: Arc::clone(&shared.db),
            faces,
        }
    }

    /// Every file of a font the system has, read or not.
    pub(crate) fn files(&self) -> Vec<PathBuf> {
        let shared = self.shared.lock();
        if let Some(index) = &shared.index {
            return index.files();
        }
        // Without an index, every face is read already.
        let mut files: Vec<PathBuf> = shared
            .db
            .faces()
            .filter_map(|face| match &face.source {
                fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => {
                    Some(path.clone())
                }
                fontdb::Source::Binary(_) => None,
            })
            .collect();
        files.sort_unstable();
        files.dedup();
        files
    }

    /// A drawing's font resolver: the families its text names, and the
    /// file drawing a character none of those draws, read as it asks. Its
    /// options' database is to be this one's (`snapshot`): what the
    /// resolver gives the drawing is a later copy of it.
    pub(crate) fn resolver(&'static self) -> usvg::FontResolver<'static> {
        usvg::FontResolver {
            select_font: Box::new(|font, db| {
                let mut names: Vec<String> = font
                    .families()
                    .iter()
                    .map(|family| match family {
                        usvg::FontFamily::Named(name) => name.clone(),
                        generic => generic.to_string(),
                    })
                    .collect();
                // usvg's own choice ends with the serif family.
                names.push("serif".to_owned());
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                // The families read, not their faces: usvg's selector
                // finds the face, for every span of text.
                *db = self.read_families(&names).0;
                (usvg::FontResolver::default_font_selector())(font, db)
            }),
            select_fallback: Box::new(|c, used, db| {
                let fallback = usvg::FontResolver::default_fallback_selector();
                let found = fallback(c, used, db);
                if found.is_some() || !self.indexed {
                    // Without an index every face was read already: the
                    // fallback looked through them all, and asking again
                    // finds nothing more.
                    return found;
                }
                *db = self.covering(&[c]).db;
                fallback(c, used, db)
            }),
        }
    }
}

impl Shared {
    /// Reads each of `files` not read before into the database.
    fn read(&mut self, files: Vec<PathBuf>) {
        let files: Vec<PathBuf> = files
            .into_iter()
            .filter(|file| !self.files.contains_key(file))
            .collect();
        if files.is_empty() {
            return;
        }
        let db = Arc::make_mut(&mut self.db);
        for file in files {
            let faces = db.load_font_source(fontdb::Source::File(file.clone()));
            if faces.is_empty() {
                tracing::warn!(path = %file.display(), "a font of the system's is unread");
            }
            self.files.insert(file, faces.to_vec());
        }
    }
}

/// `read`'s faces added to `own`, a database of the system's faces and of
/// its own (a book's), those it lacks: their ids there, in `read`'s order.
pub(crate) fn add_to(own: &mut Arc<fontdb::Database>, read: &Read) -> Vec<fontdb::ID> {
    let key = |info: &fontdb::FaceInfo| match &info.source {
        fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => {
            Some((path.clone(), info.index))
        }
        fontdb::Source::Binary(_) => None,
    };
    let mut held: HashMap<(PathBuf, u32), fontdb::ID> = own
        .faces()
        .filter_map(|info| Some((key(info)?, info.id)))
        .collect();
    let mut ids = Vec::with_capacity(read.faces.len());
    for &face in &read.faces {
        let Some(info) = read.db.face(face) else {
            continue;
        };
        let Some(at) = key(info) else {
            continue;
        };
        let id = *held
            .entry(at)
            .or_insert_with(|| Arc::make_mut(own).push_face_info(info.clone()));
        ids.push(id);
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// A TrueType font of the family `family` drawing `characters` (and
    /// `.notdef`), each a square: what fontconfig and fontdb read of a font.
    fn font(family: &str, characters: &[char]) -> Vec<u8> {
        fn be16(out: &mut Vec<u8>, v: i32) {
            out.extend_from_slice(&(v as u16).to_be_bytes());
        }
        fn be32(out: &mut Vec<u8>, v: u32) {
            out.extend_from_slice(&v.to_be_bytes());
        }
        fn n(v: usize) -> i32 {
            i32::try_from(v).unwrap()
        }
        let h = 400;
        let mut head = Vec::new();
        be32(&mut head, 0x0001_0000);
        be32(&mut head, 0x0001_0000);
        be32(&mut head, 0);
        be32(&mut head, 0x5F0F_3CF5);
        be16(&mut head, 0);
        be16(&mut head, 1000);
        head.extend_from_slice(&[0; 16]);
        for v in [-h, -h, h, h, 0, 8, 2, 0, 0] {
            be16(&mut head, v);
        }
        let mut hhea = Vec::new();
        be32(&mut hhea, 0x0001_0000);
        for v in [h, -h, 0, 2 * h, -h, 0, h, 1, 0, 0, 0, 0, 0, 0, 0, 2] {
            be16(&mut hhea, v);
        }
        let mut maxp = Vec::new();
        be32(&mut maxp, 0x0001_0000);
        for v in [2, 4, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0] {
            be16(&mut maxp, v);
        }
        let mut hmtx = Vec::new();
        for v in [2 * h, 0, 2 * h, -h] {
            be16(&mut hmtx, v);
        }
        // Format 12, every character the square.
        let mut characters: Vec<u32> = characters.iter().map(|&c| u32::from(c)).collect();
        characters.sort_unstable();
        characters.dedup();
        let mut cmap = Vec::new();
        for v in [0, 1, 3, 10] {
            be16(&mut cmap, v);
        }
        be32(&mut cmap, 12);
        be16(&mut cmap, 12);
        be16(&mut cmap, 0);
        be32(&mut cmap, 16 + 12 * characters.len() as u32);
        be32(&mut cmap, 0);
        be32(&mut cmap, characters.len() as u32);
        for c in characters {
            be32(&mut cmap, c);
            be32(&mut cmap, c);
            be32(&mut cmap, 1);
        }
        let mut glyf = Vec::new();
        for v in [1, -h, -h, h, h, 3, 0] {
            be16(&mut glyf, v);
        }
        glyf.extend_from_slice(&[1, 1, 1, 1]);
        for v in [-h, 2 * h, 0, -2 * h, -h, 0, 2 * h, 0] {
            be16(&mut glyf, v);
        }
        let mut loca = Vec::new();
        for v in [0, 0, n(glyf.len()) / 2] {
            be16(&mut loca, v);
        }
        // The family, its style, its full name and its PostScript name, in
        // Windows' Unicode, US English.
        let postscript: String = family.chars().filter(|c| !c.is_whitespace()).collect();
        let names = [
            (1, family.to_owned()),
            (2, "Regular".to_owned()),
            (4, format!("{family} Regular")),
            (6, format!("{postscript}-Regular")),
        ];
        let mut name = Vec::new();
        let mut strings = Vec::new();
        be16(&mut name, 0);
        be16(&mut name, n(names.len()));
        be16(&mut name, 6 + 12 * n(names.len()));
        for (id, text) in &names {
            let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
            for v in [3, 1, 0x409, *id, n(utf16.len()), n(strings.len())] {
                be16(&mut name, v);
            }
            strings.extend(utf16);
        }
        name.extend(strings);
        let tables = [
            (*b"cmap", cmap),
            (*b"glyf", glyf),
            (*b"head", head),
            (*b"hhea", hhea),
            (*b"hmtx", hmtx),
            (*b"loca", loca),
            (*b"maxp", maxp),
            (*b"name", name),
        ];
        let mut out = Vec::new();
        be32(&mut out, 0x0001_0000);
        for v in [n(tables.len()), 128, 3, 0] {
            be16(&mut out, v);
        }
        let mut offset = 12 + 16 * tables.len();
        let mut body = Vec::new();
        for (tag, data) in &tables {
            let sum = data
                .chunks(4)
                .map(|chunk| {
                    let mut word = [0; 4];
                    word[..chunk.len()].copy_from_slice(chunk);
                    u32::from_be_bytes(word)
                })
                .fold(0u32, u32::wrapping_add);
            out.extend_from_slice(tag);
            be32(&mut out, sum);
            be32(&mut out, offset as u32);
            be32(&mut out, data.len() as u32);
            body.extend_from_slice(data);
            while body.len() % 4 != 0 {
                body.push(0);
            }
            offset = 12 + 16 * tables.len() + body.len();
        }
        out.extend(body);
        out
    }

    /// A stand-in index of fonts written to a folder, saying what it is
    /// asked.
    struct Listed {
        folder: PathBuf,
        families: Vec<(&'static str, &'static str)>,
        aliases: Vec<(&'static str, &'static str)>,
        asked: Arc<Mutex<Vec<String>>>,
    }

    impl Index for Listed {
        fn files_of(&self, family: &str) -> Vec<PathBuf> {
            self.asked.lock().push(format!("family {family}"));
            self.families
                .iter()
                .filter(|(listed, _)| listed.eq_ignore_ascii_case(family))
                .map(|(_, file)| self.folder.join(file))
                .collect()
        }
        fn matched(&self, alias: &str) -> Option<String> {
            self.aliases
                .iter()
                .find(|(listed, _)| *listed == alias)
                .map(|(_, family)| (*family).to_owned())
        }
        fn covering(&mut self, characters: &[char], _: &[String]) -> Vec<Option<PathBuf>> {
            self.asked.lock().push(format!(
                "covering {}",
                characters.iter().collect::<String>()
            ));
            characters
                .iter()
                .map(|&c| {
                    let file = match c {
                        'A'..='Z' => "alpha.ttf",
                        'α'..='ω' => "beta.ttf",
                        _ => return None,
                    };
                    Some(self.folder.join(file))
                })
                .collect()
        }
        fn files(&self) -> Vec<PathBuf> {
            self.families
                .iter()
                .map(|(_, file)| self.folder.join(file))
                .collect()
        }
    }

    /// Two families written to `folder`: Alpha draws the Latin capitals,
    /// Beta the Greek small letters.
    fn write_fonts(folder: &Path) {
        let capitals: Vec<char> = ('A'..='Z').collect();
        let greek: Vec<char> = ('α'..='ω').collect();
        std::fs::write(folder.join("alpha.ttf"), font("Alpha", &capitals)).unwrap();
        std::fs::write(folder.join("beta.ttf"), font("Beta", &greek)).unwrap();
    }

    /// The system's fonts over a stand-in index of two fonts, and what it
    /// is asked.
    fn listed(folder: &Path) -> (&'static SystemFonts, Arc<Mutex<Vec<String>>>) {
        write_fonts(folder);
        let asked = Arc::new(Mutex::new(Vec::new()));
        let index = Listed {
            folder: folder.to_owned(),
            families: vec![("Alpha", "alpha.ttf"), ("Beta", "beta.ttf")],
            aliases: vec![
                ("sans-serif", "Alpha"),
                ("serif", "Alpha"),
                ("monospace", "Beta"),
            ],
            asked: Arc::clone(&asked),
        };
        let fonts = Box::leak(Box::new(SystemFonts::over(Some(Box::new(index)))));
        (fonts, asked)
    }

    fn families_of(read: &Read) -> Vec<String> {
        read.faces
            .iter()
            .filter_map(|&id| read.db.face(id)?.families.first().map(|(f, _)| f.clone()))
            .collect()
    }

    /// Nothing read until asked; a family's files read the first time it
    /// is asked, an alias as the family the index takes it for; a
    /// character's file read once, one no font draws asked once.
    #[test]
    fn system_fonts_are_read_as_they_are_asked() {
        let folder = tempfile::tempdir().unwrap();
        let (fonts, asked) = listed(folder.path());
        assert!(fonts.snapshot().is_empty(), "nothing read as it is made");

        let read = fonts.families(&["Alpha"]);
        assert_eq!(families_of(&read), ["Alpha"]);
        assert_eq!(read.db.len(), 1);
        assert_eq!(fonts.families(&["alpha"]).faces, read.faces, "asked once");
        assert_eq!(*asked.lock(), ["family Alpha"]);

        // An alias is the family the configuration chooses.
        let read = fonts.families(&["sans-serif", "Monospace"]);
        assert_eq!(families_of(&read), ["Alpha", "Beta"]);
        assert_eq!(read.db.family_name(&fontdb::Family::Monospace), "Beta");
        assert_eq!(*asked.lock(), ["family Alpha", "family Beta"]);

        let read = fonts.families(&["Nobody's"]);
        assert!(read.faces.is_empty());

        // A face read keeps its id in every later copy.
        let before = fonts.snapshot();
        let read = fonts.covering(&['γ', 'δ', '\u{10fffd}']);
        assert_eq!(families_of(&read), ["Beta"]);
        for face in before.faces() {
            assert_eq!(
                read.db.face(face.id).map(|f| &f.families),
                Some(&face.families)
            );
        }
        fonts.covering(&['γ', '\u{10fffd}']);
        assert_eq!(
            asked.lock()[3..],
            ["covering γδ\u{10fffd}".to_owned()],
            "each character asked once"
        );
        assert_eq!(fonts.files().len(), 2);
    }

    /// A book's own database takes the system's faces it lacks, once.
    #[test]
    fn system_faces_are_added_to_a_database_of_its_own_once() {
        let folder = tempfile::tempdir().unwrap();
        let (fonts, _) = listed(folder.path());
        let mut own = fonts.snapshot();
        Arc::make_mut(&mut own).load_font_data(font("Book", &['A']));
        let read = fonts.families(&["Alpha", "Beta"]);
        let ids = add_to(&mut own, &read);
        assert_eq!(ids.len(), 2);
        assert_eq!(own.len(), 3);
        assert_eq!(add_to(&mut own, &read), ids, "the same faces, not again");
        assert_eq!(own.len(), 3);
    }

    /// A book's own database takes the faces read for the characters its
    /// faces lack (`page::Fonts::covered`), under ids of its own, once.
    #[test]
    fn faces_read_for_characters_are_added_to_a_database_of_its_own_once() {
        let folder = tempfile::tempdir().unwrap();
        let (fonts, _) = listed(folder.path());
        let mut own = fonts.snapshot();
        Arc::make_mut(&mut own).load_font_data(font("Book", &['A']));
        let read = fonts.covering(&['γ', '\u{10fffd}']);
        let ids = add_to(&mut own, &read);
        assert_eq!(ids.len(), 1);
        assert_eq!(own.face(ids[0]).unwrap().families[0].0, "Beta");
        assert_eq!(own.len(), 2, "the book's face and Beta's");
        assert_eq!(add_to(&mut own, &fonts.covering(&['δ'])), ids);
        assert_eq!(own.len(), 2);
    }

    /// An alias is the family the index takes it for, each of the names
    /// the system gives it; a family that is none is none.
    #[test]
    fn an_alias_is_the_family_the_index_takes_it_for() {
        let folder = tempfile::tempdir().unwrap();
        let (fonts, _) = listed(folder.path());
        assert_eq!(fonts.unalias("sans").as_deref(), Some("Alpha"));
        assert_eq!(fonts.unalias("system-ui").as_deref(), Some("Alpha"));
        assert_eq!(fonts.unalias("mono").as_deref(), Some("Beta"));
        assert_eq!(fonts.unalias("Alpha"), None);
    }

    /// A drawing's text reads the family it names and, for a character
    /// that family lacks, the file the index names.
    #[test]
    fn a_drawing_reads_the_fonts_its_text_asks() {
        let folder = tempfile::tempdir().unwrap();
        let (fonts, asked) = listed(folder.path());
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="40">
            <text x="0" y="30" font-family="Alpha" font-size="20">AB&#x3b3;</text></svg>"#;
        let options = usvg::Options {
            fontdb: fonts.snapshot(),
            font_resolver: fonts.resolver(),
            ..usvg::Options::default()
        };
        let tree = usvg::Tree::from_str(svg, &options).unwrap();
        assert!(tree.root().has_children(), "the text drawn");
        let asked = asked.lock().clone();
        assert!(asked.contains(&"family Alpha".to_owned()), "{asked:?}");
        assert!(asked.contains(&"covering γ".to_owned()), "{asked:?}");
        let names = fonts.snapshot();
        assert!(names.faces().any(|face| face.families[0].0 == "Beta"));
    }

    /// Fontconfig's index over a configuration of its own listing two
    /// fonts: their files by family, the font drawing a character, every
    /// file; nothing for a family or a character it lacks.
    #[cfg(target_os = "linux")]
    #[test]
    fn fontconfig_names_the_files_of_a_family_and_of_a_character() {
        if fontconfig_sys::statics::LIB_RESULT.is_err() {
            eprintln!("skipped: no fontconfig library to open");
            return;
        }
        let folder = tempfile::tempdir().unwrap();
        let fonts = folder.path().join("fonts");
        std::fs::create_dir(&fonts).unwrap();
        write_fonts(&fonts);
        let conf = folder.path().join("fonts.conf");
        std::fs::write(
            &conf,
            format!(
                "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n\
                 <fontconfig><dir>{}</dir><cachedir>{}</cachedir></fontconfig>\n",
                fonts.display(),
                folder.path().join("cache").display(),
            ),
        )
        .unwrap();
        let mut index = fontconfig::Fontconfig::of_file(&conf).expect("its fonts listed");
        assert_eq!(index.files_of("Alpha"), [fonts.join("alpha.ttf")]);
        assert_eq!(index.files_of("beta"), [fonts.join("beta.ttf")]);
        assert!(index.files_of("Nobody's").is_empty());
        assert_eq!(
            index.covering(&['β', 'Q', 'γ', '\u{10fffd}'], &["en-US".to_owned()]),
            [
                Some(fonts.join("beta.ttf")),
                Some(fonts.join("alpha.ttf")),
                Some(fonts.join("beta.ttf")),
                None
            ]
        );
        assert_eq!(
            index.files(),
            [fonts.join("alpha.ttf"), fonts.join("beta.ttf")]
        );
        // However many characters are asked, the fonts are ranked once for
        // each language they are asked in, not once a character (a ranking
        // scores every font of the system, milliseconds each where
        // thousands are installed): above, in English, and in Greek for
        // the Greek letters; ten thousand characters none draws, in
        // English, rank nothing more; a Latin letter in French ranks French.
        assert_eq!(index.ranked(), [c"el", c"en-us"]);
        let unseen: Vec<char> = (0xf0000..0xf2710).filter_map(char::from_u32).collect();
        assert_eq!(unseen.len(), 10_000);
        let found = index.covering(&unseen, &["en-US".to_owned()]);
        assert!(found.iter().all(Option::is_none));
        assert_eq!(index.ranked(), [c"el", c"en-us"]);
        assert_eq!(
            index.covering(&['α', 'Q'], &["fr-FR".to_owned()]),
            [Some(fonts.join("beta.ttf")), Some(fonts.join("alpha.ttf"))]
        );
        assert_eq!(index.ranked(), [c"el", c"en-us", c"fr-fr"]);
        assert!(index.matched("sans-serif").is_some());
        assert_eq!(fontconfig::language_tag("fr-FR"), "fr-fr");
        assert_eq!(fontconfig::language_tag("zh-Hant-TW"), "zh-hant-tw");
    }
}
