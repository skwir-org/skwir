//! A plan proposed for review keeps what was seen of the files its steps
//! act on (`op::seen`, ADR-095 amended): applied later, a step whose file
//! changed since is left out and said so, the rest applies, and Undo takes
//! back only what applied. A user's own plan, applied as asked, is not
//! held to anything.

mod common;

use std::fs::{File, FileTimes};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::*;
use skwir_core::Plan;
use skwir_core::op::{EntryRef, Rename, StepStatus, Verdict};
use skwir_core::words::Words;

/// A plan renaming each of `paths` to its name with `renamed ` before it.
fn renames(paths: &[PathBuf]) -> Plan {
    let mut plan = Plan::new(Words::as_written("rename them"));
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy();
        plan.push(Rename {
            entry: EntryRef::from_path(path).expect("there"),
            new_name: format!("renamed {name}").into(),
        });
    }
    plan
}

fn renamed(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap().to_string_lossy();
    path.with_file_name(format!("renamed {name}"))
}

/// `path`'s times both set `ago` back (a time set alone reads as a write
/// to inotify, AGENTS.md).
fn dated(path: &Path, ago: Duration) {
    let at = SystemTime::now() - ago;
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_times(FileTimes::new().set_accessed(at).set_modified(at))
        .unwrap();
}

fn said(verdict: &Verdict) -> Vec<String> {
    match verdict {
        Verdict::Applied { said, .. } => said.iter().map(Words::english).collect(),
        Verdict::Dismissed => Vec::new(),
    }
}

/// A file edited between the proposal and Apply is left out, and said so;
/// those unchanged apply; Undo takes back what applied, nothing else.
#[test]
fn a_file_changed_since_its_plan_was_proposed_is_left_out_and_said() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("it's a “review”");
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<PathBuf> = ["as it was.txt", "édité ensuite.txt", "also  unchanged"]
        .iter()
        .map(|name| dir.join(name))
        .collect();
    for path in &paths {
        std::fs::write(path, b"as proposed").unwrap();
        dated(path, Duration::from_secs(3600));
    }
    let verdict = app.propose_awaiting(renames(&paths));
    // Seen where it was proposed: this thread may read.
    let proposed = app.take_proposals();
    assert_eq!(proposed.len(), 1);
    let plan = proposed.into_iter().next().unwrap();
    assert!(plan.steps.iter().all(|step| step.seen().is_some()));

    // Edited after it was proposed, to the same length: its time tells.
    std::fs::write(&paths[1], b"as EDITED!!").unwrap();
    // The review shows it left out already, where it stands.
    let reviewed = plan.reviewed(&app.companions);
    assert_eq!(reviewed.origins, [0, 1, 2]);
    let statuses: Vec<_> = reviewed.diff.steps.iter().map(|(_, s)| s.clone()).collect();
    assert!(matches!(statuses[0], StepStatus::Pending { .. }));
    assert!(
        matches!(&statuses[1], StepStatus::LeftOut { reason }
            if reason.english() == "“édité ensuite.txt” changed since the plan was made"),
        "{statuses:?}"
    );
    assert!(matches!(statuses[2], StepStatus::Pending { .. }));

    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(
            verdict,
            Verdict::Applied {
                applied: 2,
                error: None,
                cancelled: false,
                ..
            }
        ),
        "{verdict:?}"
    );
    assert_eq!(
        said(&verdict),
        ["Left out: “édité ensuite.txt” changed since the plan was made"]
    );
    assert!(renamed(&paths[0]).exists() && !paths[0].exists());
    assert!(paths[1].exists() && !renamed(&paths[1]).exists());
    assert!(renamed(&paths[2]).exists() && !paths[2].exists());

    let undone = app.executor.undo_blocking(app.lifetime()).expect("an undo");
    assert_eq!(undone.error, None);
    assert_eq!(undone.applied, 2);
    for path in &paths {
        assert!(path.exists(), "{}", path.display());
    }
    assert_eq!(std::fs::read(&paths[1]).unwrap(), b"as EDITED!!");
}

