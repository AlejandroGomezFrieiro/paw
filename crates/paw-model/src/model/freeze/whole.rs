//! What the file of a part freeze inside a subproject cannot hold. The file
//! has the part and the parts that feed it. Sound that goes between these
//! parts and the rest of the project by another way than the output of the
//! frozen part is not in the file, or not heard beside it. The freeze is
//! refused then. A freeze of a block that plays all of the subproject has
//! it. A stem block plays one part, so its file has not.

use std::collections::HashSet;

use anyhow::{Result, bail};

use super::{feeders, places, replaced_blocks};
use crate::model::graph::Routes;
use crate::model::nest::Blocks;
use crate::model::{ClipContent, DeviceInst, Id, Part, Project};

/// Check that a freeze of part `id` sounds as the part does live. A part of
/// the song is not checked.
///
/// # Errors
///
/// What the file would lose, and what to do.
pub fn check(project: &Project, id: Id) -> Result<()> {
    let Some(main) = project.part(id).filter(|part| part.nest.is_some()) else {
        return Ok(());
    };
    let mut held = feeders(project, id);
    held.insert(id);
    let edge = Edge { project, main: id, held };
    let Some(lost) = edge.send().or_else(|| edge.block()).or_else(|| edge.key()).or_else(|| edge.output()) else {
        return Ok(());
    };
    let instead = match places::stem_row(project, &places::live(&Blocks::of(project), id)) {
        Some(_) => "Give the subproject one row with `:nest.outputs master` in the song, then freeze its block",
        None => "Freeze the block of the subproject instead",
    };
    bail!("{} cannot be frozen in a subproject: {lost}, and the file would not have it. {instead}", main.name);
}

/// The edge between the parts that the file of `main` holds and the others.
struct Edge<'a> {
    project: &'a Project,
    main: Id,
    held: HashSet<Id>,
}

impl Edge<'_> {
    fn name(&self, id: Id) -> &str {
        self.project.part(id).map_or("", |part| &part.name)
    }

    fn held(&self) -> impl Iterator<Item = &Part> {
        self.project.parts.iter().filter(|part| self.held.contains(&part.id())).map(|part| &**part)
    }

    /// A send over the edge. The sends of the frozen part itself stay live.
    fn send(&self) -> Option<String> {
        let routes = Routes::of(self.project);
        self.project.parts.iter().filter(|part| part.id() != self.main).find_map(|part| {
            let inside = self.held.contains(&part.id());
            let mut sends = routes.sends(part).into_iter().filter(|send| send.pre || !part.is_muted());
            let send = sends.find(|send| self.held.contains(&send.target) != inside)?;
            Some(format!("{} sends to {}", part.name, self.name(send.target)))
        })
    }

    /// A block that plays live: its subproject is not in the file.
    fn block(&self) -> Option<String> {
        self.held().find_map(|part| {
            let frozen: HashSet<Id> = replaced_blocks(part).collect();
            let live = part.clips.iter().any(|clip| matches!(clip.content, ClipContent::Nest { .. }) && !clip.muted && !frozen.contains(&clip.id));
            live.then(|| format!("{} plays a block", part.name))
        })
    }

    /// A side-chain from a part that is silent while the file is made.
    fn key(&self) -> Option<String> {
        self.held().find_map(|part| {
            let mut keys = part.devices().iter().filter(|device| plays(device)).filter_map(|device| device.sidechain);
            let key = keys.find(|key| !self.held.contains(key) && self.project.part(*key).is_some())?;
            Some(format!("a device of {} listens to {} as its side-chain", part.name, self.name(key)))
        })
    }

    /// A further output of a device over the edge.
    fn output(&self) -> Option<String> {
        self.project.parts.iter().find_map(|part| {
            let inside = self.held.contains(&part.id());
            let mut targets = part.devices().iter().filter(|device| plays(device)).flat_map(|device| device.outputs.values());
            let to = targets.find(|to| self.held.contains(to) != inside)?;
            Some(format!("a device of {} plays into {} too", part.name, self.name(*to)))
        })
    }
}

fn plays(device: &DeviceInst) -> bool {
    !device.offline && !device.bypass
}
