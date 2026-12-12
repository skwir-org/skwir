//! `cleaners.similar_pictures {root?, pane?, distance?}`: pictures below a
//! folder that look alike (ADR-095, 7), each group's best kept and the
//! others offered for the trash, each marked unsure.
//!
//! A picture is told by its type (`mime::Kind::Image`, the desktop's
//! database), never by a list of extensions; anything else below the root
//! is never asked. Its looks are a 64-bit perceptual hash, a field another
//! plugin reads from its thumbnail (`keys::PHASH`, through `App::fields`,
//! kept on disk by the file's identity: a picture hashed once is not read
//! again; read in bulk, `Fields::answer_all_in_bulk`, never held in the
//! fields' memory).
//! Two pictures look alike where their hashes differ in at most `distance`
//! bits ([`DISTANCE`] by default, measured: resized, re-encoded as a
//! coarser JPEG, slightly cropped or brightened copies within it, other
//! pictures beyond; `docs/STATUS-LOG.md`, 2026-12-08). They are grouped
//! without comparing each with each (`alike`): the best picture of a group
//! is kept (the most pixels, then the one modified first, then the
//! shortest path), and every other one in it looks like that one, never
//! only like another one taken (no chain from a picture to an unlike one).
//!
//! Looking alike is not being the same: each step is marked unsure (a
//! confidence under one, the plan's threshold one, the closer the surer)
//! and starts left out in the review (`Plan::leaving_unsure_out`): the
//! user checks what goes. A file with several names (hard links) is
//! one picture, never alike to itself; where it goes, every name of it
//! below the root goes. A picture that could not be read (no thumbnail
//! made of it) or of one color (no looks to compare) is left out, and the
//! note says how many. Where nothing reads the looks (the Index plugin
//! off), the command says so before anything is walked.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::Deserialize;
use skwir_core::app::App;
use skwir_core::cancel::CancelToken;
use skwir_core::command::Topic;
use skwir_core::entry::{Entry, FileId, Value, keys};
use skwir_core::fields::{self, Fields};
use skwir_core::op::{AsSeen, EntryRef, Look, Operation, Plan, Seen, StepMark, Trash};
use skwir_core::os_path::PathArg;
use skwir_core::task::Task;
use skwir_core::words;
use skwir_core::words::{Name, Words};
use skwir_core::workspace::PaneId;
use skwir_platform::mime::{self, Kind};

use crate::alike::{self, Alike};
use crate::duplicates::Found;
use crate::walk::{self, Met, Scope, Stats};

#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct Args {
    /// The folder looked through, with everything below it; the pane's
    /// folder when omitted.
    #[serde(default)]
    root: Option<PathArg>,
    /// The pane whose folder is looked through when `root` is omitted; the
    /// active pane when omitted.
    #[serde(default)]
    pane: Option<PaneId>,
    /// In how many of the 64 bits of their looks two pictures may differ
    /// and still look alike: 0 (alike to the bit) to 16; 10 when omitted.
    #[serde(default)]
    distance: Option<u32>,
}

/// The command's name.
const NAME: &str = "cleaners.similar_pictures";

/// In how many bits two pictures' looks may differ by default, measured
/// on 48 synthetic pictures of six kinds (shapes, gradients, plasma,
/// blobs, pages of text, scenes) and 16 variants of each
/// (`docs/STATUS-LOG.md`, 2026-12-08). Within it: 45 or 46 of the 48
/// copies resized (a quarter to one and a half) or saved again as a JPEG
/// of quality 70; 43 to 45 at quality 60 or 50, brightened, contrasted,
/// saturated or made lighter in their middle tones; 44 cropped by 2 %, 14
/// to 20 by 5 %. Most copies missed, crops aside, are of smooth gradients,
/// whose looks are mostly noise. None of 325,992 pairs of unrelated
/// pictures is within it (at 12, a pair of smooth gradients). Looks
/// differ in an even number of bits: 11 finds what 10 does. Not a
/// setting: a script or an agent asks another (`distance`).
pub(crate) const DISTANCE: u32 = 10;

