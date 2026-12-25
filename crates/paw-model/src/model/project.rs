//! The project: its tempo map, parts, nests and linked definitions, how
//! it reads and writes as JSON, and how its things are found by id.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use paw_types::{SigPoint, TempoMap, TempoPoint};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::nest::Place;
use super::{
    ById, ByKey, Clip, ClipContent, Control, DeviceInst, Factor, Id, Lane, Markings, Nest, NestId, Notes, NotesDef,
    Part, RackDef, Timebase, changed_clips, is_default, linked, name_notes, nest, sections,
};

/// A project as JSON keeps each part with its output and sends, as the
/// files of today do ([`Project::with_routes_held`]).
impl Serialize for Project {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Project::serialize(&self.with_routes_held(), serializer)
    }
}

/// A project read from JSON moves the outputs and the sends of each part
/// into the graphs of their targets ([`Project::settle_routes`]), drops the
/// wires that break the rules of the mix ([`Project::keep_the_mix_rules`]),
/// puts at rest the arms that their lanes cannot have
/// ([`Project::rest_bad_arms`]), names the lanes of lane strips that the
/// parts do not have ([`Project::take_lost_lane_strips`]), and keeps what it left out for
/// [`Project::take_route_problems`].
impl<'de> Deserialize<'de> for Project {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut project = Project::deserialize(deserializer)?;
        project.route_problems = project.settle_routes();
        let outs = project.drop_outs_splits();
        project.route_problems.extend(outs);
        let broken = project.keep_the_mix_rules();
        project.route_problems.extend(broken);
        let arms = project.rest_bad_arms();
        project.route_problems.extend(arms);
        let lost = project.take_lost_lane_strips();
        project.route_problems.extend(lost);
        Ok(project)
    }
}

/// The schema of a project in `paw.api` names the Teal record
/// `types.ProjectData`, which runtime/lua/paw/types.tl writes by hand: the
/// model types that a project holds (parts, devices, clips, lanes and
/// nests) have no schema yet.
impl schemars::JsonSchema for Project {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ProjectData".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "x-teal": "ProjectData" })
    }
}