/// Gone, another file under its name, or changed: each is left out, and
/// several are counted; a plan all of whose steps are left out applies
/// nothing, fails nothing, and says why.
#[test]
fn gone_replaced_or_changed_each_is_left_out() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("three ways");
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<PathBuf> = ["gone", "replaced", "touched"]
        .iter()
        .map(|name| dir.join(name))
        .collect();
    for path in &paths {
        std::fs::write(path, b"same").unwrap();
        dated(path, Duration::from_secs(7200));
    }
    let verdict = app.propose_awaiting(renames(&paths));
    let plan = app.take_proposals().pop().expect("proposed");
    std::fs::remove_file(&paths[0]).unwrap();
    // Another file of the same bytes and time put in its place.
    let other = dir.join("another");
    std::fs::write(&other, b"same").unwrap();
    let at = std::fs::metadata(&paths[1]).unwrap().modified().unwrap();
    File::options()
        .write(true)
        .open(&other)
        .unwrap()
        .set_times(FileTimes::new().set_accessed(at).set_modified(at))
        .unwrap();
    std::fs::rename(&other, &paths[1]).unwrap();
    dated(&paths[2], Duration::from_secs(60));

    let reasons: Vec<String> = plan
        .reviewed(&app.companions)
        .diff
        .steps
        .iter()
        .map(|(_, status)| match status {
            StepStatus::LeftOut { reason } => reason.english(),
            other => panic!("not left out: {other:?}"),
        })
        .collect();
    assert_eq!(
        reasons,
        [
            "“gone” is not there any more",
            "“replaced” is now another file",
            "“touched” changed since the plan was made",
        ]
    );

    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(
            verdict,
            Verdict::Applied {
                applied: 0,
                error: None,
                cancelled: false,
                ..
            }
        ),
        "{verdict:?}"
    );
    assert_eq!(
        said(&verdict),
        ["3 steps left out: what they act on changed since the plan was made"]
    );
    assert!(paths[1].exists() && paths[2].exists());
    assert!(!renamed(&paths[1]).exists() && !renamed(&paths[2]).exists());
}

/// A user's own plan, applied as it is asked, is not held to what was seen
/// of its files: only a plan proposed for review is.
#[test]
fn a_plan_applied_as_asked_is_not_held() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("asked");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.txt");
    std::fs::write(&path, b"before").unwrap();
    let plan = renames(std::slice::from_ref(&path));
    assert!(plan.steps.iter().all(|step| step.seen().is_none()));
    std::fs::write(&path, b"edited since").unwrap();
    let done = apply(&app, &plan);
    assert_eq!((done.applied, done.left_out), (1, 0));
    assert!(renamed(&path).exists());
}

/// A step that fails the first time it applies and does nothing after: what
/// stops a run for Retry (a server not answering).
#[derive(Clone, Debug)]
struct FailsOnce {
    at: PathBuf,
    failed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl skwir_core::op::Operation for FailsOnce {
    fn kind(&self) -> &'static str {
        "test_fails_once"
    }
    fn args(&self) -> serde_json::Value {
        serde_json::Value::Null
    }
    fn describe(&self) -> skwir_core::op::Change {
        // Made, it acts on nothing there yet: nothing of it is seen.
        skwir_core::op::Change::Create {
            path: self.at.clone(),
            directory: false,
            words: None,
        }
    }
    fn check(&self, _: &skwir_core::op::StepContext) -> StepStatus {
        StepStatus::Pending { reversible: true }
    }
    fn apply(
        &self,
        _: &skwir_core::op::StepContext,
    ) -> anyhow::Result<Option<Box<dyn skwir_core::op::Operation>>> {
        if self.failed.swap(true, std::sync::atomic::Ordering::SeqCst) {
            Ok(None)
        } else {
            anyhow::bail!("the server did not answer")
        }
    }
    fn clone_box(&self) -> Box<dyn skwir_core::op::Operation> {
        Box::new(self.clone())
    }
}