/// The most bits a distance may say: beyond, unrelated pictures are taken
/// for alike (two at random differ in 32 bits, give or take 4), and a look
/// through costs more than it finds.
pub(crate) const MOST: u32 = 16;

pub(crate) fn register(app: &App, lifetime: &CancelToken, scans: &crate::Scans) {
    let (lifetime, scans) = (lifetime.clone(), scans.clone());
    app.commands
        .register::<Args, _>(
            crate::ID,
            Topic::Files,
            NAME,
            words!(
                cleaners_similar = "Find similar pictures to trash",
                note = "A command's title (the palette, F1's list): look below a folder for pictures that look alike (resized or re-encoded copies), and offer to put all but the best of each group in the trash."
            ),
            words!(
                cleaners_similar_description = "Pictures below a folder that look alike, by a hash of their looks read from their thumbnails: resized, re-encoded or lightly edited copies. Of each group the one with the most pixels is kept, then the one modified first; the others are offered for the trash, each marked unsure and left out until checked in the review (plan, reviewed). Hard links are one file. distance (0 to 16, 10 when omitted) is in how many of 64 bits two pictures may differ",
                note = "What the command Find similar pictures to trash does, read by agents and in F1's list of actions. distance is the argument's name, as written."
            ),
            move |args, app| {
                // Looks are read by another plugin: none on, none is
                // alike, and nothing is walked.
                anyhow::ensure!(
                    app.fields.knows(keys::PHASH),
                    words!(
                        cleaners_similar_no_looks = "Similar pictures are told by their looks, which the Index plugin reads, and it is off: turn it on in Settings, Plugins",
                        note = "An error: similar pictures were asked for, and no plugin reads what pictures look like (a hash of their thumbnails): Index, a plugin's name, is off. Settings, Plugins is where it is turned on."
                    )
                );
                let distance = args.distance.unwrap_or(DISTANCE);
                anyhow::ensure!(
                    distance <= MOST,
                    words!(
                        cleaners_similar_too_far = "distance is at most { $most }",
                        most = MOST,
                        note = "An error said to an agent or a script that asked for similar pictures with too large a distance: distance is the argument's name, as written; most: the largest allowed."
                    )
                );
                let root = crate::root_of(app, args.root, args.pane)?;
                let scope = Scope {
                    left_out: app.left_out(),
                    privacy: app.privacy(),
                    remote: false,
                };
                let fields = Arc::clone(&app.fields);
                crate::planned(
                    app,
                    &lifetime,
                    &scans,
                    crate::Cleaner {
                        command: NAME,
                        folder: Box::new(move || Ok(root)),
                        title: working,
                        make: Box::new(move |root, task, remote| {
                            plan(&fields, &scope.reached(remote), root, distance, task)
                        }),
                    },
                )
            },
        )
        .plans();
}

/// What the pictures below a root came to.
#[derive(Debug, Default)]
pub(crate) struct Pictures {
    /// Each picture (a file): the names it has below the root (indices
    /// into what was found), the one asked first.
    pub files: Vec<Vec<usize>>,
    /// Each group, by its files: the one kept, the others with how many
    /// bits their looks are from its.
    pub groups: Vec<Alike>,
    /// The pixels of the pictures ranked, where read.
    pub pixels: HashMap<usize, u64>,
    /// Pictures whose looks could not be read.
    pub unread: usize,
    /// Pictures of one color: no looks to compare.
    pub plain: usize,
}

/// Whether `entry`, a file the walk met, is a picture by its type.
fn is_picture(entry: &Entry) -> bool {
    mime::of_entry(entry).is_some_and(|mime| mime::is_kind(&mime, Kind::Image))
}