impl Project {
    /// What the read of the project left out of the outputs and the sends of
    /// its parts, each as a sentence.
    pub fn take_route_problems(&mut self) -> Vec<String> {
        std::mem::take(&mut self.route_problems)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Project {
    pub name: String,
    /// Beats (quarter notes) per minute at the start of the song.
    pub tempo: f64,
    /// The time signature at the start of the song.
    pub sig_num: u32,
    pub sig_den: u32,
    /// The tempo ramps from the start to the first of `tempo_changes`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub tempo_ramp: bool,
    /// Where the tempo changes after the start, in order. A song with one
    /// tempo and one signature has none of these, and its file is what it
    /// was before there were tempo maps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tempo_changes: Vec<TempoChange>,
    /// Where the time signature changes after the start, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sig_changes: Vec<SigChange>,
    /// The song's key as `paw.harmony` names it (`"D minor"`), when one is
    /// set. The core keeps the text; `paw.harmony.parse_key` reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Frames per second of the picture that the song goes with, such as
    /// 25 or 29.97, when one is set. paw shows a held time as SMPTE
    /// timecode in these frames. A rate that is not whole counts its
    /// frames without drop frames.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_rate: Option<f64>,
    /// The song's marks, regions and key changes (`model/marks.rs`).
    #[serde(flatten)]
    pub markings: Markings,
    /// The fields above as a map to convert with, rebuilt by
    /// [`refresh_tempo`](Project::refresh_tempo) and
    /// [`set_tempo_map`](Project::set_tempo_map) whenever they change.
    #[serde(skip)]
    pub(super) map: Arc<TempoMap>,
    pub master: Arc<Part>,
    /// The song's parts and the parts of every nest (`Part::nest`), in
    /// order.
    pub parts: Vec<Arc<Part>>,
    /// The nests (subprojects), by id: see `model/nest.rs`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "nest::as_list")]
    pub nests: BTreeMap<NestId, Arc<Nest>>,
    /// Free-form data for extensions, saved with the project.
    #[serde(default)]
    pub meta: Map<String, Value>,
    /// The files that paw keeps as bytes: those of extensions in `ext/`,
    /// and the project's templates in `templates/` (`model/sections.rs`).
    #[serde(default, skip_serializing_if = "sections::Sections::is_empty")]
    pub sections: sections::Sections,
    /// The definitions of the linked racks: see `model/racks.rs`.
    #[serde(default, skip_serializing_if = "linked::Defs::is_empty")]
    pub racks: linked::Defs<RackDef>,
    /// The definitions of the linked clips: see `model/links.rs`.
    #[serde(default, skip_serializing_if = "linked::Defs::is_empty")]
    pub linked_notes: linked::Defs<NotesDef>,
    /// Where clips were last found: see [`Project::find_clip`].
    #[serde(skip)]
    pub(super) places: Places,
    /// What [`Project::settle_routes`] left out when the project was read.
    #[serde(skip)]
    pub(super) route_problems: Vec<String>,
}

/// Where each clip was last seen, by id: its part and its place there.
/// Only a hint, checked before it is used, and shared by every copy of a
/// project (which mostly keep their clips where they were), so that finding
/// a clip does not cost a look through every clip of the project.
#[derive(Clone, Default)]
pub(super) struct Places(Arc<std::sync::Mutex<std::collections::HashMap<Id, (Id, usize)>>>);

impl std::fmt::Debug for Places {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Places")
    }
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: "untitled".into(),
            tempo: 120.0,
            sig_num: 4,
            sig_den: 4,
            tempo_ramp: false,
            tempo_changes: Vec::new(),
            sig_changes: Vec::new(),
            key: None,
            frame_rate: None,
            markings: Markings::default(),
            map: Arc::new(TempoMap::default()),
            master: Arc::new(Part::root_master()),
            parts: Vec::new(),
            nests: BTreeMap::new(),
            meta: Map::new(),
            sections: sections::Sections::default(),
            racks: linked::Defs::default(),
            linked_notes: linked::Defs::default(),
            places: Places::default(),
            route_problems: Vec::new(),
        }
    }
}

/// A tempo change along the song.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TempoChange {
    pub beat: f64,
    pub bpm: f64,
    /// Ramp to the next change's tempo instead of holding this one.
    #[serde(default, skip_serializing_if = "is_default")]
    pub ramp: bool,
}

/// A time signature starting a bar at a beat.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SigChange {
    pub beat: f64,
    pub num: u32,
    pub den: u32,
}

impl Project {
    /// Give the notes that have none an id (see `Note::id`), looking only at
    /// the clips that are not the very same as in `before` (the state the
    /// last naming saw), and touching only those that need it.
    pub fn name_notes(&mut self, before: &Project) -> bool {
        self.name_notes_since(&before.parts, &before.master)
    }

    /// [`name_notes`](Self::name_notes), with only the parts of `before`.
    pub(crate) fn name_notes_since(&mut self, before: &[Arc<Part>], master: &Arc<Part>) -> bool {
        let mut named = false;
        let mut old_parts = ById::new(before, |t: &Arc<Part>| t.id);
        let parts = self.parts.iter_mut().chain(std::iter::once(&mut self.master));
        for part in parts {
            let old = if part.id == master.id {
                Some(master)
            } else {
                old_parts.find(part.id)
            };
            if old.is_some_and(|o| Arc::ptr_eq(o, part)) {
                continue;
            }
            let (old_clips, places) = changed_clips(old.map(|o| &o.clips), &part.clips);
            let mut old_clips = ByKey::new(&old_clips[..], |c: &&Arc<Clip>| c.id);
            // The places of the clips that this state changed and that have
            // notes to name.
            let needs: Vec<usize> = part
                .clips
                .range(places.clone())
                .zip(places)
                .map(|(c, i)| (i, c))
                .filter(|(_, c)| match &c.content {
                    _ if old_clips.find(c.id).is_some_and(|o| Arc::ptr_eq(o, *c)) => false,
                    ClipContent::Midi { notes, .. } => !notes.unnamed().is_empty(),
                    _ => false,
                })
                .map(|(i, _)| i)
                .collect();
            if needs.is_empty() {
                continue;
            }
            let clips = &mut Arc::make_mut(part).clips;
            for i in needs {
                if let ClipContent::Midi { notes, .. } = &mut Arc::make_mut(&mut clips[i]).content {
                    named |= name_notes(notes);
                }
            }
        }
        named
    }

