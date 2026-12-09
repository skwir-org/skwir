//! A step may carry a mark (ADR-095, 3: how sure its maker is, and why):
//! the review shows it with a checkbox, "Leave out the unsure" unchecks
//! those under the plan's threshold, and Apply applies the steps kept as
//! one plan with one undo entry, those left out not applied and not in the
//! undo.

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::*;
use skwir_core::Plan;
use skwir_core::op::{EntryRef, Rename, StepMark, Verdict};
use skwir_core::words::Words;

fn renamed(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap().to_string_lossy();
    path.with_file_name(format!("renamed {name}"))
}

/// A plan renaming each of `paths`, marked as sure as `sure` says.
fn marked_renames(paths: &[PathBuf], sure: &[f32]) -> Plan {
    let mut plan = Plan::new(Words::as_written("rename them")).with_threshold(0.6);
    for (path, &confidence) in paths.iter().zip(sure) {
        let name = path.file_name().unwrap().to_string_lossy();
        plan.push_marked(
            Rename {
                entry: EntryRef::from_path(path).expect("there"),
                new_name: format!("renamed {name}").into(),
            },
            StepMark::new(
                confidence,
                Words::as_written(format!("like the files beside “{name}”")),
            ),
        );
    }
    plan
}

/// A confidence is kept within 0 and 1, and a mark under the threshold is
/// unsure.
#[test]
fn a_mark_is_kept_within_its_bounds() {
    let reason = || Words::as_written("why");
    assert!((StepMark::new(1.7, reason()).confidence - 1.).abs() < f32::EPSILON);
    assert!(StepMark::new(-0.2, reason()).confidence.abs() < f32::EPSILON);
    assert!(StepMark::new(f32::NAN, reason()).confidence.abs() < f32::EPSILON);
    assert!(StepMark::new(0.59, reason()).is_unsure(0.6));
    assert!(!StepMark::new(0.6, reason()).is_unsure(0.6));
    assert!((Plan::new(Words::as_written("t")).unsure_below() - 0.5).abs() < f32::EPSILON);
}

/// Proposed, the steps kept apply as one plan, one undo entry: the one
/// left out is not applied, and Undo takes back the others alone. Marks
/// stay through what was seen as the plan was proposed.
#[test]
fn the_steps_kept_apply_as_one_plan_with_one_undo() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("marked ‘ones’");
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<PathBuf> = ["sure.txt", "unsure café.txt", "fairly sure"]
        .iter()
        .map(|name| dir.join(name))
        .collect();
    for path in &paths {
        std::fs::write(path, b"x").unwrap();
    }
    let verdict = app.propose_awaiting(marked_renames(&paths, &[0.95, 0.3, 0.7]));
    let plan = app.take_proposals().pop().expect("proposed");
    assert!(plan.is_marked());
    // Seen as it was proposed, still marked.
    let marks: Vec<_> = plan
        .steps
        .iter()
        .map(|step| (step.seen().is_some(), step.mark().map(|m| m.confidence)))
        .collect();
    assert_eq!(
        marks,
        [(true, Some(0.95)), (true, Some(0.3)), (true, Some(0.7))]
    );
    assert_eq!(
        plan.steps[1].mark().unwrap().reason.english(),
        "like the files beside “unsure café.txt”"
    );
    // The review's lines say which step each comes from.
    assert_eq!(plan.reviewed(&app.companions).origins, [0, 1, 2]);
    // "Leave out the unsure": what is under the plan's threshold.
    let kept: Vec<bool> = plan
        .steps
        .iter()
        .map(|step| {
            step.mark()
                .is_none_or(|mark| !mark.is_unsure(plan.unsure_below()))
        })
        .collect();
    assert_eq!(kept, [true, false, true]);
    let id = plan.id;
    let plan = plan.keeping(&kept);
    assert_eq!(plan.id, id, "the plan proposed, its kept steps");
    assert_eq!(plan.len(), 2);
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
    assert!(renamed(&paths[0]).exists() && renamed(&paths[2]).exists());
    assert!(paths[1].exists() && !renamed(&paths[1]).exists());

    let undone = app.executor.undo_blocking(app.lifetime()).expect("an undo");
    assert_eq!((undone.applied, undone.error), (2, None));
    for path in &paths {
        assert!(path.exists(), "{}", path.display());
    }
    // One entry: nothing else to undo.
    assert!(
        app.executor
            .undo_blocking(app.lifetime())
            .is_none_or(|r| r.applied == 0)
    );
}

