//! Property tests of undo: the states that the undo tree keeps share what
//! did not change with the project that the session edits (`Arc`, the runs
//! of `Notes` and `Clips`), and an edit must never reach them.

use proptest::collection::vec;
use proptest::prelude::*;

use super::History;
use crate::model::Project;
use crate::model::props::{apply, edit, project};

/// The project as its file has it.
fn text(project: &Project) -> String {
    serde_json::to_string(project).expect("a project is written")
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// An undo after a step of changes gives the project as it was before
    /// them, and a redo the project after them, while the session goes on
    /// changing its own project.
    #[test]
    fn an_undo_gives_the_project_before_a_change(
        project in project(),
        step in vec(edit(), 1..8),
        later in vec(edit(), 0..8),
    ) {
        let before = text(&project);
        let mut history = History::new(project.clone(), 0.0, 1000).weigh_with(Project::weight_over, usize::MAX);
        let mut working = project;
        for edit in &step {
            apply(&mut working, edit);
        }
        let after = text(&working);
        history.push(working.clone(), 1.0);
        // Changes of the next step, not yet kept.
        for edit in &later {
            apply(&mut working, edit);
        }

        history.undo();
        let undone = text(history.current_snapshot());
        history.redo();
        let redone = text(history.current_snapshot());

        prop_assert!(undone == before, "the undo gives the project before the step");
        prop_assert!(redone == after, "the redo gives the project after the step");
    }
}