    /// About how many bytes this project holds that `before` does not
    /// share with it: what keeping it as a step of the undo history costs.
    pub(crate) fn weight_over(before: &Project, project: &Project) -> usize {
        use std::mem::size_of;
        let mut old = ById::new(&before.parts, |t: &Arc<Part>| t.id);
        let mut bytes = 0;
        for part in project.all_parts() {
            let was = if part.id == before.master.id {
                Some(&before.master)
            } else {
                old.find(part.id)
            };
            if was.is_some_and(|w| Arc::ptr_eq(w, part)) {
                continue;
            }
            bytes += size_of::<Part>();
            bytes += part.clips.weight_over(was.map(|w| &w.clips));
            let (old_clips, places) = changed_clips(was.map(|w| &w.clips), &part.clips);
            let mut clips = ByKey::new(&old_clips[..], |c: &&Arc<Clip>| c.id);
            for clip in part.clips.range(places) {
                let was = clips.find(clip.id);
                if !was.is_some_and(|c| Arc::ptr_eq(c, clip)) {
                    bytes += clip.weight_over(was.map(|c| &***c));
                }
            }
            let mut devices = ById::new(was.map_or(&[][..], |w| w.devices()), |d: &Arc<DeviceInst>| d.id);
            for device in part.devices() {
                if !devices.find(device.id).is_some_and(|d| Arc::ptr_eq(d, device)) {
                    bytes += size_of::<DeviceInst>()
                        + device.state.as_ref().map_or(0, String::len)
                        + device.params.len() * 48;
                }
            }
            bytes += part.curve_lanes().map(|l| l.points.len() * 16).sum::<usize>();
        }
        bytes
    }

    /// Every part including the master part, which comes last.
    pub fn all_parts(&self) -> impl Iterator<Item = &Arc<Part>> {
        self.parts.iter().chain(std::iter::once(&self.master))
    }

    pub fn part(&self, id: Id) -> Option<&Arc<Part>> {
        self.all_parts().find(|t| t.id == id)
    }

    pub fn part_mut(&mut self, id: Id) -> Option<&mut Part> {
        let part = if id == self.master.id {
            &mut self.master
        } else {
            self.parts.iter_mut().find(|t| t.id == id)?
        };
        Some(Arc::make_mut(part))
    }

    /// The part that holds a device, and the device's position in its chain.
    pub fn find_device(&self, id: Id) -> Option<(Id, usize)> {
        self.all_parts()
            .find_map(|t| t.devices().iter().position(|d| d.id == id).map(|i| (t.id, i)))
    }

    /// The part that holds curve or state lane `id`.
    pub(crate) fn find_lane(&self, id: Id) -> Option<Id> {
        self.all_parts().find(|t| t.curve_lane(id).is_some()).map(|t| t.id)
    }

    pub(crate) fn lane(&self, id: Id) -> Option<&Arc<Lane>> {
        self.all_parts().find_map(|t| t.curve_lane(id))
    }

    pub(crate) fn lane_mut(&mut self, id: Id) -> Option<&mut Lane> {
        let part = self.find_lane(id)?;
        self.part_mut(part)?.curve_lane_mut(id)
    }