/// The plan of `root`'s similar pictures, `task` saying how far the
/// looks were read. In `root`'s lane.
fn plan(
    fields: &Fields,
    scope: &Scope,
    root: &Path,
    distance: u32,
    task: &Task,
) -> anyhow::Result<Plan> {
    let cancel = task.cancel_token();
    let mut found: Vec<Found> = Vec::new();
    let stats = Stats {
        files: true,
        folders: false,
    };
    walk::walk(scope, root, stats, cancel, &mut |met| {
        if let Met::File { path, entry } = met
            && is_picture(&entry)
            && let Some(identity) = fields::identity_of_entry(&entry)
            && let Some(look) = Look::of(&entry)
        {
            found.push(Found {
                path,
                identity,
                only_name: entry.is_only_name(),
                look,
            });
        }
    })?;
    let pictures = pictures(
        &found,
        distance,
        |name| {
            // Every picture below the root, once: kept on disk, never in
            // the fields' memory.
            let looks = fields
                .answer_all_in_bulk(&[keys::PHASH], &name.path, Some(name.identity), cancel)
                .pop()
                .flatten();
            walk::read_on();
            looks
        },
        |name| {
            let pixels = pixels_of(fields, name, cancel);
            walk::read_on();
            pixels
        },
        cancel,
        &|fraction| task.went(fraction),
    )?;
    plan_of(root, &found, &pictures)
}

/// The pixels of the picture `name`, from its header: as an order asks
/// them (`keys::DIMENSIONS`, kept by the file), else read here; 0 where
/// neither says.
fn pixels_of(fields: &Fields, name: &Found, cancel: &CancelToken) -> u64 {
    let said = fields
        .answer_all_in_bulk(&[keys::DIMENSIONS], &name.path, Some(name.identity), cancel)
        .pop()
        .flatten()
        .flatten();
    let sides = match said {
        Some(Value::List(sides)) => match sides.as_slice() {
            [width, height] => width.as_u64().zip(height.as_u64()),
            _ => None,
        },
        _ => None,
    };
    sides
        .or_else(|| skwir_platform::facts::dimensions(&name.path))
        .map_or(0, |(width, height)| width.saturating_mul(height))
}

/// The pictures among `found` (names, each of a picture) grouped by their
/// looks: `looks` asked once a file (its first name; `Some(None)` for a
/// picture of one color, `None` where not read), `pixels` only of the files
/// that look like another (to rank them), `went` told how far the looks
/// went.
///
/// # Errors
/// When `cancel` stops it.
// An answer told from none, as `Fields::answer_all` says them.
#[allow(clippy::option_option)]
pub(crate) fn pictures(
    found: &[Found],
    distance: u32,
    mut looks: impl FnMut(&Found) -> Option<Option<Value>>,
    mut pixels: impl FnMut(&Found) -> u64,
    cancel: &CancelToken,
    went: &dyn Fn(f64),
) -> anyhow::Result<Pictures> {
    let mut out = Pictures::default();
    // Names by file: hard links are one picture.
    let mut of_file: HashMap<FileId, usize> = HashMap::new();
    for (index, name) in found.iter().enumerate() {
        let at = *of_file.entry(name.identity.0).or_insert_with(|| {
            out.files.push(Vec::new());
            out.files.len() - 1
        });
        out.files[at].push(index);
    }
    for names in &mut out.files {
        names.sort_unstable_by(|a, b| found[*a].order().cmp(&found[*b].order()));
    }
    // The looks of each file, its first name asked: the files read, and
    // their looks.
    let mut looked: Vec<usize> = Vec::new();
    let mut hashes: Vec<u64> = Vec::new();
    for (at, names) in out.files.iter().enumerate() {
        anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
        match looks(&found[names[0]]) {
            Some(Some(value)) => match value.as_u64() {
                Some(hash) => {
                    looked.push(at);
                    hashes.push(hash);
                }
                None => out.unread += 1,
            },
            Some(None) => out.plain += 1,
            None => out.unread += 1,
        }
        #[allow(clippy::cast_precision_loss)] // A fraction shown.
        went((at + 1) as f64 / out.files.len() as f64);
    }
    let first = |file: usize| &found[out.files[looked[file]][0]];
    let mut read: HashMap<usize, u64> = HashMap::new();
    let groups = alike::group(
        &hashes,
        distance,
        |mut alike| {
            for &file in &alike {
                anyhow::ensure!(!cancel.is_cancelled(), walk::cancelled());
                read.insert(file, pixels(first(file)));
            }
            // The most pixels, then the one modified first, then the
            // shortest path: the same at every run.
            alike.sort_unstable_by(|a, b| {
                let (pa, pb) = (read[a], read[b]);
                let (na, nb) = (first(*a), first(*b));
                pb.cmp(&pa)
                    .then(na.modified().cmp(&nb.modified()))
                    .then(na.order().cmp(&nb.order()))
            });
            Ok(alike)
        },
        cancel,
    )?;
    // By the files found, not the files read.
    out.groups = groups
        .into_iter()
        .map(|group| Alike {
            kept: looked[group.kept],
            others: group
                .others
                .into_iter()
                .map(|(file, apart)| (looked[file], apart))
                .collect(),
        })
        .collect();
    out.groups.sort_unstable_by(|a, b| {
        let (ka, kb) = (&found[out.files[a.kept][0]], &found[out.files[b.kept][0]]);
        ka.path.cmp(&kb.path)
    });
    out.pixels = read
        .into_iter()
        .map(|(file, pixels)| (looked[file], pixels))
        .collect();
    Ok(out)
}