/// A retry continues the action applied (ADR-080, 9): it is not held to
/// what was seen again, which the stopped run's own first steps changed (a
/// file moved into the folder a later step renames).
#[test]
fn a_retry_is_not_held_to_what_was_seen() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let root = tmp.path().join("retried ‘plan’");
    let folder = root.join("Archive");
    std::fs::create_dir_all(&folder).unwrap();
    let file = root.join("a.txt");
    std::fs::write(&file, b"a").unwrap();
    let mut plan = Plan::new(Words::as_written("move, then rename"));
    plan.push(skwir_core::op::Move::new(
        EntryRef::from_path(&file).unwrap(),
        folder.clone(),
    ));
    plan.push(FailsOnce {
        at: root.join("never made"),
        failed: std::sync::Arc::default(),
    });
    plan.push(Rename {
        entry: EntryRef::from_path(&folder).unwrap(),
        new_name: "Archive 2025".into(),
    });
    let verdict = app.propose_awaiting(plan);
    let plan = app.take_proposals().pop().expect("proposed");
    assert!(plan.steps[2].seen().is_some(), "the folder was seen");
    let id = plan.id;
    let first = app.executor.execute_blocking(&plan, app.lifetime());
    assert!(first.error.is_some(), "stopped by its second step");
    assert_eq!((first.applied, first.left_out), (1, 0));
    assert!(folder.join("a.txt").exists());
    drop(verdict);
    let retried = app
        .executor
        .retry_blocking(id, app.lifetime())
        .expect("kept for Retry");
    assert_eq!(retried.error, None);
    assert_eq!((retried.applied, retried.left_out), (2, 0));
    assert!(root.join("Archive 2025/a.txt").exists());
}

/// A link is its own file alone: what it leads to growing since leaves its
/// step as it was.
#[cfg(unix)]
#[test]
fn a_link_is_held_to_itself_not_to_what_it_leads_to() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("linked");
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("growing.log");
    std::fs::write(&log, b"one line\n").unwrap();
    let link = dir.join("to the log");
    std::os::unix::fs::symlink(&log, &link).unwrap();
    let verdict = app.propose_awaiting(renames(std::slice::from_ref(&link)));
    let plan = app.take_proposals().pop().expect("proposed");
    std::fs::write(&log, b"one line\nand another, later\n").unwrap();
    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(verdict, Verdict::Applied { applied: 1, .. }),
        "{verdict:?}"
    );
    assert!(said(&verdict).is_empty(), "{:?}", said(&verdict));
    assert!(renamed(&link).is_symlink());
}

/// "rename N files", as a maker titles a plan by its count.
fn renames_title(count: usize) -> Words {
    Words::as_written(format!("rename {count} files"))
}

/// What was left out, by the user in the review or as the run began, is
/// told whoever waits, each by its file, why and who; the title counts
/// what is applied, in the History too.
#[test]
fn whoever_waits_hears_what_was_left_out_and_the_title_counts_what_applied() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("told ‘why’");
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<PathBuf> = ["kept.txt", "unchecked.txt", "edited.txt"]
        .iter()
        .map(|name| dir.join(name))
        .collect();
    for path in &paths {
        std::fs::write(path, b"as proposed").unwrap();
        dated(path, Duration::from_secs(3600));
    }
    let plan = renames(&paths).titled_by(renames_title);
    assert_eq!(plan.title.english(), "rename 3 files");
    let verdict = app.propose_awaiting(plan);
    let plan = app.take_proposals().pop().expect("proposed");
    // The user unchecks the second; the third is edited before Apply.
    let plan = plan.keeping(&[true, false, true]);
    assert_eq!(plan.title.english(), "rename 2 files");
    std::fs::write(&paths[2], b"as edited since").unwrap();
    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    let Verdict::Applied {
        applied, left_out, ..
    } = &verdict
    else {
        panic!("dismissed");
    };
    assert_eq!(*applied, 1);
    let told: Vec<_> = left_out
        .iter()
        .map(|left| (left.path.clone(), left.reason.english(), left.by_user))
        .collect();
    assert_eq!(
        told,
        [
            (paths[1].clone(), "left out in the review".to_owned(), true),
            (
                paths[2].clone(),
                "“edited.txt” changed since the plan was made".to_owned(),
                false
            ),
        ]
    );
    // What an agent reads.
    let json = serde_json::to_value(&verdict).unwrap();
    assert_eq!(json["left_out"][0]["by_user"], true, "{json}");
    let undone = app.executor.undo_blocking(app.lifetime()).expect("an undo");
    assert_eq!(
        undone.entry_title.map(|title| title.english()).as_deref(),
        Some("rename 1 files")
    );
}