    /// The part that holds a clip, and the clip's index on it.
    ///
    /// Where the clip was last found is looked at first, and the places
    /// beside it (a clip taken out or put in before it moves it by one).
    /// Only when it is not there are all the clips looked through, and the
    /// place of each is remembered.
    pub fn find_clip(&self, id: Id) -> Option<(Id, usize)> {
        let mut places = self.places.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&(part, index)) = places.get(&id)
            && let Some(t) = self.part(part)
        {
            let near = [index, index.wrapping_sub(1), index + 1];
            if let Some(&at) = near.iter().find(|&&i| t.clips.get(i).is_some_and(|c| c.id == id)) {
                places.insert(id, (part, at));
                return Some((part, at));
            }
        }
        places.clear();
        let mut found = None;
        for t in self.all_parts() {
            for (i, c) in t.clips.iter().enumerate() {
                places.insert(c.id, (t.id, i));
                if c.id == id && found.is_none() {
                    found = Some((t.id, i));
                }
            }
        }
        found
    }

    /// Remember where a clip is, having just put it there.
    pub(crate) fn found_clip(&self, id: Id, part: Id, index: usize) {
        let mut places = self.places.0.lock().unwrap_or_else(|e| e.into_inner());
        places.insert(id, (part, index));
    }

    pub fn device(&self, id: Id) -> Option<&Arc<DeviceInst>> {
        let (part, index) = self.find_device(id)?;
        Some(&self.part(part)?.devices()[index])
    }

    /// A clip on the timeline or off it, for cues.
    pub fn clip(&self, id: Id) -> Option<&Arc<Clip>> {
        if let Some((part, index)) = self.find_clip(id) {
            return Some(&self.part(part)?.clips[index]);
        }
        let (part, index) = self.find_cue_clip(id)?;
        Some(&self.part(part)?.cues[index])
    }

    /// The part that holds a clip off the timeline, and the clip's index
    /// among its cue clips.
    pub fn find_cue_clip(&self, id: Id) -> Option<(Id, usize)> {
        self.all_parts()
            .find_map(|t| t.cues.iter().position(|c| c.id == id).map(|i| (t.id, i)))
    }


    pub fn device_mut(&mut self, id: Id) -> Option<&mut DeviceInst> {
        let (part, index) = self.find_device(id)?;
        Some(Arc::make_mut(self.part_mut(part)?.devices_in_place_mut().get_mut(index)?))
    }

    /// A clip on the timeline or off it, to change.
    pub fn clip_mut(&mut self, id: Id) -> Option<&mut Clip> {
        if let Some((part, index)) = self.find_clip(id) {
            return Some(Arc::make_mut(&mut self.part_mut(part)?.clips[index]));
        }
        let (part, index) = self.find_cue_clip(id)?;
        Some(Arc::make_mut(&mut self.part_mut(part)?.cues[index]))
    }

    // The lookups of an edit: each gives an error with the text that Lua
    // sees when the thing is not there.

    /// Part `id`, to change, or the error "no part `id`".
    pub fn part_in(&mut self, id: Id) -> anyhow::Result<&mut Part> {
        self.part_mut(id).ok_or_else(|| anyhow::anyhow!("no part {id}"))
    }

    /// Clip `id`, to change, or the error "no clip `id`".
    pub fn clip_in(&mut self, id: Id) -> anyhow::Result<&mut Clip> {
        self.clip_mut(id).ok_or_else(|| anyhow::anyhow!("no clip {id}"))
    }

    /// Clip `id`, on a lane or cued, or the error "no clip `id`".
    pub fn need_clip(&self, id: Id) -> anyhow::Result<&Arc<Clip>> {
        self.clip(id).ok_or_else(|| anyhow::anyhow!("no clip {id}"))
    }

    /// Clip `id` on a lane and the part that holds it, or the error
    /// "no clip `id`". A cued clip is not on a lane.
    pub fn need_clip_on_lane(&self, id: Id) -> anyhow::Result<(Id, &Arc<Clip>)> {
        let (part, index) = self.find_clip(id).ok_or_else(|| anyhow::anyhow!("no clip {id}"))?;
        let clip = self.part(part).and_then(|p| p.clips.get(index)).ok_or_else(|| anyhow::anyhow!("no clip {id}"))?;
        Ok((part, clip))
    }

    /// The notes and moves of MIDI clip `id`, or the error that says what
    /// clip `id` is instead.
    pub fn midi(&self, id: Id) -> anyhow::Result<(&Notes, &[Control])> {
        match &self.need_clip(id)?.content {
            ClipContent::Midi { notes, controls } => Ok((notes, controls)),
            other => Err(not_midi(id, other)),
        }
    }

    /// The notes and moves of MIDI clip `id`, to change, or the error that
    /// says what clip `id` is instead.
    pub fn midi_in(&mut self, id: Id) -> anyhow::Result<(&mut Notes, &mut Vec<Control>)> {
        match &mut self.clip_in(id)?.content {
            ClipContent::Midi { notes, controls } => Ok((notes, controls)),
            other => Err(not_midi(id, other)),
        }
    }

    /// Device `id`, to change, or the error "no device `id`".
    pub fn device_in(&mut self, id: Id) -> anyhow::Result<&mut DeviceInst> {
        self.device_mut(id).ok_or_else(|| anyhow::anyhow!("no device {id}"))
    }

    /// Lane `id`, to change, or the error "no lane `id`".
    pub(crate) fn lane_in(&mut self, id: Id) -> anyhow::Result<&mut Lane> {
        self.lane_mut(id).ok_or_else(|| anyhow::anyhow!("no lane {id}"))
    }

    /// The largest id in use.
    pub fn max_id(&self) -> Id {
        let mut max = 0;
        self.ids(&mut |_, id| max = max.max(id));
        max
    }

    /// The tempo map, for converting between beats, seconds and bars.
    pub fn tempo_map(&self) -> &Arc<TempoMap> {
        &self.map
    }

    /// A hash of the tempo and signature points: the same points give the
    /// same stamp, so an undo gives the old stamp back. 53 bits, so that
    /// Lua holds it exactly.
    pub fn tempo_stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (self.tempo.to_bits(), self.tempo_ramp, self.sig_num, self.sig_den).hash(&mut hash);
        for c in &self.tempo_changes {
            (c.beat.to_bits(), c.bpm.to_bits(), c.ramp).hash(&mut hash);
        }
        // Between the two lists, so that a tempo point never reads as a signature.
        u8::MAX.hash(&mut hash);
        for c in &self.sig_changes {
            (c.beat.to_bits(), c.num, c.den).hash(&mut hash);
        }
        hash.finish() >> 11
    }

    /// Every tempo point, the start's first.
    pub fn tempo_points(&self) -> Vec<TempoPoint> {
        let first = TempoPoint {
            beat: 0.0,
            bpm: self.tempo,
            ramp: self.tempo_ramp,
        };
        std::iter::once(first)
            .chain(self.tempo_changes.iter().map(|c| TempoPoint {
                beat: c.beat,
                bpm: c.bpm,
                ramp: c.ramp,
            }))
            .collect()
    }

    /// Every signature point, the start's first.
    pub fn sig_points(&self) -> Vec<SigPoint> {
        let first = SigPoint {
            beat: 0.0,
            num: self.sig_num,
            den: self.sig_den,
        };
        std::iter::once(first)
            .chain(self.sig_changes.iter().map(|c| SigPoint {
                beat: c.beat,
                num: c.num,
                den: c.den,
            }))
            .collect()
    }

    /// Build the map again from the tempo and signature fields, after they
    /// were set or read from a file, and tidy the fields as the map has them.
    pub fn refresh_tempo(&mut self) {
        let map = TempoMap::new(&self.tempo_points(), &self.sig_points());
        self.set_tempo_map(map);
    }

    /// Take the tempo and signature points of `map`.
    pub fn set_tempo_map(&mut self, map: TempoMap) {
        let mut tempos = map.tempos();
        let first = tempos.next().expect("a map has a first tempo");
        self.tempo = first.bpm;
        self.tempo_ramp = first.ramp;
        self.tempo_changes = tempos
            .map(|p| TempoChange {
                beat: p.beat,
                bpm: p.bpm,
                ramp: p.ramp,
            })
            .collect();
        let mut sigs = map.signatures();
        let first = sigs.next().expect("a map has a first signature");
        (self.sig_num, self.sig_den) = (first.num, first.den);
        self.sig_changes = sigs
            .map(|p| SigChange {
                beat: p.beat,
                num: p.num,
                den: p.den,
            })
            .collect();
        self.map = Arc::new(map);
    }

    /// Change the song to a new tempo map, and keep what plays at a time on
    /// its time ([`Project::keep_times`]). A mark that holds a time gets its
    /// beat in the new map: a mark of the song, and a mark of a nest that
    /// follows the song's tempo.
    pub(crate) fn retime(&mut self, map: TempoMap) {
        let was = self.clone();
        self.markings.hold(&map);
        self.set_tempo_map(map);
        self.keep_times(&was);
        self.hold_nest_marks(|n| !n.has_own_tempo());
    }

    /// Keep the sound of each clip after a change of the tempo of the song
    /// or of a nest: `was` is the project before it. A block keeps the beats
    /// of its nest ([`Project::fit_blocks`]). An audio clip moves as its
    /// timebase says, in the tempo of its place ([`Project::clip_map`]): it
    /// keeps its length (and fades) in seconds, and its start in seconds or
    /// in beats. Where its part plays in more places, it keeps its seconds
    /// in each of them ([`Project::cover_places`]). MIDI clips and automation
    /// stay on their beats.
    pub(crate) fn keep_times(&mut self, was: &Project) {
        self.fit_blocks(was);
        let places: BTreeSet<Option<NestId>> = self.all_parts().map(|t| t.nest).collect();
        for place in places {
            let (old, map) = (was.clip_map(place), self.clip_map(place));
            if !old.tempos().eq(map.tempos()) {
                self.retime_audio(place, &old, &map);
            }
        }
        self.cover_places(was);
    }

    /// Make the audio clips inside nests as long as the place that needs the
    /// most beats for the seconds that they played there in `was`: that
    /// place gives the end and its fade. Another place then plays more of
    /// the file. A stretched clip stays on its beats.
    fn cover_places(&mut self, was: &Project) {
        let mut longer = Vec::new();
        for part in self.parts.iter().filter(|part| part.nest.is_some()) {
            let sounds = |clip: &&Arc<Clip>| {
                matches!(clip.content, ClipContent::Audio { .. }) && clip.timebase != Some(Timebase::Stretch)
            };
            if part.clips.iter().find(sounds).is_none() {
                continue;
            }
            let places: Vec<_> = Place::all(was, part.id()).into_iter().zip(Place::all(self, part.id())).collect();
            if places.len() < 2 {
                continue;
            }
            for clip in part.clips.iter().filter(sounds) {
                let Some(before) = was.clip(clip.id) else { continue };
                let old_end = before.start + before.length;
                let ends = places.iter().map(|(old, now)| {
                    let end = now.beat_after(clip.start, old.seconds_between(before.start, old_end));
                    let fade = old.seconds_between(old_end - before.fade_out, old_end);
                    (end - clip.start, end - now.beat_after(end, -fade))
                });
                if let Some((length, fade_out)) = ends.max_by(|a, b| a.0.total_cmp(&b.0))
                    && length > clip.length + paw_types::tempo::EPS
                {
                    longer.push((clip.id, length, fade_out));
                }
            }
        }
        for (id, length, fade_out) in longer {
            let clip = self.clip_mut(id).expect("a clip of the project");
            (clip.length, clip.fade_out) = (length, fade_out);
        }
    }

    /// Move the audio clips of the parts of `place` as their timebase says,
    /// when the tempo of that place changes from `old` to `map`.
    fn retime_audio(&mut self, place: Option<NestId>, old: &TempoMap, map: &TempoMap) {
        let parts = std::iter::once(&mut self.master).chain(self.parts.iter_mut());
        for part in parts.filter(|t| t.nest == place) {
            let audio = |c: &Arc<Clip>| matches!(c.content, ClipContent::Audio { .. });
            if !part.clips.iter().any(audio) {
                continue;
            }
            for clip in Arc::make_mut(part).clips.iter_mut().filter(|c| audio(c)) {
                let s0 = old.seconds(clip.start);
                let s1 = old.seconds(clip.start + clip.length);
                if clip.timebase == Some(Timebase::Stretch) {
                    // Everything stays on its beats; the sound is stretched
                    // as much more as the clip now lasts longer.
                    let now = map.seconds_between(clip.start, clip.start + clip.length);
                    let (lo, hi) = super::RATIO_RANGE;
                    let stretch = (clip.stretch.0 * now / (s1 - s0)).clamp(lo, hi);
                    if (stretch - clip.stretch.0).abs() > 1e-12 {
                        Arc::make_mut(clip).stretch = Factor(stretch);
                    }
                    continue;
                }
                let fade_in = old.seconds(clip.start + clip.fade_in) - s0;
                let fade_out = s1 - old.seconds(clip.start + clip.length - clip.fade_out);
                let start = match clip.timebase.unwrap_or_default() {
                    Timebase::Time => map.beat(s0).max(0.0),
                    Timebase::Beats | Timebase::Stretch => clip.start,
                };
                let n0 = map.seconds(start);
                let end = map.beat(n0 + (s1 - s0));
                let moved = (
                    start,
                    end - start,
                    if clip.fade_in > 0.0 {
                        map.beat(n0 + fade_in) - start
                    } else {
                        0.0
                    },
                    if clip.fade_out > 0.0 {
                        end - map.beat(n0 + (s1 - s0) - fade_out)
                    } else {
                        0.0
                    },
                );
                let same = |a: f64, b: f64| (a - b).abs() < 1e-12;
                if !(same(moved.0, clip.start)
                    && same(moved.1, clip.length)
                    && same(moved.2, clip.fade_in)
                    && same(moved.3, clip.fade_out))
                {
                    // What repeats keeps its length in seconds as the sound does.
                    let repeat = clip.loop_length.map(|beats| {
                        let seconds = old.seconds_between(clip.start, clip.start + beats);
                        (map.beat(n0 + seconds) - start, beats)
                    });
                    let c = Arc::make_mut(clip);
                    (c.start, c.length, c.fade_in, c.fade_out) = moved;
                    if let Some((length, beats)) = repeat {
                        c.loop_start *= length / beats;
                        c.loop_length = Some(length);
                    }
                }
            }
        }
    }

    /// Whether the map was built from the fields as they are now.
    pub fn tempo_is_current(&self) -> bool {
        let m = &self.map;
        m.tempos().eq(self.tempo_points()) && m.signatures().eq(self.sig_points())
    }

    /// Where the song's last clip ends, in beats.
    pub fn end(&self) -> f64 {
        self.all_parts()
            .filter(|t| t.nest.is_none())
            .flat_map(|t| t.clips.iter().map(|c| c.start + c.length))
            .fold(0.0, f64::max)
    }
}