/// A plan as data says each step's mark, its threshold and whether its
/// review starts the unsure left out, and is built back so, a confidence
/// given out of bounds kept within them; its dry run says each line's
/// mark, as its review does. A plan without marks says none of it: its
/// data and its dry run are as they were.
#[test]
fn a_plan_as_data_keeps_its_marks() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("marked ‘as data’");
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<PathBuf> = ["it's sure.txt", "unsure café.txt"]
        .iter()
        .map(|name| dir.join(name))
        .collect();
    for path in &paths {
        std::fs::write(path, b"x").unwrap();
    }
    let plan = marked_renames(&paths, &[0.9, 0.25]).leaving_unsure_out();

    let data = serde_json::to_value(plan.to_data()).unwrap();
    assert_eq!(data["threshold"], serde_json::json!(0.6_f32));
    assert_eq!(data["unsure_left_out"], true);
    assert_eq!(
        data["steps"][0]["mark"]["confidence"],
        serde_json::json!(0.9_f32)
    );
    assert_eq!(
        data["steps"][1]["mark"]["reason"],
        "like the files beside “unsure café.txt”"
    );

    // Given back, out of bounds: kept within them.
    let mut given = data.clone();
    given["steps"][0]["mark"]["confidence"] = serde_json::json!(1.7);
    let given: skwir_core::op::PlanData = serde_json::from_value(given).unwrap();
    let back = Plan::from_data(&given, &app.ops).unwrap();
    let marks: Vec<Option<f32>> = back
        .steps
        .iter()
        .map(|step| step.mark().map(|mark| mark.confidence))
        .collect();
    assert_eq!(marks, [Some(1.0), Some(0.25)]);
    assert!((back.unsure_below() - 0.6).abs() < f32::EPSILON);
    assert!(back.unsure_left_out);
    assert_eq!(
        back.steps[1].mark().unwrap().reason.english(),
        "like the files beside “unsure café.txt”"
    );

    // Its dry run, and its review's, mark each line.
    let diff = plan.diff(&app.companions);
    let sure: Vec<Option<f32>> = diff
        .marks
        .iter()
        .map(|mark| mark.as_ref().map(|mark| mark.confidence))
        .collect();
    assert_eq!(sure, [Some(0.9), Some(0.25)]);
    assert_eq!(diff.threshold, Some(0.6));
    assert!(diff.unsure_left_out);
    assert_eq!(plan.reviewed(&app.companions).diff.marks, diff.marks);

    // Without marks, as before.
    let unmarked = Plan::from_data(
        &skwir_core::op::PlanData {
            steps: given
                .steps
                .iter()
                .map(|step| skwir_core::op::OpData {
                    mark: None,
                    ..step.clone()
                })
                .collect(),
            threshold: None,
            unsure_left_out: false,
            ..given
        },
        &app.ops,
    )
    .unwrap();
    assert!(!unmarked.is_marked());
    let shown = serde_json::to_value(unmarked.diff(&app.companions)).unwrap();
    let data = serde_json::to_value(unmarked.to_data()).unwrap();
    for said in [&shown, &data] {
        for key in ["marks", "threshold", "unsure_left_out"] {
            assert!(said.get(key).is_none(), "{key}: {said:#}");
        }
    }
    assert!(data["steps"][0].get("mark").is_none(), "{data:#}");
}

/// What `path` looks like now, as a plan's maker sees it.
fn look(path: &Path) -> skwir_core::op::Look {
    skwir_core::fs::stat_path(path)
        .as_ref()
        .and_then(skwir_core::op::Look::of)
        .expect("there")
}