/// What cannot be read now is not vouched for, and is said so: neither
/// gone nor changed.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_now_is_left_out_as_unread() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("locked ‘later’");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("inside.txt");
    std::fs::write(&path, b"x").unwrap();
    app.propose(renames(std::slice::from_ref(&path)));
    let plan = app.take_proposals().pop().expect("proposed");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o000)).unwrap();
    let reviewed = plan.reviewed(&app.companions);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let reasons: Vec<_> = reviewed
        .diff
        .steps
        .iter()
        .map(|(_, status)| match status {
            StepStatus::LeftOut { reason } => reason.english(),
            other => panic!("not left out: {other:?}"),
        })
        .collect();
    assert_eq!(reasons, ["“inside.txt” could not be read"]);
}

/// A plan deleting each of `paths` for good.
fn deletes(paths: &[PathBuf]) -> Plan {
    let mut plan = Plan::new(Words::as_written("delete them for good"));
    for path in paths {
        plan.push(skwir_core::op::Delete {
            entry: EntryRef::from_path(path).expect("there"),
        });
    }
    plan
}

/// A folder at `root` holding files two folders deep, its own entry dated
/// an hour back; its deepest file returned.
fn deep_folder(root: &Path) -> PathBuf {
    let deep = root.join("it's “deep”/Ünïcödé");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(root.join("top.txt"), b"top").unwrap();
    let file = deep.join("notes  .txt");
    std::fs::write(&file, b"as reviewed").unwrap();
    file
}

/// A folder deleted for good by a reviewed plan is held to what is deeper
/// in it, not to its own entry alone: a file saved two folders down after
/// the plan was seen leaves it out as the step applies, nothing of it
/// deleted, said so and told whoever waits; the other folder goes.
#[test]
fn a_folder_deleted_for_good_is_held_to_what_was_saved_deeper() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("reviewed ‘deletion’");
    let (kept, gone) = (dir.join("kept folder"), dir.join("gone folder"));
    let deep = deep_folder(&kept);
    deep_folder(&gone);
    let verdict = app.propose_awaiting(deletes(&[kept.clone(), gone.clone()]));
    let plan = app.take_proposals().pop().expect("proposed");
    assert!(plan.steps.iter().all(|step| step.seen().is_some()));

    // Saved deeper: the folder's own entry is as it was.
    let saved = deep.with_file_name("saved since.txt");
    std::fs::write(&saved, b"new work").unwrap();
    let statuses: Vec<_> = plan
        .reviewed(&app.companions)
        .diff
        .steps
        .iter()
        .map(|(_, status)| status.clone())
        .collect();
    assert!(
        statuses
            .iter()
            .all(|status| matches!(status, StepStatus::Pending { .. })),
        "its own entry unchanged, the review shows it pending: {statuses:?}"
    );

    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    let Verdict::Applied {
        applied,
        error,
        left_out,
        ..
    } = &verdict
    else {
        panic!("dismissed");
    };
    assert_eq!((*applied, error), (1, &None), "{verdict:?}");
    assert_eq!(
        said(&verdict),
        ["Left out: “kept folder” changed since the plan was made"]
    );
    let told: Vec<_> = left_out
        .iter()
        .map(|left| (left.path.clone(), left.reason.english(), left.by_user))
        .collect();
    assert_eq!(
        told,
        [(
            kept.clone(),
            "“kept folder” changed since the plan was made".to_owned(),
            false
        )]
    );
    assert_eq!(std::fs::read(&deep).unwrap(), b"as reviewed");
    assert_eq!(std::fs::read(&saved).unwrap(), b"new work");
    assert!(kept.join("top.txt").exists());
    assert!(!gone.exists());
}

/// A file written deeper since, to the same length, leaves its folder out
/// too: a plan of that step alone applies nothing, fails nothing, says why.
#[test]
fn a_folder_with_a_file_written_deeper_is_left_out() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let folder = tmp.path().join("written deeper");
    let deep = deep_folder(&folder);
    dated(&deep, Duration::from_secs(3600));
    let verdict = app.propose_awaiting(deletes(std::slice::from_ref(&folder)));
    let plan = app.take_proposals().pop().expect("proposed");
    std::fs::write(&deep, b"as REVIEWED").unwrap();
    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(
            verdict,
            Verdict::Applied {
                applied: 0,
                error: None,
                cancelled: false,
                ..
            }
        ),
        "{verdict:?}"
    );
    assert_eq!(
        said(&verdict),
        ["Left out: “written deeper” changed since the plan was made"]
    );
    assert_eq!(std::fs::read(&deep).unwrap(), b"as REVIEWED");
}