/// The error for clip `id` that holds `content`, not notes.
fn not_midi(id: Id, content: &ClipContent) -> anyhow::Error {
    match content {
        ClipContent::Audio { .. } => anyhow::anyhow!("clip {id} is an audio clip"),
        other => anyhow::anyhow!("clip {id} is a clip of the kind `{}`", other.kind()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Send;

    /// A project as files were written before parts had a height of their
    /// own and before anything could lie hidden before a clip's start.
    const OLD: &str = r#"{
        "name": "old", "tempo": 120.0, "sig_num": 4, "sig_den": 4,
        "master": { "id": 0, "name": "Master", "volume": 0.0, "pan": 0.0, "mute": false,
            "solo": false, "output": null, "sends": [], "devices": [],
            "clips": [], "color": null },
        "parts": [{ "id": 1, "name": "Keys", "volume": -3.0, "pan": 0.0, "mute": false,
            "solo": false, "output": null, "sends": [], "devices": [],
            "color": null,
            "clips": [{ "id": 2, "name": "riff", "start": 4.0, "length": 4.0, "muted": false,
                "content": { "kind": "midi",
                    "notes": [{ "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 90 }],
                    "controls": [{ "start": 0.5, "type": "cc", "number": 1, "value": 0.5 }] } }] }]
    }"#;

    #[test]
    fn an_old_project_loads_unchanged() {
        let project: Project = serde_json::from_str(OLD).expect("an old project loads");
        project.validate().expect("and is valid");
        let part = &project.parts[0];
        assert_eq!(
            part.height, None,
            "a part is as tall as the zoom makes it"
        );
        let ClipContent::Midi { notes, controls } = &part.clips[0].content else {
            panic!("a MIDI clip");
        };
        assert_eq!((notes.len(), controls.len()), (1, 1));
        let saved = serde_json::to_string(&project).unwrap();
        assert!(!saved.contains("height"), "and is saved as it was: {saved}");
    }

    fn gain(id: Id) -> DeviceInst {
        serde_json::from_value(serde_json::json!({ "id": id, "kind": "gain", "bypass": false, "params": {} })).unwrap()
    }

    #[test]
    fn a_route_group_or_side_chain_to_a_part_the_project_does_not_have_is_refused() {
        type BreakIt = fn(&mut Part);
        type BreakProject = fn(&mut Project);
        let mut project: Project = serde_json::from_str(OLD).unwrap();
        let send_to_itself: BreakProject = |p| p.set_sends(1, &[Send { target: 1, level: 0.0, pre: false }]);
        send_to_itself(&mut project);
        let error = project.validate().expect_err("a send to itself");
        assert_eq!(error.to_string(), "part 1 (Keys) is routed to part 1, which it cannot be");
        let cases: [(&str, BreakIt); 3] = [
            ("part 1 (Keys) is in the group 9, which the project does not have", |t| t.parent = Some(9)),
            ("device 5 of part 1 (Keys) is routed to part 9, which the project does not have", |t| {
                let mut device = gain(5);
                device.sidechain = Some(9);
                t.devices_mut().unwrap().push(Arc::new(device));
            }),
            ("device 5 of part 1 (Keys) is routed to part 9, which the project does not have", |t| {
                let mut device = gain(5);
                device.outputs.insert(2, 9);
                t.devices_mut().unwrap().push(Arc::new(device));
            }),
        ];
        for (want, break_it) in cases {
            let mut project: Project = serde_json::from_str(OLD).unwrap();
            break_it(Arc::make_mut(&mut project.parts[0]));
            let error = project.validate().expect_err(want);
            assert_eq!(error.to_string(), want);
        }
    }

    #[test]
    fn a_height_and_hidden_moves_are_kept() {
        let mut project: Project = serde_json::from_str(OLD).unwrap();
        let part = Arc::make_mut(&mut project.parts[0]);
        part.height = Some(2.5);
        let clip = Arc::make_mut(&mut part.clips[0]);
        if let ClipContent::Midi { notes, controls } = &mut clip.content {
            notes[0].start = -1.0;
            controls[0].start = -0.5;
        }
        project
            .validate()
            .expect("notes and moves before the start are allowed");
        let again: Project =
            serde_json::from_str(&serde_json::to_string(&project).unwrap()).unwrap();
        assert_eq!(again.parts[0].height, Some(2.5));
    }
}

#[cfg(test)]
mod tempo_tests {
    use super::*;

    #[test]
    fn one_tempo_saves_as_before() {
        let p = Project::default();
        let text = serde_json::to_value(&p).unwrap();
        let o = text.as_object().unwrap();
        assert!(!o.contains_key("tempo_changes") && !o.contains_key("sig_changes"));
        assert!(!o.contains_key("tempo_ramp") && !o.contains_key("map"));
        assert_eq!(o["tempo"], 120.0);
    }

    #[test]
    fn changes_load_into_the_map() {
        let mut v = serde_json::to_value(Project::default()).unwrap();
        v["tempo"] = 100.0.into();
        v["tempo_ramp"] = true.into();
        v["tempo_changes"] = serde_json::json!([{"beat": 8, "bpm": 50}, {"beat": 4, "bpm": 200}]);
        v["sig_changes"] = serde_json::json!([{"beat": 16, "num": 6, "den": 8}]);
        let mut p: Project = serde_json::from_value(v).unwrap();
        p.validate().unwrap();
        p.refresh_tempo();
        assert!(p.tempo_is_current());
        assert_eq!(p.tempo_changes[0].beat, 4.0, "kept in order");
        let m = p.tempo_map();
        // 100 to 200 over four beats, linear in time: 4 * 60 / 150 s.
        assert!((m.seconds(4.0) - 1.6).abs() < 1e-12);
        assert_eq!(m.signature(17.0), (6, 8));
        let back = serde_json::to_value(&p).unwrap();
        assert_eq!(back["tempo_changes"].as_array().unwrap().len(), 2);
    }
}
