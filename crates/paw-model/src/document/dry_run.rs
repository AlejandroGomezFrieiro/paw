//! A dry run of the document: edits that are made, read and then put back.
//! A plan uses it to find what an apply deletes (ADR 0235). The run makes
//! no event, no dirty mark, no undo label and no edit count: after its end
//! the document is as it was before its start.

use std::sync::Arc;

use super::Document;
use super::loops::Moved;
use super::undo_tree::Sweep;
use crate::history::OpenStep;
use crate::model::{Part, Project};

/// The document as a dry run found it: what its end puts back.
pub struct DryMark {
    project: Project,
    named: (Vec<Arc<Part>>, Arc<Part>),
    fitted: (Vec<Arc<Part>>, Arc<Part>),
    dirty: bool,
    touched: bool,
    edits: u64,
    sweep: Sweep,
    events: usize,
    warnings: usize,
    moved: Moved,
    step: OpenStep,
}

impl Document {
    /// Start a dry run: the edits after it are put back by
    /// [`Document::dry_run_end`] with the mark.
    pub fn dry_run_begin(&self) -> DryMark {
        DryMark {
            project: self.project.clone(),
            named: self.named.clone(),
            fitted: self.fitted.clone(),
            dirty: self.dirty,
            touched: self.undo.touched,
            edits: self.undo.edits,
            sweep: self.undo.sweep.clone(),
            events: self.events.len(),
            warnings: self.warnings.len(),
            moved: self.moved.clone(),
            step: self.undo.history.open_step(),
        }
    }

    /// End a dry run: put the document back as `mark` holds it, and give
    /// the project that the edits of the run made.
    pub fn dry_run_end(&mut self, mark: DryMark) -> Project {
        let made = std::mem::replace(&mut self.project, mark.project);
        self.named = mark.named;
        self.fitted = mark.fitted;
        self.dirty = mark.dirty;
        self.undo.touched = mark.touched;
        self.undo.edits = mark.edits;
        self.undo.sweep = mark.sweep;
        self.events.truncate(mark.events);
        self.warnings.truncate(mark.warnings);
        self.moved = mark.moved;
        self.undo.history.set_open_step(mark.step);
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::PartOpts;

    #[test]
    fn a_dry_run_puts_back_the_project_the_marks_and_the_label() {
        let mut doc = Document::default();
        let id = doc.part_add(PartOpts { name: Some("Bass".into()), ..PartOpts::default() }).expect("a part");
        doc.dirty = false;
        let edits = doc.changes();
        let dirty = doc.dirty;
        let mark = doc.dry_run_begin();
        doc.undo_label(Some("Remove the part".into()));
        doc.part_remove(id).expect("the part goes");
        let made = doc.dry_run_end(mark);
        assert!(made.parts.is_empty(), "the run removed the part");
        assert_eq!(doc.project.parts.len(), 1, "the project has it again");
        assert_eq!((doc.changes(), doc.dirty), (edits, dirty), "no edit count and no dirty mark");
        assert!(!doc.undo.history.step_named(), "no undo label");
    }
}