/// A folder nothing changed in since it was seen is deleted whole; a link
/// in it is deleted as a link, what it leads to left as it was.
#[test]
fn a_folder_nothing_changed_in_is_deleted_whole() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let folder = tmp.path().join("unchanged");
    deep_folder(&folder);
    let elsewhere = tmp.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("led to.txt"), b"stays").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&elsewhere, folder.join("it's “deep”/to elsewhere")).unwrap();
    let verdict = app.propose_awaiting(deletes(std::slice::from_ref(&folder)));
    let plan = app.take_proposals().pop().expect("proposed");
    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(
            verdict,
            Verdict::Applied {
                applied: 1,
                error: None,
                ..
            }
        ),
        "{verdict:?}"
    );
    assert!(said(&verdict).is_empty(), "{:?}", said(&verdict));
    assert!(!folder.exists());
    assert_eq!(
        std::fs::read(elsewhere.join("led to.txt")).unwrap(),
        b"stays"
    );
}

/// The user's own Delete, applied as asked, is not held to anything: a
/// file saved deeper meanwhile goes with its folder, as it always did.
#[test]
fn a_deletion_applied_as_asked_is_not_held() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let folder = tmp.path().join("asked for");
    let deep = deep_folder(&folder);
    let plan = deletes(std::slice::from_ref(&folder));
    assert!(plan.steps.iter().all(|step| step.seen().is_none()));
    std::fs::write(deep.with_file_name("saved since.txt"), b"x").unwrap();
    let done = apply(&app, &plan);
    assert_eq!((done.applied, done.left_out), (1, 0));
    assert!(!folder.exists());
}

/// What the plan's own steps did before is no change since its review: a
/// file moved out of a folder that a later step of the plan deletes for
/// good leaves the folder to be deleted, as reviewed.
#[test]
fn a_folder_a_step_before_emptied_in_part_is_deleted() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let folder = tmp.path().join("sorted ‘out’");
    let deep = deep_folder(&folder);
    let kept = tmp.path().join("kept");
    std::fs::create_dir_all(&kept).unwrap();
    let mut plan = Plan::new(Words::as_written("keep one, delete the rest"));
    plan.push(skwir_core::op::Move::new(
        EntryRef::from_path(&deep).unwrap(),
        kept.clone(),
    ));
    plan.push(skwir_core::op::Delete {
        entry: EntryRef::from_path(&folder).unwrap(),
    });
    let verdict = app.propose_awaiting(plan);
    let plan = app.take_proposals().pop().expect("proposed");
    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(
            verdict,
            Verdict::Applied {
                applied: 2,
                error: None,
                ..
            }
        ),
        "{verdict:?}"
    );
    assert!(said(&verdict).is_empty(), "{:?}", said(&verdict));
    assert!(!folder.exists());
    assert_eq!(
        std::fs::read(kept.join("notes  .txt")).unwrap(),
        b"as reviewed"
    );
}

/// A reviewed deletion that failed partway (a folder in it its user may
/// not change) removed what it could; its Retry, once the folder may be
/// changed, continues it and finishes, held to nothing seen.
#[cfg(unix)]
#[test]
fn a_retry_finishes_a_folder_deleted_in_part() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let folder = tmp.path().join("in part");
    let deep = deep_folder(&folder);
    let locked = deep.parent().unwrap().to_path_buf();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    let verdict = app.propose_awaiting(deletes(std::slice::from_ref(&folder)));
    let plan = app.take_proposals().pop().expect("proposed");
    let id = plan.id;
    let first = app.executor.execute_blocking(&plan, app.lifetime());
    drop(verdict);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(first.error.is_some(), "stopped by what it could not remove");
    assert_eq!(first.left_out, 0);
    assert!(deep.exists() && !folder.join("top.txt").exists());
    let retried = app
        .executor
        .retry_blocking(id, app.lifetime())
        .expect("kept for Retry");
    assert_eq!(retried.error, None);
    assert_eq!((retried.applied, retried.left_out), (1, 0));
    assert!(!folder.exists());
}