/// How sure a step is that its picture is one the user would let go, by
/// how many bits its looks are from the kept one's: under one always (the
/// same looks are not the same picture), from 32/33 for none down to a
/// half near 16; two pictures at random differ in 32.
fn confidence(apart: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)] // At most 64.
    let apart = apart as f32;
    1.0 - (apart + 1.0) / 33.0
}

/// The plan of the groups found, or why there is none.
///
/// # Errors
/// When no group was found: what was left out said.
pub(crate) fn plan_of(root: &Path, found: &[Found], pictures: &Pictures) -> anyhow::Result<Plan> {
    let mut steps: Vec<Box<dyn Operation>> = Vec::new();
    for group in &pictures.groups {
        let kept = &found[pictures.files[group.kept][0]];
        let kept_pixels = pictures.pixels.get(&group.kept).copied().unwrap_or(0);
        let mut taken: Vec<(usize, u32, u64)> = group
            .others
            .iter()
            .flat_map(|&(file, apart)| {
                let pixels = pictures.pixels.get(&file).copied().unwrap_or(0);
                pictures.files[file]
                    .iter()
                    .map(move |&name| (name, apart, pixels))
            })
            .collect();
        taken.sort_unstable_by(|a, b| found[a.0].path.cmp(&found[b.0].path));
        for (index, apart, pixels) in taken {
            let name = &found[index];
            let trash = Trash {
                entry: EntryRef::new(name.identity.0, name.path.clone())
                    .with_only_name(name.only_name),
            };
            // Held to what was seen of it and of the one kept: one edited
            // since, or the one kept gone, and its step is left out.
            let seen = Seen::new()
                .with(name.path.clone(), name.look)
                .with(kept.path.clone(), kept.look);
            let reason = if kept_pixels > pixels {
                words!(
                    cleaners_similar_mark_larger =
                        "Looks like { $kept }, which is kept: it has more pixels",
                    kept = below(root, kept),
                    note = "Said under a step of the review of a plan putting pictures that look alike in the trash: why this picture goes. kept: the picture kept, by its path below the folder looked through."
                )
            } else if kept.modified() < name.modified() {
                words!(
                    cleaners_similar_mark_older =
                        "Looks like { $kept }, which is kept: it was modified first",
                    kept = below(root, kept),
                    note = "Said under a step of the review of a plan putting pictures that look alike in the trash: why this picture goes, the kept one having as many pixels. kept: the picture kept, by its path below the folder looked through."
                )
            } else {
                words!(
                    cleaners_similar_mark = "Looks like { $kept }, which is kept",
                    kept = below(root, kept),
                    note = "Said under a step of the review of a plan putting pictures that look alike in the trash: why this picture goes. kept: the picture kept, by its path below the folder looked through."
                )
            };
            let mark = StepMark::new(confidence(apart), reason);
            steps.push(Box::new(AsSeen::new(trash, seen).marked(mark)));
        }
    }
    if steps.is_empty() {
        anyhow::bail!(match pictures.unread {
            0 => words!(
                cleaners_similar_none = "no similar pictures below { $root }",
                root = root,
                note = "An error: a search for pictures that look alike found none. root: the folder looked through."
            ),
            unread => words!(
                cleaners_similar_none_unread = "{ $count ->
                    [one] no similar pictures below { $root }; { $count } picture could not be read
                   *[other] no similar pictures below { $root }; { $count } pictures could not be read
                }",
                root = root,
                count = unread,
                note = "An error: a search for pictures that look alike found none, but could not read some pictures (no thumbnail could be made of them). root: the folder looked through; count: how many pictures."
            ),
        });
    }
    let kept: Vec<&Path> = pictures
        .groups
        .iter()
        .map(|group| found[pictures.files[group.kept][0]].path.as_path())
        .collect();
    let mut sentences = vec![words!(
        cleaners_similar_kept = "{ $groups ->
            [one] Of pictures that look alike, the one with the most pixels is kept, then the one modified first: { $kept }.
           *[other] Of each group of pictures that look alike, the one with the most pixels is kept, then the one modified first: { $kept }.
        }",
        groups = kept.len(),
        kept = crate::some_of(root, &kept),
        note = "Said in the review of a plan putting pictures that look alike in the trash: which pictures stay. groups: how many groups of pictures; kept: the pictures kept, by their paths below the folder looked through."
    )];
    if pictures.unread > 0 {
        sentences.push(words!(
            cleaners_similar_unread = "{ $count ->
                [one] { $count } picture could not be read, and is left out.
               *[other] { $count } pictures could not be read, and are left out.
            }",
            count = pictures.unread,
            note = "Said in the review of a plan putting pictures that look alike in the trash: pictures whose looks could not be read (no thumbnail could be made of them)."
        ));
    }
    if pictures.plain > 0 {
        sentences.push(words!(
            cleaners_similar_plain = "{ $count ->
                [one] { $count } picture of one color is left out: it has no looks to compare.
               *[other] { $count } pictures of one color are left out: they have no looks to compare.
            }",
            count = pictures.plain,
            note = "Said in the review of a plan putting pictures that look alike in the trash: pictures of a single color (blank) are never taken as alike."
        ));
    }
    // Every step unsure, starting left out: looking alike is never knowing.
    let plan = Plan::with_steps(title(steps.len()), steps)
        .titled_by(title)
        .with_threshold(1.0)
        .leaving_unsure_out();
    Ok(match crate::note_of(sentences) {
        Some(note) => plan.with_note(note),
        None => plan,
    })
}

/// The path of `name` below `root`, as a step's reason says it.
fn below<'a>(root: &Path, name: &'a Found) -> &'a Path {
    name.path.strip_prefix(root).unwrap_or(&name.path)
}

fn title(count: usize) -> Words {
    words!(
        cleaners_similar_title = "{ $count ->
            [one] move { $count } similar picture to the trash
           *[other] move { $count } similar pictures to the trash
        }",
        count = count,
        note = "An action's title: putting pictures that look like others kept in the trash. Begins in lower case: said inside other words too (undo move 3 similar pictures to the trash)."
    )
}

/// What Activity says while similar pictures are looked for below `root`.
fn working(root: &Path) -> Words {
    words!(
        cleaners_similar_working = "Find similar pictures in { $folder }",
        folder = Name::of(root),
        note = "What the window's Activity panel says while pictures that look alike are looked for, below a folder: folder is its name."
    )
}
