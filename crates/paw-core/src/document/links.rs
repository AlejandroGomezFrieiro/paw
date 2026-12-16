//! Linked clips (`model/links.rs`): a linked copy of a MIDI clip, and a
//! clip taken out of its link. Each is one undo step.

use std::sync::Arc;

use anyhow::{Context, Result, bail};

use super::Document;
use crate::model::ids::DefId;
use crate::model::linked::Linked;
use crate::model::{ClipContent, Id, NotesDef};

impl Document {
    /// Put a linked copy of the MIDI clip `id` right after it on its part,
    /// and give the copy's id. A clip of no link becomes the first instance
    /// of a new definition of its notes, named after the clip.
    pub(crate) fn clip_link(&mut self, id: Id) -> Result<Id> {
        let (part, _) = self
            .project
            .find_clip(id)
            .with_context(|| format!("no clip {id} on a timeline"))?;
        let clip = Arc::clone(self.project.clip(id).with_context(|| format!("no clip {id}"))?);
        if !matches!(clip.content, ClipContent::Midi { .. }) {
            bail!("clip {id} is a clip of the kind `{}`: only MIDI clips can be linked", clip.content.kind());
        }
        let new_def = match &clip.link {
            Some(_) => None,
            None => {
                let name = self.project.new_link_name(&clip.name);
                NotesDef::of_clip(DefId::new(self.new_id()), name, &clip)
            }
        };
        let link = match (&clip.link, &new_def) {
            (Some(link), _) => link.clone(),
            (None, Some(def)) => Linked::new(def.id),
            (None, None) => bail!("clip {id} has no notes to link"),
        };
        // The copy shares the clip's notes: the same runs, compiled once.
        let mut copy = (*clip).clone();
        copy.start = clip.start + clip.length;
        copy.link = Some(link.clone());
        copy.id = self.new_id();
        let copy_id = copy.id;
        self.edit_named(|p| {
            if let Some(def) = new_def {
                p.linked_notes.push(def);
                p.clip_in(id)?.link = Some(link);
            }
            let t = p.part_in(part)?;
            t.clips.push(Arc::new(copy));
            let at = t.clips.len() - 1;
            p.found_clip(copy_id, part, at);
            Ok(copy_id)
        })
    }

    /// Take the clip `id` out of its link: it keeps its notes, and an edit
    /// of it no longer changes the other clips of the link.
    pub(crate) fn clip_unlink(&mut self, id: Id) -> Result<()> {
        let clip = self.project.clip(id).with_context(|| format!("no clip {id}"))?;
        if clip.link.is_none() {
            bail!("clip {id} is not linked");
        }
        self.edit_named(|p| {
            p.clip_in(id)?.link = None;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::{ClipOpts, PartOpts};
    use super::*;
    use paw_types::schedule::ScheduleTime;
    use crate::model::Project;

    /// A document with a MIDI clip of one note, C4, and a linked copy of
    /// it that plays the notes 3 semitones up: (document, clip, copy).
    fn linked() -> (Document, Id, Id) {
        let mut doc = Document::default();
        let part = doc.part_add(PartOpts::default()).unwrap();
        let opts: ClipOpts = serde_json::from_value(json!({
            "name": "riff", "length": 4.0,
            "notes": [{ "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 100 }],
        }))
        .unwrap();
        let clip = doc.clip_add(part, opts, None, |_| Ok(0.0)).unwrap();
        let copy = doc.clip_link(clip).unwrap();
        doc.edit(|p| {
            p.clip_in(copy)?.stack = serde_json::from_value(json!([{ "kind": "transpose", "params": { "semitones": 3 } }]))?;
            Ok(())
        })
        .unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        (doc, clip, copy)
    }

    fn pitches(p: &Project, id: Id) -> Vec<u8> {
        match &p.clip(id).unwrap().content {
            ClipContent::Midi { notes, .. } => notes.iter().map(|n| n.pitch).collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn an_edit_of_the_definition_changes_both_instances_keeps_their_stacks_and_undoes_in_one_step() {
        let (mut doc, clip, copy) = linked();
        let of = doc.project.clip(clip).unwrap().link.as_ref().unwrap().of;
        assert_eq!(doc.project.clip(copy).unwrap().link.as_ref().unwrap().of, of, "one definition");
        doc.edit(|p| {
            let mut def = (**p.linked_notes.get(of).context("the definition")?).clone();
            def.notes[0].pitch = 62;
            p.linked_notes.replace(def);
            Ok(())
        })
        .unwrap();
        assert_eq!((pitches(&doc.project, clip), pitches(&doc.project, copy)), (vec![62], vec![62]));
        assert!(doc.project.clip(clip).unwrap().stack.is_empty());
        assert_eq!(doc.project.clip(copy).unwrap().stack.0.len(), 1, "the copy keeps its transpose");
        assert!(doc.undo());
        assert_eq!((pitches(&doc.project, clip), pitches(&doc.project, copy)), (vec![60], vec![60]), "one undo");
    }
}