/// A deletion for good its maker saw (its folder's own look alone) is held
/// to what is below the folder too, seen as the plan is proposed.
#[test]
fn a_folder_its_maker_saw_is_held_to_what_is_below_it() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let folder = tmp.path().join("made ‘seen’");
    let deep = deep_folder(&folder);
    let look = skwir_core::fs::stat_path(&folder)
        .as_ref()
        .and_then(skwir_core::op::Look::of)
        .expect("a look");
    let mut plan = Plan::new(Words::as_written("delete it for good"));
    plan.push_seen(
        skwir_core::op::Delete {
            entry: EntryRef::from_path(&folder).unwrap(),
        },
        skwir_core::op::Seen::new().with(&folder, look),
    );
    assert!(
        skwir_core::op::seen::unseen(&plan),
        "what is below it is not"
    );
    let verdict = app.propose_awaiting(plan);
    let plan = app.take_proposals().pop().expect("proposed");
    std::fs::write(deep.with_file_name("saved since.txt"), b"x").unwrap();
    app.apply_whole(plan);
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(
        said(&verdict),
        ["Left out: “made ‘seen’” changed since the plan was made"]
    );
    assert!(deep.exists());
}

/// A plan whose settling said its items, a folder of which is left out
/// as it applies: what it tells it did counts what applied, not what it
/// was told it would do as it began.
#[test]
fn what_a_plan_tells_it_did_counts_what_applied() {
    use skwir_core::op::{Change, ExecEvent};
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dest = tmp.path().join("dest");
    std::fs::create_dir_all(&dest).unwrap();
    let file = tmp.path().join("copied ‘one’.txt");
    std::fs::write(&file, b"one").unwrap();
    // A name taken there, both kept: its settling says the plan's items.
    std::fs::write(dest.join("copied ‘one’.txt"), b"there").unwrap();
    let folder = tmp.path().join("left folder");
    let deep = deep_folder(&folder);
    let mut plan = Plan::new(Words::as_written("copy one, delete one"));
    plan.push(skwir_core::op::Copy {
        entry: EntryRef::from_path(&file).unwrap(),
        dest_dir: dest.clone(),
        new_name: None,
        preserve_attributes: true,
    });
    plan.push(skwir_core::op::Delete {
        entry: EntryRef::from_path(&folder).unwrap(),
    });
    plan.on_conflict = Some(skwir_core::op::clash::Policy {
        files: skwir_core::op::clash::FileChoice::KeepBoth,
        folders: skwir_core::op::clash::FolderChoice::Merge,
    });
    let verdict = app.propose_awaiting(plan);
    let plan = app.take_proposals().pop().expect("proposed");
    let id = plan.id;
    std::fs::write(deep.with_file_name("saved since.txt"), b"x").unwrap();
    app.apply_whole(plan);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let items = loop {
        match app.executor.events().recv_deadline(deadline).unwrap() {
            ExecEvent::Finished { plan, items, .. } if plan == id => break items,
            _ => {}
        }
    };
    let items = items.expect("its items, settled");
    assert_eq!(items.count, 1, "{items:?}");
    assert!(matches!(items.first, Change::Copy { .. }), "{items:?}");
    let verdict = verdict.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(
        matches!(verdict, Verdict::Applied { applied: 1, .. }),
        "{verdict:?}"
    );
    assert!(dest.join("copied ‘one’ (copy).txt").exists() && deep.exists());
}

/// A retry goes on with what the run it continues did, never with what
/// that run did not reach: a folder deletion after the step that stopped
/// the plan is still held to what its review saw, and a file saved deeper
/// since leaves it out. (Going on by itself continues alike.)
#[test]
fn a_retry_holds_a_folder_deletion_it_never_reached() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let folder = tmp.path().join("never ‘reached’");
    let deep = deep_folder(&folder);
    let mut plan = Plan::new(Words::as_written("make, then delete"));
    plan.push(FailsOnce {
        at: tmp.path().join("never made"),
        failed: std::sync::Arc::default(),
    });
    plan.push(skwir_core::op::Delete {
        entry: EntryRef::from_path(&folder).unwrap(),
    });
    let verdict = app.propose_awaiting(plan);
    let plan = app.take_proposals().pop().expect("proposed");
    let id = plan.id;
    let first = app.executor.execute_blocking(&plan, app.lifetime());
    drop(verdict);
    assert!(first.error.is_some(), "stopped by its first step");
    let saved = deep.with_file_name("saved since.txt");
    std::fs::write(&saved, b"new work").unwrap();
    let retried = app
        .executor
        .retry_blocking(id, app.lifetime())
        .expect("kept for Retry");
    assert_eq!(retried.error, None);
    assert_eq!((retried.applied, retried.left_out), (1, 1));
    assert!(deep.exists() && saved.exists());
}

