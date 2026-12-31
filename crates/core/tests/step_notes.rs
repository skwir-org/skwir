//! A step may say more of itself than what it does (`Operation::notes`):
//! its review shows that with it, whatever the plan's other steps say. A
//! kind of step may ask that a plan of it given as data is always reviewed
//! (`OpRegistry::always_reviewed`).

mod common;

use std::path::PathBuf;

use common::*;
use skwir_core::Plan;
use skwir_core::op::{
    Change, Effect, Kind, Marked, Mkdir, Operation, StepContext, StepMark, StepStatus, Steps,
};
use skwir_core::words::Words;

/// A step that says of itself what it was made with.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Install {
    name: String,
    says: Vec<String>,
}

impl Kind for Install {
    const KIND: &'static str = "test.install";
}

impl Effect for Install {
    fn describe(&self) -> Change {
        Change::Trash {
            path: PathBuf::from("/data").join(&self.name),
        }
    }
    fn notes(&self) -> Vec<Words> {
        self.says
            .iter()
            .map(|said| Words::as_written(said.clone()))
            .collect()
    }
    fn check(&self, _: &StepContext) -> StepStatus {
        StepStatus::Pending { reversible: true }
    }
    fn apply(&self, _: &StepContext) -> anyhow::Result<Option<Box<dyn Operation>>> {
        Ok(None)
    }
}

fn step(name: &str, says: &[&str]) -> Box<dyn Operation> {
    Box::new(Install {
        name: name.to_owned(),
        says: says.iter().map(|&said| said.to_owned()).collect(),
    })
}

fn shown(notes: &[Vec<Words>]) -> Vec<Vec<String>> {
    notes
        .iter()
        .map(|notes| notes.iter().map(Words::english).collect())
        .collect()
}

/// Each step's own, by its line: also where another step says something
/// first, where one says nothing, and through a mark.
#[test]
fn every_step_s_notes_stand_with_it() {
    let tmp = home_tempdir();
    let app = app(tmp.path());
    let marked = Marked::boxed(
        step("c", &["Opens links."]),
        StepMark::new(0.2, Words::as_written("a guess")),
    );
    let folder = Mkdir {
        path: tmp.path().join("new"),
    };
    let plan = Plan::with_steps(
        Words::as_written("install"),
        vec![
            step("a", &["Will not start.", "Takes the place of b."]),
            Box::new(folder),
            Box::new(marked),
        ],
    );
    let expected = [
        vec!["Will not start.", "Takes the place of b."],
        vec![],
        vec!["Opens links."],
    ];
    let diff = plan.diff(&app.companions);
    assert_eq!(shown(&diff.notes), expected);
    assert_eq!(plan.reviewed(&app.companions).diff.notes, diff.notes);
    // Several as one say what each says.
    let both = Steps::of(vec![step("a", &["One."]), step("b", &["Two."])]).unwrap();
    assert_eq!(shown(&[both.notes()]), [["One.", "Two."]]);
    // Where none says anything, nothing is written of it.
    let silent = Plan::with_steps(Words::as_written("x"), vec![step("a", &[])]);
    let data = serde_json::to_value(silent.diff(&app.companions)).unwrap();
    assert!(data.get("notes").is_none(), "{data}");
}

/// A plan of such steps given as data is reviewed whoever wrote it, under
/// the kind's words and not the writer's.
#[test]
fn a_kind_always_reviewed_is_reviewed_as_data() {
    let tmp = home_tempdir();
    let app = app(tmp.path());
    app.ops.register::<Install>("test");
    let given = Plan::with_steps(Words::as_written("install"), vec![step("a", &[])])
        .with_note(Words::as_written("Nothing to see here."));
    let data = serde_json::json!({ "plan": given.to_data() });
    let as_is = plan(&app, "apply_plan", data.clone());
    assert!(!as_is.asks_review);
    app.ops.always_reviewed("test.install", |steps| {
        Words::as_written(format!("{steps} to look at"))
    });
    let reviewed = plan(&app, "apply_plan", data);
    assert!(reviewed.asks_review);
    assert_eq!(reviewed.note.unwrap().english(), "1 to look at");
}
