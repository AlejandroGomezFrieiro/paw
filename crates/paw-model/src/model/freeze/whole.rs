//! What the file of a part freeze inside a subproject cannot hold: sound
//! that reaches the part, or that the part gives, past the outputs. The
//! freeze is refused then, with what to do in place of it.

use std::collections::HashSet;

use anyhow::{Result, bail};

use super::{feeders, replaced_blocks};
use crate::model::graph::Routes;
use crate::model::nest::passes;
use crate::model::{Clip, ClipContent, DeviceInst, Id, NestPlay, Part, Project};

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
    let mut heard = feeders(project, id);
    heard.insert(id);
    let check = Check { project, main, heard };
    check.sends()?;
    for part in project.parts.iter().filter(|part| check.heard.contains(&part.id())) {
        check.block(part)?;
        check.keys(part)?;
    }
    check.outputs()
}

/// A freeze of `main`, whose file has the parts `heard`.
struct Check<'a> {
    project: &'a Project,
    main: &'a Part,
    heard: HashSet<Id>,
}

impl Check<'_> {
    fn name(&self, id: Id) -> &str {
        self.project.part(id).map_or("", |part| &part.name)
    }

    /// The file has no sound of a part that sends into it.
    fn sends(&self) -> Result<()> {
        let routes = Routes::of(self.project);
        for part in self.project.parts.iter().filter(|part| !self.heard.contains(&part.id())) {
            let mut sends = routes.sends(part).into_iter().filter(|send| send.pre || !part.is_muted());
            if let Some(send) = sends.find(|send| self.heard.contains(&send.target)) {
                let (main, from, to) = (&self.main.name, &part.name, self.name(send.target));
                bail!("{main} cannot be frozen in a subproject: {from} sends to {to}, and the file would not have it. Freeze {from} instead");
            }
        }
        Ok(())
    }

    /// The subproject of a block on `part` plays live beside the file, and
    /// so past the devices of the part.
    fn block(&self, part: &Part) -> Result<()> {
        let plain = part.id() == self.main.id() && !part.devices().iter().any(|device| plays(device));
        let frozen: HashSet<Id> = replaced_blocks(part).collect();
        let lost = |clip: &&std::sync::Arc<Clip>| match clip.content {
            ClipContent::Nest { play, .. } if !clip.muted && !frozen.contains(&clip.id) => !plain || self.is_notes(play),
            _ => false,
        };
        if part.clips.iter().find(lost).is_some() {
            let (main, row) = (&self.main.name, &part.name);
            bail!("{main} cannot be frozen in a subproject: {row} plays a block, and the file would not have it. Freeze the block on {row} first");
        }
        Ok(())
    }

    /// Whether a block that plays `play` puts its clips on its row.
    fn is_notes(&self, play: NestPlay) -> bool {
        matches!(play, NestPlay::Part(stem) if self.project.part(stem).is_some_and(|stem| passes(stem)))
    }

    /// A part that is not in the file is silent after its fader while the
    /// file is made, and so are the parts that feed it.
    fn keys(&self, part: &Part) -> Result<()> {
        for device in part.devices().iter().filter(|device| plays(device)) {
            let Some(key) = device.sidechain.filter(|key| !self.heard.contains(key)) else { continue };
            let Some(source) = self.project.part(key) else { continue };
            let own = device.sidechain_pre && feeders(self.project, key).is_empty();
            if own || (source.is_muted() && !device.sidechain_pre) {
                continue;
            }
            let (main, name, source) = (&self.main.name, &part.name, &source.name);
            bail!(
                "{main} cannot be frozen in a subproject: a device of {name} listens to {source} as its side-chain, and the file would not have it. Freeze the block of the subproject instead"
            );
        }
        Ok(())
    }

    /// The further outputs of a device rest with it.
    fn outputs(&self) -> Result<()> {
        for part in &self.project.parts {
            let inside = self.heard.contains(&part.id());
            let mut targets = part.devices().iter().filter(|device| plays(device)).flat_map(|device| device.outputs.values());
            if let Some(to) = targets.find(|to| self.heard.contains(to) != inside) {
                let (main, from, to) = (&self.main.name, &part.name, self.name(*to));
                bail!(
                    "{main} cannot be frozen in a subproject: a device of {from} plays into {to} too, and the file would not have it. Freeze the block of the subproject instead"
                );
            }
        }
        Ok(())
    }
}

fn plays(device: &DeviceInst) -> bool {
    !device.offline && !device.bypass
}