/// A retry, or what goes on by itself, holds the steps the stopped run
/// never reached to what was seen of their files: one edited since is
/// left out, the step it stopped at applies (ADR-080, 9 amended).
#[test]
fn a_retry_holds_the_steps_it_never_reached() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("retried ‘later’");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("edited meanwhile.txt");
    std::fs::write(&file, b"as reviewed").unwrap();
    dated(&file, Duration::from_secs(3600));
    let mut plan = Plan::new(Words::as_written("make, then rename"));
    plan.push(FailsOnce {
        at: dir.join("never made"),
        failed: std::sync::Arc::default(),
    });
    plan.push(Rename {
        entry: EntryRef::from_path(&file).unwrap(),
        new_name: "renamed edited meanwhile.txt".into(),
    });
    let verdict = app.propose_awaiting(plan);
    let plan = app.take_proposals().pop().expect("proposed");
    let id = plan.id;
    let first = app.executor.execute_blocking(&plan, app.lifetime());
    drop(verdict);
    assert!(first.error.is_some(), "stopped by its first step");
    std::fs::write(&file, b"as EDITED!!").unwrap();
    let retried = app
        .executor
        .retry_blocking(id, app.lifetime())
        .expect("kept for Retry");
    assert_eq!(retried.error, None);
    assert_eq!((retried.applied, retried.left_out), (1, 1));
    assert!(file.exists() && !renamed(&file).exists());
}

/// A Retry of a removal that began removes only what its first run's walk
/// listed: a file saved since into a folder it had not emptied stays.
#[cfg(unix)]
#[test]
fn a_retry_removes_only_what_its_removal_listed() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let folder = tmp.path().join("begun ‘once’");
    let deep = deep_folder(&folder);
    let locked = deep.parent().unwrap().to_path_buf();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
    let verdict = app.propose_awaiting(deletes(std::slice::from_ref(&folder)));
    let plan = app.take_proposals().pop().expect("proposed");
    let id = plan.id;
    let first = app.executor.execute_blocking(&plan, app.lifetime());
    drop(verdict);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(first.error.is_some(), "stopped by what it could not remove");
    // Saved into the folder it had not emptied, before the Retry.
    let saved = locked.join("saved meanwhile.txt");
    std::fs::write(&saved, b"new work").unwrap();
    let retried = app
        .executor
        .retry_blocking(id, app.lifetime())
        .expect("kept for Retry");
    assert!(retried.error.is_some(), "the folder holding it stays");
    assert_eq!(std::fs::read(&saved).unwrap(), b"new work");
    assert!(!deep.exists(), "what its walk listed went");
}

/// The step a Retry starts at is held to what was seen where it removed
/// nothing: a file deletion that failed (a folder it may not change) and
/// whose file was edited since is left out.
#[cfg(unix)]
#[test]
fn a_retried_file_deletion_that_removed_nothing_is_held() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("locked ‘then’");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("kept edits.txt");
    std::fs::write(&file, b"as reviewed").unwrap();
    dated(&file, Duration::from_secs(3600));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let verdict = app.propose_awaiting(deletes(std::slice::from_ref(&file)));
    let plan = app.take_proposals().pop().expect("proposed");
    let id = plan.id;
    let first = app.executor.execute_blocking(&plan, app.lifetime());
    drop(verdict);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(first.error.is_some(), "it could not be deleted");
    std::fs::write(&file, b"as EDITED!!").unwrap();
    let retried = app
        .executor
        .retry_blocking(id, app.lifetime())
        .expect("kept for Retry");
    assert_eq!(retried.error, None);
    assert_eq!((retried.applied, retried.left_out), (0, 1));
    assert_eq!(std::fs::read(&file).unwrap(), b"as EDITED!!");
}