/// A plan as data says that it asks for review, and what its maker saw of
/// each file a step acts on and of each it relies on (the copy a trash
/// keeps): built back, it asks for review, and a step whose kept copy went
/// since is left out in its review, as in the plan its maker made; a step
/// whose own file changed too.
#[test]
fn a_plan_as_data_keeps_its_review_and_what_was_seen() {
    use skwir_core::op::{AsSeen, Seen, StepStatus, Trash};
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("seen ‘as data’");
    std::fs::create_dir_all(&dir).unwrap();
    let [kept, copy, other] =
        ["it's kept.txt", "copy café.txt", "other copy.txt"].map(|n| dir.join(n));
    for path in [&kept, &copy, &other] {
        std::fs::write(path, b"the same").unwrap();
    }
    let trash = |path: &Path| {
        AsSeen::new(
            Trash {
                entry: EntryRef::from_path(path).expect("there"),
            },
            Seen::new().with(path, look(path)).with(&kept, look(&kept)),
        )
        .marked(StepMark::new(0.4, Words::as_written("like the one kept")))
    };
    let mut plan = Plan::new(Words::as_written("trash the copies")).asking_review();
    plan.push(trash(&copy));
    plan.push(trash(&other));

    let data = serde_json::to_value(plan.to_data()).unwrap();
    assert_eq!(data["asks_review"], true, "{data:#}");
    let given: skwir_core::op::PlanData = serde_json::from_value(data).unwrap();
    let back = Plan::from_data(&given, &app.ops).unwrap();
    assert!(back.asks_review);
    let seen: Vec<Vec<PathBuf>> = back
        .steps
        .iter()
        .map(|step| {
            step.seen()
                .map(|seen| seen.files().map(|(path, _)| path.to_path_buf()).collect())
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(
        seen,
        [
            vec![copy.clone(), kept.clone()],
            vec![other.clone(), kept.clone()]
        ]
    );
    assert!(
        back.steps.iter().all(|step| step.mark().is_some()),
        "still marked"
    );
    let pending = |plan: &Plan| {
        plan.reviewed(&app.companions)
            .diff
            .steps
            .iter()
            .map(|(_, status)| matches!(status, StepStatus::Pending { .. }))
            .collect::<Vec<_>>()
    };
    assert_eq!(pending(&back), [true, true]);

    // One copy edited since: its step alone left out.
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(&other, b"edited since").unwrap();
    assert_eq!(pending(&back), [true, false]);
    // The copy kept gone: every step that relies on it left out.
    std::fs::rename(&kept, dir.join("moved away.txt")).unwrap();
    assert_eq!(pending(&back), [false, false]);
}

/// A plan built from data has no number in its title its maker could say
/// again: once steps of it are left out (by the user in its review, or as
/// what they act on changed), it says how many of its steps apply, and the
/// History counts what applied.
#[test]
fn a_plan_from_data_is_titled_for_what_applies() {
    let tmp = home_tempdir();
    let app = app(&tmp.path().join("app"));
    let dir = tmp.path().join("titled ‘as data’");
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<PathBuf> = ["a.txt", "b café.txt", "it's c.txt"]
        .iter()
        .map(|name| dir.join(name))
        .collect();
    for path in &paths {
        std::fs::write(path, b"x").unwrap();
    }
    let data = marked_renames(&paths, &[0.9, 0.2, 0.8]).to_data();
    let back = Plan::from_data(&data, &app.ops).unwrap();
    assert_eq!(back.title.english(), "rename them");
    let kept = back.keeping(&[true, false, true]);
    assert_eq!(kept.title.english(), "rename them (2 of 3 steps)");
    // Left out again as it runs: counted from what it was given.
    let fewer = kept.leaving_out(|at| (at == 0).then(|| (Words::as_written("changed"), false)));
    assert_eq!(fewer.title.english(), "rename them (1 of 3 steps)");
    apply(&app, &fewer);
    assert!(renamed(&paths[2]).exists() && paths[0].exists() && paths[1].exists());
    assert_eq!(
        app.executor.last_undo_title().map(|title| title.english()),
        Some("rename them (1 of 3 steps)".to_owned())
    );
    // Nothing left out: its title as given.
    let whole = Plan::from_data(&data, &app.ops)
        .unwrap()
        .keeping(&[true, true, true]);
    assert_eq!(whole.title.english(), "rename them");
}
