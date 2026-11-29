# The mix as nodes: the design of bundle MX

Status: design for the owner, nothing built. Date: 2026-11-29. Base:
main at b7bf4faf. It is the checkpoint after bundle LA (lanes and takes),
it answers the 13 questions of the product owner, and it gives the build
tickets of bundle MX. The proposed ADRs 0051 to 0055 record its
decisions for the owner.

The owner said, on 2026-11-23 (round 2.1 of the joint plan, ADR 0027):

```text
I think those might belong to lanes better, and likely only specific
lanes that would allow you to record, right? Let's refine
```

and, in round 2.2 (ADR 0024):

```text
I think having both a project graph as well as being able to
view/edit/export a container graph makes sense to me. We should compose
the project graph from its building pieces.
```

The words are those of the architecture plan: part, lane, take, clip,
node, strip, bus, send, VCA, master, wire, part graph and project graph.
The keys obey the key rule (`docs/reference/key-rule.md`). The design
obeys ADR 0008, 0011, 0024, 0026, 0027, 0032, 0034, 0037, 0046 and 0047,
and the plan sections V2.2 to V2.7 and V2.16 of
`backlog/docs/designs/architecture-plan.md`.

Contents:

1. The checkpoint: today's mix from real screens and files
2. The goal and the limits
3. The model
4. The engine and the sync
5. The files
6. The user's view
7. Nests
8. Undo, events and the API
9. Speed
10. Risks and their tests
11. Questions for the owner
12. Build tickets

Legend of the screens. Each screen is text, as a golden file of the
terminal keeps it. The colors are gone, so a lit chip looks the same as
a chip that is off.

| Glyph | Meaning |
| --- | --- |
| `▌` `█` in the part column | The stripe of a part, and of the part of the cursor |
| `▾` `▸` in the part column | Open or folded lanes and child parts |
| `▏ ↳` | A lane row of the part above it |
| `♩` `∿` | A MIDI lane, an audio lane |
| `M S R I` | The chips mute, solo, arm and input |
| `bus` | The head of the part is a bus: other parts feed it |
| `vca 3` | The head of the part is a VCA with three members |
| `←2` | Two sends come into the bus |
| `↗1` | The strip sends to one bus |
| `⧉` | A subproject (a nest) |
| `∅` | A lane that feeds no strip, so it is silent |
| `╭─Drums─╮` in the mixer | The columns of the group Drums |
| `›` in the mixer | More columns to the right |
| `F` | The part is frozen |

---

## 1. The checkpoint: today's mix from real screens and files

### 1.1 How the screens and files were made

The screens come from a dev paw of the branch, run with
`tests/tools/run.sh --clean --no-plugins --audio null --headless` and
scratch `HOME` and `XDG_*` folders. A Lua script made a song, took each
screen with `paw.api.ui_frame_snapshot(w, h)` at 80 by 24 and at 120 by
40, and saved the project with `:w` to a scratch folder. The song has
these parts:

| Part | What it has |
| --- | --- |
| Drums | A group (`paw.groups.make`) over Kick and Snare |
| Kick, Snare | A MIDI clip each, into the `drums` device |
| Bass | A MIDI clip and an audio clip, so two lanes (Notes and Audio), into `synth` and `compressor`, and a send to Reverb at -9 dB |
| Vocal | An audio clip with two takes, armed, and a send to Reverb at -12 dB |
| Pad | A MIDI clip into `synth`, frozen (`paw.freeze.freeze`) |
| Reverb | A `delay` and no clips: the return of the two sends |
| Rhythm | A VCA (`paw.vca.make`) over Kick, Snare and Bass |
| Bridge | A subproject over bars 1 to 4 (`:nest.new Bridge 4`) |

The before half of each pair in [the user's view](#6-the-users-view) and [nests](#7-nests) is a real
screen. One more real screen follows: `za` on Vocal, a part with two
takes, after LA.

Screen 1.1, real, 80 by 24: `za` on Vocal.

```text
 Song 1.1           │1       3      ▕5       7       9       11      13      15
 1 ▾▌ Drums    MSRI │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 │▌ Kick     MSRI │▏kick                           ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ╰▌ Snare    MSRI │▏snare                          ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 4  ▌ Bass     MSRI │▏bass line      ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ────────────────▏   ▏   ▏   ▏   ▏   ▏   ▏
 5  █ Vocal    MSRI │▏verse vox ‹2/2›▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    █in ─────── 0.0 │────────────────▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 6  ▌ Pad    F MSRI │▏pad                            ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 7  ▌ Reverb   MSRI │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 8  ▌ Rhythm   MSRI │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
        o new part  │
                    │
                    │
    ▌ Master        │
    ▌   ▀▀▀▀▀▀▀ 0.0 │
 NORMAL·arrange  ■ 1.1.00 │ 120 bpm 4/4                              ● untitled
no fold here: `zf` makes one
```

### 1.2 The saved folder

The tree of the saved song, with the files of today's layout:

```text
song/
├── project.toml          name, tempo, meter, the order of the parts, nests
├── media.json            the hash and the probe of each sound file
├── media/Pad-frozen-1795956015-24.wav
├── screen.json
├── master/
│   ├── part.json         the master: a part with id 0
│   └── devices.json
├── parts/
│   ├── Bass/
│   │   ├── part.json     volume, pan, mute, solo, armed, output, sends, meta.vcas
│   │   ├── devices.json  synth, compressor
│   │   └── lanes/
│   │       ├── Notes/lane.json, takes/1/take.json, takes/1/bass-line.midi2
│   │       └── Audio/lane.json, takes/1/take.json
│   ├── Drums/part.json   meta.group_head, devices.json (empty)
│   ├── Kick/part.json    output 31, parent 31, meta.vcas
│   ├── Pad/part.json     meta.frozen with the file and its key
│   ├── Rhythm/part.json  meta.vca
│   ├── Vocal/part.json   armed, sends; lanes/Audio/
│   ├── Reverb/, Snare/, Bridge/ (lanes/Subprojects/)
└── nests/Bridge/
    ├── nest.toml
    ├── master/part.json, master/devices.json
    └── parts/Part-1/part.json, devices.json
```

The part file of Bass, today:

```json
{
  "armed": false,
  "clip_lanes": ["Notes", "Audio"],
  "color": null,
  "id": 11,
  "meta": { "vcas": [32] },
  "monitor": false,
  "mute": false,
  "name": "Bass",
  "output": null,
  "pan": 0.0,
  "sends": [{ "level": -9.0, "target": 29 }],
  "solo": false,
  "volume": 0.0
}
```

The part files of Kick, Drums and Rhythm, today (the keys that differ
from Bass):

```json
{ "name": "Kick",   "output": 31, "parent": 31, "meta": { "vcas": [32] } }
{ "name": "Drums",  "output": null, "meta": { "group_head": true } }
{ "name": "Rhythm", "output": null, "meta": { "vca": true } }
```

The lane file of the audio lane of Vocal, today. It has no arm and no
mute:

```json
{ "active": 23, "id": 22, "kind": "audio", "name": "Audio", "takes": ["1"] }
```

The master is a part folder with id 0, the same keys as any part, and
an empty list of sends (`master/part.json`).

### 1.3 The problems

| # | Problem | Evidence |
| --- | --- | --- |
| P1 | Every part has a slot in the engine, also a group, a VCA and the host of a subproject. A VCA carries no audio, but it takes a slot and runs in the schedule. | `crates/paw-core/src/sync/mod.rs:340` (`part_slot`), `crates/paw-engine/src/engine/mod.rs:60` (1024 slots) |
| P2 | The head of each part shows `M S R I`, also where arm and input mean nothing: the group Drums, the return Reverb and the VCA Rhythm. | Screen 6.1 before, `runtime/lua/paw/heads/pieces.tl:243-272` |
| P3 | Arm, input and monitor are fields of the part. Bass has a MIDI lane and an audio lane, and it can arm both or neither. The recorder takes audio from an armed part with an input and notes from the others, so one part never records both, and Vocal, armed with no input, records notes into a part of audio. | `crates/paw-core/src/model.rs:164-202`, `crates/paw-core/src/session/recording.rs:284-300` |
| P4 | The core reads keys of the runtime from `meta`: `vca`, `vcas` and `frozen`. The files keep them, and `K` on Bass shows `meta vcas (paw)` to the user. | `crates/paw-core/src/sync/automation.rs:143-160`, `crates/paw-core/src/freeze.rs:46-76`, screen 6.3 before |
| P5 | A group is two facts that can disagree: `parent` and `output`. `paw.groups.make` sets `output` only when it was empty or the old group, so a member can keep its own output while its row is inside the group. | `parts/Kick/part.json` (both 31), `runtime/lua/paw/groups.tl:333-336` |
| P6 | paw has no folder that does not sum, and no bus or return as a kind of part. The master is a part with id 0 that the checks treat apart, and an output of `None` means the master. | `crates/paw-core/src/model.rs:64`, `model.rs:1902`, `model.rs:1982` |
| P7 | The mixer shows parts, not the mix. Its title counts 9 parts, with the group, the VCA and the host row. At 80 columns no mark tells which parts are in a group. The VCA is the last column. A folded group still draws its members, and `h` and `l` cannot reach them. | Screens 6.4 and 6.5 before, `runtime/lua/paw/views/mixer.lua:314-323`, `runtime/lua/paw/mixer_rows.lua:256` |
| P8 | Each sync does work over all parts for each edit: `mix()` with `soloed_parts`, `solo_paths` and `vcas_of`, which filters all parts for each part; `inputs()`; `routing_of`, which builds every route again; `removed_parts`, with a cost of the square of the parts; and `deliver_clips`, which serializes the clips of each part with a device that takes clips. On 200 parts, a fader key pays for 200 parts. | `sync/mod.rs:628-668`, `sync/automation.rs:148-161`, `sync/mod.rs:671-728`, `sync/routing.rs:127-209`, `sync/mod.rs:839-843`, `sync/mod.rs:878-883`, `sync/devices.rs:33-60` |
| P9 | The chain of a part is in `part.json` under the key `graph`, and its devices are in `devices.json`. No file holds the part graph, and paw-core has no reader or writer of `devices.chain`. | `crates/paw-core/src/session/folder.rs:290-309`, `folder.rs:466-499`, `crates/paw-core/src/chain_schema.rs:10` |
| P10 | A lane has no mute and no arm. The sync sends every clip of a part, with no filter for the take that plays, although the lane names its active take. Each lane has one take today, so nothing wrong plays yet, but a second take of a lane would play with the first. | `crates/paw-core/src/model/lanes.rs:34-53`, `model/lanes.rs:3-7`, `crates/paw-core/src/sync/clips.rs:472` |
| P11 | The arrange view has no rows for the lanes of clips. `za` on Vocal says `no fold here`, and the two lanes of Bass share one row. Only takes (`zt`) and automation lanes (`<Space>aa`) show as rows. | Screen 1.1, `runtime/lua/paw/views/arrange.tl:294-331` |
| P12 | The doc comment of `Part.parent` names `Project::check_parent`, which does not exist. The check is `checked_parent` in the session. | `crates/paw-core/src/model.rs:250-251`, `crates/paw-core/src/session/document/parts.rs:559-584` |
| P13 | The master of a subproject goes into its host row through a branch of its own in `output_of`, and the parts of a nest sit in `Project.parts` with a tag. The mixer inside Bridge shows `Master` with no word of where it goes. | `crates/paw-core/src/sync/routing.rs:215`, `model.rs:95-97`, `model.rs:240-242`, screen 7.1 before |

---

## 2. The goal and the limits

The goals of MX, in order:

1. The fields of the mix leave `Part`. Each part has a part graph of
   nodes and wires, and one head node that its row and its mixer column
   control.
2. paw composes the project graph from the part graphs, again only for
   the parts that changed, and plans one processor slot for each strip,
   bus and master node.
3. Arm, input, monitor and mute are fields of a lane.
4. A group is a part with a bus head, a folder is a part with no head, a
   VCA is a part with a VCA head, and the master is the head of the root
   part.
5. The part graph is saved as `devices.chain`, and
   `:e paw://part/<name>/devices` edits it.
6. Each song of the corpus renders the same bits before and after.
7. A key stays well under 100 ms on 200 parts, and the work of a key is
   in proportion to what it changed.

MX does not do the work of the bundles after it:

| Not in MX | Bundle |
| --- | --- |
| Curve lanes. Automation lanes keep their `Target`, and `Volume` and `Pan` mean the head node of the part. | CV (TASK-315) |
| Render with provenance, and freeze as a render. Freeze keeps `meta.frozen`. | RD (TASK-316) |
| Properties at ports and converters | TY (TASK-317) |
| The graph view, and the mixer as one filter of it | GV (TASK-318) |
| Producers and store wires. The types exist in the plan, and MX writes only live wires. | RD |
| Racks and `racks.json` | B8, G5 (TASK-284) |
| The `outs` split as ports of a strip. Device outputs stay as today. | G8b (TASK-308) |
| CPU figures for each node | TASK-339 |
| Solo safe, and listen before the fader | Later |
| The graphical window (paused) | Later |

---

## 3. The model

### 3.1 The part graph and the head node

The shape follows plan V2.2. MX adds one field, `head`, and the fields
that lanes need.

```rust
pub struct Part {
    // id, name, parent, kind, clips, clip_lanes, lanes, cues, nest,
    // color, meta, height: unchanged
    pub graph: Arc<PartGraph>,        // replaces the fields of the mix
}

pub struct PartGraph {
    pub head: Option<NodeId>,         // None: a folder
    pub nodes: BTreeMap<NodeId, Node>,
    pub wires: Vec<Wire>,             // each wire ends in this part
}
pub struct Node { pub id: NodeId, pub name: String, pub mute: bool, pub body: Body }
pub enum Body {
    Strip(Strip), Bus(Strip), Master(Strip),
    Send(SendNode), Vca(Vca), Io(Io),
}
pub struct Strip {
    pub gain_db: f64,
    pub pan: f64,
    pub solo: bool,
    pub inserts: Inserts,             // today's devices and chain, moved
    pub attr_map: AttrMap,
    pub automation: AutoMode,
}
pub struct Inserts { pub devices: Vec<Arc<DeviceInst>>, pub chain: Option<Arc<Chain>> }
pub struct SendNode { pub level_db: f64, pub pre: bool }
pub struct Vca { pub gain_db: f64, pub solo: bool }
pub struct Io { pub kind: IoKind }    // MIDI out in MX
pub struct Wire { pub from: PortRef, pub to: PortRef, pub arrow: Arrow }
pub struct PortRef { pub end: End, pub port: Option<Word> }
pub enum End { Lane(LaneId), Node(NodeId), Param(NodeId, ParamKey) }
pub enum Arrow { Live, Store }        // MX writes Live only

pub struct ClipLane {                 // named so until CV
    // id, name, kind, takes, active, stack, meta: unchanged
    pub mute: bool,
    pub arm: Option<Arm>,             // Some only if the kind records
}
pub struct Arm { pub armed: bool, pub monitor: bool, pub input: Input }
pub enum Input { Audio(Option<InputChannels>), Midi(Option<MidiInput>) }
```

The head node is the node that the row of the part and its column in
the mixer control. `s`, `M`, `+`, `-`, `[` and `]` on a part row act on
it. A part has at most one head, and its kind gives the part its role:

| The part | Its head | The chips of its row | Its column in the mixer | Made by |
| --- | --- | --- | --- | --- |
| A part that plays | strip | `M S R I` | A strip | `o`, `paw.add_part` |
| A group | bus | `M S` and `bus` | A bus, with a bracket over its children | `<Space>tg` (`:group`) |
| A folder | none | The fold mark only | None, but a bracket over its children | `:group.sum off` |
| A return | bus | `M S` and `bus ←n` | A bus | `:bus.new` |
| A VCA | vca | `M S` and `vca n` | A column in the VCA part of the mixer | `<Space>tv` (`:vca`) |
| The root part | master | The row Master | The master | The project |

`Inserts` keeps today's two fields together, so that `chains::tree_of`
(`crates/paw-core/src/sync/chains.rs:33-41`) works as before. The plan
writes `inserts: Arc<Chain>`; a later bundle can join the two fields
when the devices list and the chain become one.

### 3.2 The roles and their ports

| Role | What it does | Inputs | Outputs | Fields | A slot of its own |
| --- | --- | --- | --- | --- | --- |
| strip | Sums the lanes and nodes that feed it, runs its inserts, its fader and its pan | `in`: audio of lanes and nodes; `notes`: MIDI of lanes | `out` after the fader; `pre` after the inserts, before the fader; `midi` | gain, pan, solo, inserts, automation mode, attribute map | Yes |
| bus | The same as a strip | `in` | `out`, `pre` | The same | Yes |
| master | The strip at the end of a root part | `in` | `out`: the audio device, or the host lane of a nest | The same, with no solo | Yes, slot 0 for the song |
| send | A level from a strip or a bus to another node | `in` | `out` | `level`, `pre` | No: an edge of the slot that feeds it |
| vca | A control of the gain, mute and solo of other strips and buses | None | `gain`, a control output | gain, solo | No: compose adds it to the gains |
| `io midi-out` | A MIDI output port | `notes` | None | port, channel | No: the MIDI output of the slot whose lanes feed it |

The node roles' fields (gain, pan, send level) were a first guess of
ADR 0037. MX ties them to the kernel with the names above.

### 3.3 Lanes that feed strips

A lane feeds a strip through a live wire, `"Notes" -> #41`. The strip
gets the content that the lane plays:

1. The clips of the active take of the lane. A comp comes with TK.
2. With no muted clip, and after the stack of each clip and the stack of
   the lane.
3. Nothing when the lane is muted or feeds no strip.

`Part::plays(clip)` gives that rule in one place (ADR 0046 planned it).
MIDI reaches the inserts of the strip as events, and audio is summed
before the inserts, as today (`crates/paw-engine/src/engine/work.rs:242`
and `work.rs:251`). Two lanes into one strip are two inputs, summed in
the order of the lanes. So Bass, with a MIDI lane and an audio lane,
sounds as it does today: the notes play the synth, and the audio clip
goes through the compressor after it.

### 3.4 One strip for each part by default

The rules:

1. A new part gets a head strip when it is made, so its row has a fader
   at once, as today.
2. A new lane of a part feeds the head of its part.
3. `:lane.strip` gives the lane of the cursor a strip of its own in the
   same part. The new strip goes where the head goes ([where a strip goes: the default output](#35-where-a-strip-goes-the-default-output)), so
   it plays beside the head, not through its inserts.
   `:lane.strip off` sends the lane back to the head and removes the
   strip if nothing else feeds it.
4. A strip that nothing feeds still runs, because a MIDI input can play
   its instrument live.

ADR 0027 says that "a new lane that makes audio gets its own strip by
default". Rule 1 reads it as the first lane of a new part. A strip for
each lane would give Bass two faders, put its audio clip outside its
compressor (the sound changes), and give the mixer a column for each
lane on a song of 200 parts. Question 3 asks the owner to confirm.

### 3.5 Where a strip goes: the default output

The head of a part with no output wire feeds the head of the nearest
ancestor part that has a strip or a bus head. With no such ancestor, it
feeds the master of its root part. A wire from the `out` port of the
head replaces the default. The other strips of the part follow the same
rule.

So a group needs no wire for each member: `parent` alone says where a
member goes, and P5 can no longer happen. A folder has no head, so its
children go one step further up. A wire that leaves the default (a
member of Drums that goes to the master) is a wire in the master's part
graph, and the row of the member shows `→ Master`.

### 3.6 Groups, folders, returns and VCAs

- **A group** is a part with a bus head (ADR 0027, and question 10 of
  the A2 interview). Its own lanes, if it has some, feed its bus with
  its children, as today. Groups nest to any depth, and paw refuses a
  move that makes a cycle.
- **A folder** is a part with no head. `:group.sum off` removes the bus
  of a group, and `:group.sum on` gives it back with the same inserts
  and fader, because the undo step and the command keep the node in the
  part's meta of the runtime while it is off. The children of a folder
  play as if the folder were not there.
- **A return** is a part with a bus head and no lanes. `:bus.new Hall`
  adds one after the part of the cursor. The converter ([old projects](#54-old-projects))
  gives a bus head to a part that has no lanes and that sends feed.
- **A VCA** is a part with a VCA head. It stays a row of the arrange
  view and a column of the mixer, so its fader can have an automation
  lane (CV makes it a curve lane). Each member has a control wire from
  the VCA to the gain of its head, `@"Rhythm" -> #47.gain`, stored in
  the member's part (the `to` end). A wire from a VCA to a VCA is
  refused, as today (`runtime/lua/paw/vca.tl:113-115`).

### 3.7 Mute, solo and arm

- **Mute** is a field of each node (`Node.mute`) and of each lane
  (`ClipLane.mute`). A muted VCA mutes its members. A muted send sends
  nothing.
- **Solo** is a field of a strip, a bus and a VCA. Solo plays in place,
  as today: a soloed node plays with its path to the master and with the
  buses that it sends to (`crates/paw-core/src/sync/routing.rs:84`). A
  soloed VCA solos its members.
- **Solo on a lane** is a command (plan V2.16 P2): it solos the strip
  that the lane feeds and mutes the other lanes into that strip, as one
  undo step. `s` on the same lane again does the reverse, and the
  message names the lanes it muted and unmuted.
- **Arm** is a field of a lane whose kind records ([arm, input and monitor on lanes](#38-arm-input-and-monitor-on-lanes)).

### 3.8 Arm, input and monitor on lanes

The rules:

1. Only a lane whose kind records has `arm`: audio and MIDI in MX, and
   curve and camera video later.
2. `r` on a lane row arms that lane. `r` on a part row arms each lane of
   the part that records.
3. `r` on a part with no lane that records adds one, in the same undo
   step: an audio lane `Audio` when the part has an audio input, else a
   MIDI lane `Notes`. The recorder decides the same way today
   (`crates/paw-core/src/session/recording.rs:284-285`). The message
   names the new lane.
4. `R` records a take into each armed lane: an audio lane from its input
   channels, a MIDI lane from its MIDI input. Two armed lanes of one
   part record two takes at once, one in each lane.
5. An armed audio lane with no input records nothing, and the message
   says so: `Vocal/Audio has no input: I picks one`. The other armed
   lanes record.
6. A lane hears its input through the strip that it feeds when it is
   armed, or when its `monitor` is on, as today
   (`crates/paw-core/src/sync/mod.rs:671-728`).
7. `I` on a lane row picks the input of the lane. On a part row it picks
   the input of the lane that `r` arms, and with two such lanes the
   message names the lane.

The states of one lane that records:

| State | Shows | Event | Next state | Feedback |
| --- | --- | --- | --- | --- |
| Off | `R` dark | `r` | Armed | `armed Bass/Audio (input 1)` |
| Armed | `R` lit | `r` | Off | `disarmed Bass/Audio` |
| Armed | `R` lit | `R` | Records | The take grows on the lane |
| Armed, no input | `R` lit, `I` dark | `R` | Armed | `Bass/Audio has no input: I picks one` |
| Records | `R` lit, the take in red | `Esc`, `Space` | Armed | `recorded take 2 of Bass/Audio` |
| Any | | `M` on the lane row | The same, muted | `muted Bass/Audio` |

The states of the sound of a lane:

| State | Why | What the lane row shows | What `K` says |
| --- | --- | --- | --- |
| Plays | It feeds a strip and is not muted | The lane | `feeds Bass` |
| Muted | `M` on the lane | `M` lit | `muted` |
| Silent | It feeds no strip | `∅` | `feeds nothing: silent. :lane.strip gives it a strip` |
| Held | A part that it feeds through is frozen | The lane, dimmed | `held: Pad is frozen` |
| Not the active take | Its take does not play | The take lane, dimmed (`zt`) | `take 1 of 2: ]t plays the next` |

### 3.9 How compose works

```rust
pub fn compose(p: &Project, was: Option<&ProjectGraph>)
    -> Result<Arc<ProjectGraph>, Vec<GraphError>>;

pub struct ProjectGraph {
    pieces: BTreeMap<PartId, Piece>,    // one for each part
    order: Arc<[NodeId]>,               // strips, buses, masters, in DAG order
    edges: Arc<[Edge]>,                 // output, send, key, out
    mix: BTreeMap<NodeId, Mix>,         // gain with VCAs, pan, mute, audible
    stats: ComposeStats,                // for the count tests
}
struct Piece { part: Arc<Part>, nodes: Vec<Resolved>, out: Vec<Edge> }
pub struct ComposeStats { pub parts: u32, pub order: bool, pub mix: bool }
```

compose works in three steps:

1. For each part, if `Arc::ptr_eq` says that the part did not change
   since `was`, compose keeps its piece. Else it builds the piece: it
   resolves the ends of the wires to ids, applies the default output,
   and gives the edges that leave the part. A change of `parent` changes
   the part, so the default output follows.
2. If an edge was added or removed, or a part was added or removed,
   compose builds the order again. Else it keeps the order.
3. If a solo, a mute, a VCA, a gain or the order changed, compose builds
   the mix again: the audible set (solo in place) and the gain of each
   slot with its VCAs added in dB. The cost is the number of nodes and
   edges, with no search over all parts for each part.

A cycle, an end that does not resolve, a wire from a VCA to a VCA, two
heads in a part, or a wire across the edge of a nest is a `GraphError`.
The session refuses the edit that makes one, so a project that paw
saved has none. A file that has one opens anyway: the wire stays in the
file, it plays nothing, and `:checkhealth` names it, so paw never drops
what a hand edit or a merge wrote.

### 3.10 The order of the processor slots

The order is the order of today's schedule (`crates/paw-core/src/sync/routing.rs:233-389`):
a topological order of the nodes that feed each other, with ties broken
by the screen order of the parts and then by the node id. The master of
the song is last. The pool runs groups of slots, and the sums go into
their targets in the order of the entries
(`crates/paw-engine/src/engine/process.rs:470-481`), so a render gives
the same bytes on 1 thread or 16. `crates/paw-engine/tests/it/threads.rs:143`
checks 2, 3 and 8 threads today.

---

## 4. The engine and the sync

### 4.1 The engine

The engine changes little. A slot already has the type `ProcessorSlot`
(`crates/paw-engine/src/slot.rs:17-37`), and its messages do not name
parts. MX changes three things:

1. A slot is a strip, bus or master node. The engine does not know it.
2. `MAX_PARTS` becomes `MAX_SLOTS`
   (`crates/paw-engine/src/engine/mod.rs:60-61`). A song uses fewer
   slots than today, because a VCA and a folder have none.
3. No new message. `SetSchedule`, `SetMix`, `SetClips`, `SetGraph`,
   `SetInput` and `SetMidiOutput` keep their shapes. A send stays an
   entry of the schedule (`crates/paw-engine/src/engine/schedule.rs:9-20`).

### 4.2 The sync

| Today | MX |
| --- | --- |
| `part_slot`: a slot for each part (`sync/mod.rs:340`) | A slot for each strip, bus and master node of the order; a freed slot is used again |
| `part_devices`, `send_plan` (`sync/mod.rs:392`, `763-782`) | The inserts of each strip node, through `chains::tree_of`, for the pieces that changed |
| `part_clips` (`sync/mod.rs:440`) | The clips of the lanes that feed each strip, through `Part::plays` |
| `part_lanes` (`sync/mod.rs:514`) | The automation lanes of the part, to the slot of its head |
| `vca_lanes` over all parts (`sync/mod.rs:604`) | Gone: compose adds the fader lanes of a VCA to its members, only when the VCA or a member changed |
| `mix()` over all parts (`sync/mod.rs:628-668`) | `SetMix` for the slots whose gain, pan, mute or audibility changed in compose |
| `inputs()` over all parts (`sync/mod.rs:671-728`) | `SetInput` and `SetMidiInput` for the slots of the strips that armed or monitored lanes feed, only for lanes that changed |
| `routing()` and a new schedule on any change (`sync/mod.rs:786-845`) | `SetSchedule` only when compose built the order again |
| `removed_parts`, the square of the parts (`sync/mod.rs:878-883`) | The pieces that compose removed |
| `deliver_clips` on each sync (`sync/devices.rs:33-60`) | Only for the pieces that changed |
| Freeze: `played()` (`freeze.rs:154`) | The head strip of a frozen part plays the frozen file and runs no inserts; the parts that feed it are held, as today |
| Nests: `expand()` (`sync/nests.rs:281`) | The same, with placements that name nodes ([nests](#7-nests)) |

### 4.3 How the render-equality gate proves the same bits

The gate is `tools/render-gate.sh`. It renders the songs of
`tools/render-gate.lua` at 24 bits on one thread and compares the
SHA-256 of each file with `tests/render-gate/hashes.sha256`. MX never
updates those hashes.

MX adds eight songs to the corpus in its first ticket, before any change
of the sync, so their hashes come from today's code:

1. Groups nested two deep, with a device on a group.
2. A VCA over three parts, with fader automation on the VCA and on one
   member.
3. Sends before and after the fader, two returns, and a send into a
   group.
4. A side-chain key from a part in another group, and a device with
   several outputs to other parts.
5. A part with a MIDI lane and an audio lane into one strip.
6. A frozen part and a part that feeds it.
7. A subproject placed two times, one of them as a stem.
8. A solo of a part in a group, a solo of a VCA, and a muted return.

Four tests guard the move:

| Test | What it proves | In ticket |
| --- | --- | --- |
| The render gate, 7 songs and 8 new ones | The same bytes before and after | MX-1 (hashes), each later ticket (no change) |
| A property test of random projects (parts, parents, outputs, sends, side-chains, VCAs, solos, mutes) | The composed edges, order and gains equal those of `routing_of`, `build_schedule` and `mix()` | MX-1, kept until MX-3 |
| A property test of random edits | `compose(p, Some(was))` equals `compose(p, None)` | MX-1 |
| A render on 1 and on 16 threads | The same bytes | MX-2 |

MX-3 removes the old routing code, so the first property test cannot run
after it. MX-2 writes the graph of each corpus song as chain text into a
snapshot, and from MX-3 on a golden test compares the graph with it.

A VCA slot today adds a buffer of zeros into the master. Without it,
the master misses `+ 0.0` terms. A float sum with `+ 0.0` gives the same
value, except that `-0.0 + 0.0` is `+0.0`, and a 24-bit file writes both
as the same bytes. So the hashes stay the same.

---

## 5. The files

### 5.1 The saved song after MX

```text
song/
├── project.toml
├── media.json, media/, screen.json
├── master/
│   ├── part.json          name, color, meta, the order of lanes
│   └── devices.chain      the graph of the root part: the master
├── parts/
│   ├── Bass/
│   │   ├── part.json      name, kind, color, meta, the order of lanes
│   │   ├── devices.chain  strip, inserts, send, the wires into Bass
│   │   ├── 18-synth.state, 19-compressor.state (when a device has state)
│   │   └── lanes/Notes/lane.json (mute, arm), lanes/Audio/lane.json
│   ├── Drums/devices.chain    bus
│   ├── Reverb/devices.chain   bus, delay, the wires of the sends
│   ├── Rhythm/devices.chain   vca
│   └── ...
└── nests/Bridge/
    ├── nest.toml
    ├── master/devices.chain   the master of the nest
    └── parts/Part-1/devices.chain
```

The graph of the root part goes in `master/devices.chain`, beside the
other files of the root part. Plan V2.6 drew it at the top of the
folder. The `master/` folder already exists in each song and each nest
(`crates/paw-core/src/session/folder.rs:735-736`), and the writer can
then write the root part as any part. Question 17 asks it.

### 5.2 The part graphs of the song

The file of a part keeps its nodes and the wires that end in it (ADR
0024). Paths name other parts ([wires to other parts, and edits by hand](#55-wires-to-other-parts-and-edits-by-hand)).

```chain
chain 2 "Bass"
strip #41 "Bass"
  synth #18
  compressor #19
send #42 "To Reverb" level=-9dB
"Notes" -> #41
"Audio" -> #41
#41 -> #42
@"Rhythm" -> #41.gain
```

```chain
chain 2 "Reverb"
bus #45 "Reverb"
  delay #30
@"Bass#42" -> #45
@"Vocal#44" -> #45
```

```chain
chain 2 "Drums"
bus #46 "Drums"
```

```chain
chain 2 "Kick"
strip #47 "Kick"
  drums #5
"Notes" -> #47
@"Rhythm" -> #47.gain
```

```chain
chain 2 "Rhythm"
vca #48 "Rhythm"
```

```chain
chain 2 "Master"
master #49 "Master"
```

Kick and Snare have no output wire: they feed Drums, their parent, by
the default rule. Drums, Bass and the others feed the master by the same
rule. The send of Bass has its wire `#42 -> @"Reverb"` in the file of
Reverb, because Reverb owns its `to` end.

### 5.3 What moves

| Today | After MX |
| --- | --- |
| `part.json`: `volume`, `pan`, `solo` | The head strip: `gain=`, `pan=`, `solo=on` in `devices.chain` |
| `part.json`: `mute` | `mute=on` on the head node |
| `part.json`: `graph` (the chain) | The inserts of the head strip in `devices.chain`. The key goes; no rename to `chain` is needed |
| `devices.json` | The inserts in `devices.chain`. The file goes |
| `<n>-<kind>.state` | Stay, beside `devices.chain` |
| `part.json`: `output` | A wire from the head, only when it differs from the default ([where a strip goes: the default output](#35-where-a-strip-goes-the-default-output)) |
| `part.json`: `sends` | A send node in the part, and a wire in the part of the target |
| `part.json`: `armed`, `input`, `monitor`, `midi_input` | `arm` of the lanes, in `lane.json` ([old projects](#54-old-projects)) |
| `part.json`: `midi_output` | An `io midi-out` node, and a wire from the lane |
| `part.json`: `automation` (the mode) | A field of the head strip |
| `part.json`: `attr_map` | A field of the head strip |
| `meta.group_head` | A bus head |
| `meta.vca` | A VCA head |
| `meta.vcas` on a member | A control wire from the VCA to the gain of the member's head |
| `meta.frozen` | Stays until RD |
| `master/part.json` and `master/devices.json` | `master/part.json` (name, meta, lanes) and `master/devices.chain` |
| `racks.json` | Stays until B8 moves it to `linked/rack/` |

### 5.4 Old projects

No compatibility before a release (ADR 0008). MX reads today's folders
once, with a converter in the style of `session/folder/old_meta.rs`
(`old_meta.rs:29`), and writes only the new layout. The converter goes
at the first release, like the converter of A2. Its rules:

1. Each part gets a head: a bus for a part with `meta.group_head` or
   with children, a bus for a part with no lanes that sends feed, a VCA
   for `meta.vca`, else a strip.
2. The fields of the mix move by the table of [what moves](#53-what-moves).
3. An output that equals the default (the parent group or the master)
   becomes no wire. Another output becomes a wire.
4. An armed part arms the lane that today's recorder would write into:
   its audio lane when it has an input, else its MIDI lane. If that lane
   does not exist, the converter adds it with no takes.
5. The converter writes nothing until the user saves, and the first save
   writes the new files and removes `devices.json`.

A golden test reads a fixture of today's folder (the song of [the checkpoint: today's mix from real screens and files](#1-the-checkpoint-todays-mix-from-real-screens-and-files))
and compares the new files.

### 5.5 Wires to other parts, and edits by hand

A wire to or from another part is an outside end with a path:

| Path | Names |
| --- | --- |
| `@"Drums"` | The head node of the part Drums |
| `@"Drums/Kick"` | The head node of the child part Kick of Drums, or the lane Kick of Drums; both is an error |
| `@"Bass#42"` | The node 42 of the part Bass |
| `@"Master"` | The master of the root part |

The model keeps ids, and the files keep paths, so that a person can read
a file and a merge can join two edits. A rename changes no file at once:
the next save writes the new paths into each file that names the part.

A `devices.chain` with an error opens: the part plays silence, paw keeps
the text as it is, `:checkhealth` names the line, and paw does not write
that file until the text is correct. `:e paw://part/<name>/devices`
opens the text with its errors in the quickfix list.

---

## 6. The user's view

### 6.1 The arrange view at 80 by 24

The cursor is on Kick. After MX, the group Drums, the return Reverb and
the VCA Rhythm show only the chips that do something, with `bus`, `bus
←2` and `vca 3` in place of an input. Bass has two lanes, so its row
gets the fold mark `▸`.

Screen 6.1 before, real: the arrange view at 80 by 24.

```text
 Song 1.1           │1       3      ▕5       7       9       11      13      15
 1 ▾▌ Drums    MSRI │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 │█ Kick     MSRI │▏kick                           ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │█in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ╰▌ Snare    MSRI │▏snare                          ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 4  ▌ Bass     MSRI │▏bass line      ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ────────────────▏   ▏   ▏   ▏   ▏   ▏   ▏
 5  ▌ Vocal    MSRI │▏verse vox ‹2/2›▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │────────────────▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 6  ▌ Pad    F MSRI │▏pad                            ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 7  ▌ Reverb   MSRI │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 8  ▌ Rhythm   MSRI │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
        o new part  │
                    │
                    │
    ▌ Master        │
    ▌   ▀▀▀▀▀▀▀ 0.0 │
 NORMAL·arrange  ■ 1.1.00 │ 120 bpm 4/4                              ● untitled
Vocal ↗ Reverb at -12 dB
```

Screen 6.1 after, designed: the arrange view at 80 by 24.

```text
 Song 1.1           │1       3      ▕5       7       9       11      13      15
 1 ▾▌ Drums      MS │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌bus ────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 │█ Kick     MSRI │▏kick                           ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │█in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ╰▌ Snare    MSRI │▏snare                          ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 4 ▸▌ Bass     MSRI │▏bass line      ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ────────────────▏   ▏   ▏   ▏   ▏   ▏   ▏
 5  ▌ Vocal    MSRI │▏verse vox ‹2/2›▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │────────────────▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 6  ▌ Pad    F MSRI │▏pad                            ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 7  ▌ Reverb     MS │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌bus ←2 ─── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 8  ▌ Rhythm     MS │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌vca 3 ──── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
        o new part  │
                    │
                    │
    ▌ Master        │
    ▌   ▀▀▀▀▀▀▀ 0.0 │
 NORMAL·arrange  ■ 1.1.00 │ 120 bpm 4/4                              ● untitled
Vocal ↗ Reverb at -12 dB
```

### 6.2 The arrange view at 120 by 40

After MX, the screen has `za` on Bass: its two lanes show as rows, each
with its input (`all` MIDI ports, audio input `1`) and its chips `M R`.
The lane rows follow the design of the lane heads (ADR 0034, mock 8.5
of `backlog/docs/designs/lane-heads.md`).

Screen 6.2 before, real: the arrange view at 120 by 40.

```text
 Song 1.1                   │1       3      ▕5       7       9       11      13      15      17      19      21      23
 1 ▾▌ Drums         M S R I │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────────────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌   C                   │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 │█ Kick          M S R I │▏kick                           ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │█in ─────────────── 0.0 │▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │█   C   Drums   → Drums │                                ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ╰▌ Snare         M S R I │▏snare                          ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C   Drums   → Drums │                                ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 4  ▌ Bass          M S R I │▏bass line      ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▂▂▂▂▂▂▂▂▂▂▂▂▂▂▂▂▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C   Synth › Compre… │                ▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 5  ▌ Vocal         M S R I │▏verse vox ‹2/2›▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▂▂▂▂▂▂▂▂▂▂▂▂▂▂▂▂▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C                   │▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 6  ▌ Pad         F M S R I │▏pad                            ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C   Synth           │                                ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 7  ▌ Reverb        M S R I │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C   Delay           │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 8  ▌ Rhythm        M S R I │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C                   │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
        o new part          │
                            │
                            │
                            │
                            │
                            │
                            │
                            │
                            │
                            │
                            │
    ▌ Master                │
    ▌   ▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀ 0.0 │
 NORMAL·arrange  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/4                        ● untitled │ null 48k 512 │ cpu ▁ 0%
Vocal ↗ Reverb at -12 dB
```

Screen 6.2 after, designed: the arrange view at 120 by 40, with `za` on
Bass.

```text
 Song 1.1                   │1       3      ▕5       7       9       11      13      15      17      19      21      23
 1 ▾▌ Drums             M S │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌bus ────────────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌   C                   │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 │█ Kick          M S R I │▏kick                           ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │█in ─────────────── 0.0 │▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │█   C   Drums   → Drums │                                ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ╰▌ Snare         M S R I │▏snare                          ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C   Drums   → Drums │                                ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 4 ▾▌ Bass          M S R I │▏bass line      ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────────────── 0.0 │▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▂▂▂▂▂▂▂▂▂▂▂▂▂▂▂▂▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌   C   Synth › Compre… │                ▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▏ ↳ ♩ Notes   all   M R │▏bass line      ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ╰▏ ↳ ∿ Audio   in 1  M R │▏   ▏   ▏   ▏   ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 5  ▌ Vocal         M S R I │▏verse vox ‹2/2›▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▂▂▂▂▂▂▂▂▂▂▂▂▂▂▂▂▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C                   │▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▆▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 6  ▌ Pad         F M S R I │▏pad                            ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────────────── 0.0 │▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄ ▄   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C   Synth           │                                ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 7  ▌ Reverb            M S │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌bus ←2 ─────────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   C   Delay           │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 8  ▌ Rhythm            M S │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌vca 3 ──────────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌   Kick Snare Bass     │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
        o new part          │
                            │
                            │
                            │
                            │
                            │
                            │
                            │
                            │
    ▌ Master                │
    ▌   ▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀ 0.0 │
 NORMAL·arrange  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/4                        ● untitled │ null 48k 512 │ cpu ▁ 0%
Vocal ↗ Reverb at -12 dB
```

### 6.3 `K` on a part

Screen 6.3 before, real: `K` on Bass, at 80 by 24.

```text
 Song 1.1           │1       3      ▕5       7       9       11      13      15
 1 ▾▌ Drums    MSRI │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 │▌ Kick     MSRI │▏kick                           ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ╰▌ Snare    MSRI │▏snare                          ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 4  █ Bass     MSRI │▏bass line      ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏
    █in ─────── 0.0 │╭─ Clip  bass line ────────────╮▏   ▏   ▏   ▏   ▏   ▏   ▏
 5  ▌ Vocal    MSRI ││   1.1.00 to 5.1.00, 16 beats │▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 ││   15 notes                   │▏   ▏   ▏   ▏   ▏   ▏   ▏
 6  ▌ Pad    F MSRI ││                              │▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 ││ Part  Bass                   │▏   ▏   ▏   ▏   ▏   ▏   ▏
 7  ▌ Reverb   MSRI ││   meta    vcas (paw)         │▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 ││   volume +0.0 dB, pan +0.00  │▏   ▏   ▏   ▏   ▏   ▏   ▏
 8  ▌ Rhythm   MSRI ││   output  Master             │▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 ││   send    Reverb at -9.0 dB  │▏   ▏   ▏   ▏   ▏   ▏   ▏
        o new part  ││ K again: all of it           │
                    │╰──────────────────────────────╯
                    │
    ▌ Master        │
    ▌   ▀▀▀▀▀▀▀ 0.0 │
 NORMAL·arrange  ■ 1.1.00 │ 120 bpm 4/4                              ● untitled
Vocal ↗ Reverb at -12 dB
```

Screen 6.3 after, designed: `K` on Bass, at 80 by 24. The raw meta key
is gone, and `K` says what feeds the strip and where it goes.

```text
 Song 1.1           │1       3      ▕5       7       9       11      13      15
 1 ▾▌ Drums      MS │▏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌bus ────── 0.0 │▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 2 │▌ Kick     MSRI │▏kick                           ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 3 ╰▌ Snare    MSRI │▏snare                          ▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀   ▏   ▏   ▏   ▏   ▏   ▏   ▏
 4 ▸█ Bass     MSRI │▏bass line      ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏
    █in ─────── 0.0 │╭─ Clip  bass line ────────────╮▏   ▏   ▏   ▏   ▏   ▏   ▏
 5  ▌ Vocal    MSRI ││   1.1.00 to 5.1.00, 16 beats │▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 ││   15 notes, lane Notes       │▏   ▏   ▏   ▏   ▏   ▏   ▏
 6  ▌ Pad    F MSRI ││                              │▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌in ─────── 0.0 ││ Part  Bass                   │▏   ▏   ▏   ▏   ▏   ▏   ▏
 7  ▌ Reverb     MS ││   strip   +0.0 dB, pan C     │▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌bus ←2 ─── 0.0 ││   feeds   Master             │▏   ▏   ▏   ▏   ▏   ▏   ▏
 8  ▌ Rhythm     MS ││   lanes   Notes, Audio       │▏   ▏   ▏   ▏   ▏   ▏   ▏
    ▌vca 3 ──── 0.0 ││   send    Reverb at -9.0 dB  │▏   ▏   ▏   ▏   ▏   ▏   ▏
        o new part  ││   VCA     Rhythm             │
                    ││ K again: all of it           │
                    │╰──────────────────────────────╯
    ▌ Master        │
    ▌   ▀▀▀▀▀▀▀ 0.0 │
 NORMAL·arrange  ■ 1.1.00 │ 120 bpm 4/4                              ● untitled
Vocal ↗ Reverb at -12 dB
```

### 6.4 The mixer at 80 by 24

The mix workspace (`<Space>wm`), with the cursor on Kick. After MX the
title counts strips, buses and VCAs, a bracket shows the group, the bus
Drums has no `R I`, Bridge has `⧉` and no `R I` (its lane of subprojects
does not record), and `›` says that more columns are to the right. The
meter loses one row to the bracket.

Screen 6.4 before, real: the mixer at 80 by 24.

```text
▌ Mixer  9 parts                                                     volume 0.0
     Drums     Kick      Snare     Bass      Vocal     Bridge   ┃ Master
               1         1         2 ↗1      ↗1                 ┃
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
     ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━   ┃ ││ ━━━
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
         -inf      -inf      -inf      -inf      -inf      -inf ┃     -inf
          0.0 ▌     0.0       0.0       0.0       0.0       0.0 ┃      0.0
     ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───  ┃ ───┃───
     M S R I   M S R I   M S R I   M S R I   M S R I   M S R I  ┃ master
▌ Devices  Kick                                                  1 dev · 0.0 ms
 Kick
 in ━▶ Drums     ▁ ━▶ out
       gain -6.0 …







 NORMAL·mixer  ■ 1.1.00 │ 120 bpm 4/4                          mix │ ● untitled
workspace mix
```

Screen 6.4 after, designed: the mixer at 80 by 24.

```text
▌ Mixer  6 strips, 2 buses, 1 VCA                               Kick volume 0.0
     ╭─Drums─────────────────────╮                                ┃
     Drums     Kick      Snare     Bass      Vocal     Bridge  ›  ┃ Master
     bus       1         1         2 ↗1      ↗1        ⧉          ┃
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │      ┃ ││  │
     ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━     ┃ ││ ━━━
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │      ┃ ││  │
         -inf      -inf      -inf      -inf      -inf      -inf   ┃     -inf
          0.0 ▌     0.0       0.0       0.0       0.0       0.0   ┃      0.0
     ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───    ┃ ───┃───
     M S       M S R I   M S R I   M S R I   M S R I   M S        ┃ master
▌ Devices  Kick                                                  1 dev · 0.0 ms
 Kick
 in ━▶ Drums     ▁ ━▶ out
       gain -6.0 …







 NORMAL·mixer  ■ 1.1.00 │ 120 bpm 4/4                          mix │ ● untitled
workspace mix
```

### 6.5 The mixer at 120 by 40

After MX the VCA Rhythm has its own part of the mixer, after a rule and
before the master, with the names of its members. Reverb shows `bus 1
←2`: one device and two sends in. Pad shows `F`.

Screen 6.5 before, real: the mixer at 120 by 40.

```text
▌ Mixer  9 parts                                                                                             volume 0.0
     Drums     Kick      Snare     Bass      Vocal     Bridge    Pad       Reverb    Rhythm   ┃ Master
     → Master  → Drums   → Drums   → Master  → Master  → Master  → Master  → Master  Kick     ┃ → out
               vca Rhy…  vca Rhy…  vca Rhy…                                          Snare    ┃
               1         1         2 ↗1      ↗1                  1         1         Bass     ┃
 +6  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
  0  ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━   ┃ ││ ━━━
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
 -6  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
-12  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
-24  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
-48  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │    ┃ ││  │
         -inf      -inf      -inf      -inf      -inf      -inf      -inf      -inf      -inf ┃     -inf
          0.0 ▌     0.0       0.0       0.0       0.0       0.0       0.0       0.0       0.0 ┃      0.0
     ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   vca      ┃ ───┃───
     M S R I   M S R I   M S R I   M S R I   M S R I   M S R I   M S R I   M S R I   M S      ┃ master
▌ Devices  Kick                                                                                          1 dev · 0.0 ms
 Kick
 in ━▶ Drums       ▁ ━▶ out
       gain -6.0 dB















 NORMAL·mixer  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/4                    mix │ ● untitled │ null 48k 512 │ cpu ▁ 0%
workspace mix
```

Screen 6.5 after, designed: the mixer at 120 by 40.

```text
▌ Mixer  6 strips, 2 buses, 1 VCA                                                                       Kick volume 0.0
     ╭─Drums─────────────────────╮                                                   │ VCA      ┃
     Drums     Kick      Snare     Bass      Vocal     Bridge    Pad       Reverb    │ Rhythm   ┃ Master
     → Master  → Drums   → Drums   → Master  → Master  → Master  → Master  → Master  │ Kick     ┃ → out
               vca Rhy…  vca Rhy…  vca Rhy…                                          │ Snare    ┃
     bus       1         1         2 ↗1      ↗1        ⧉         1 F       bus 1 ←2  │ Bass     ┃
 +6  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
  0  ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    ││ ━━━    │ ││ ━━━   ┃ ││ ━━━
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
 -6  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
-12  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
-24  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
-48  ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     ││  │     │ ││  │    ┃ ││  │
         -inf      -inf      -inf      -inf      -inf      -inf      -inf      -inf  │     -inf ┃     -inf
          0.0 ▌     0.0       0.0       0.0       0.0       0.0       0.0       0.0  │      0.0 ┃      0.0
     ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   ───┃───   │ vca      ┃ ───┃───
     M S       M S R I   M S R I   M S R I   M S R I   M S       M S R I   M S       │ M S      ┃ master
▌ Devices  Kick                                                                                          1 dev · 0.0 ms
 Kick
 in ━▶ Drums       ▁ ━▶ out
       gain -6.0 dB















 NORMAL·mixer  ■ 1.1.00 │ 0:00.0 │ 120 bpm 4/4 │ grid 1/4                    mix │ ● untitled │ null 48k 512 │ cpu ▁ 0%
workspace mix
```

A folded group in the mixer shows only its bus, with `▸` before the
name, and `h` and `l` skip its children. `za` on the bus column folds
and opens it. Rows 1 to 3 of screen 6.4, with Drums folded:

```text
▌ Mixer  6 strips, 2 buses, 1 VCA                               Drums volume 0.0
     ╭─Drums─╮                                                    ┃
     ▸Drums    Bass      Vocal     Bridge    Pad       Reverb  ›  ┃ Master
```

### 6.6 The text of a part graph

`:e paw://part/Bass/devices` opens the graph of Bass as chain text. The
buffer shows the file of the part, then the wires that leave it: the
send into Reverb and the output, which is the default (`@"Master"`).
`:w` stores each wire in the part of its `to` end, and a line equal to
the default output is not stored.

Screen 6.6, designed: the text of the part graph of Bass, at 80 by 24.

```text
chain 2 "Bass"
strip #41 "Bass" gain=0dB pan=0
  synth #18
  compressor #19 ratio=4
send #42 "To Reverb" level=-9dB
"Notes" -> #41
"Audio" -> #41
#41 -> #42
@"Rhythm" -> #41.gain
#42 -> @"Reverb"
#41 -> @"Master"
~
~
~
~
~
~
~
~
~
~
~
 NORMAL·chain  paw://part/Bass/devices                      11 lines │ ● song
"paw://part/Bass/devices" 11 lines
```

The messages of `:w`:

| The edit | The message |
| --- | --- |
| `level=-6dB` on the send, and `#41 -> @"Drums"` | `Bass: send To Reverb -9 dB to -6 dB; output Master to Drums` |
| No change | `Bass: no change` |
| `#41 -> @"Drumz"` | `paw://part/Bass/devices:11: no part or lane "Drumz"; nothing changed`, and the quickfix list has the line |
| A wire from Bass into Kick and from Kick into Bass | `paw://part/Bass/devices:12: the wire makes a loop Bass, Kick, Bass; nothing changed` |
| A wire from Rhythm into a VCA | `a VCA controls strips and buses, not the VCA Beat; nothing changed` |

One `:w` is one undo step, also when it changes the files of several
parts.

### 6.7 Other states

A lane that feeds no strip, after the user removes the wire
`"Audio" -> #41` in the text. Rows 8 to 11 of an 80 by 24 screen, with
`za` on Bass:

```text
 4 ▾▌ Bass     MSRI │▏bass line      ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▌in ─────── 0.0 │▀ ▀ ▀ ▀ ▀ ▀ ▀ ▀ ────────────────▏   ▏   ▏   ▏   ▏   ▏   ▏
   │▏ ↳ ♩ Notes  M R│▏bass line      ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏   ▏
   ╰▏ ↳ ∿ Audio  ∅ R│▏   ▏   ▏   ▏   ▏bass DI        ▏   ▏   ▏   ▏   ▏   ▏   ▏
Bass: lane Audio feeds nothing and is silent; u brings the wire back
```

The other messages of MX:

| Action | The message |
| --- | --- |
| `s` on the lane row Audio of Bass | `soloed Bass for the lane Audio; muted the lane Notes` |
| `s` on it again | `unsoloed Bass; unmuted the lane Notes` |
| `r` on Reverb (a bus) | `Reverb is a bus: it has no lane that records` |
| `r` on an empty part with no input | `armed the new lane Notes of Part 2` |
| `R` with Vocal armed and no input | `Vocal/Audio has no input: I picks one` |
| `[` on Rhythm (a VCA) | `a VCA has no pan` |
| `:group.sum off` on Drums | `Drums is a folder now: Kick and Snare go to Master` |
| `:bus.new Hall` | `added the bus Hall: :send Hall sends to it` |
| `:lane.strip` on Bass/Audio | `the lane Audio of Bass has its own strip now` |

### 6.8 Keys

The keys of the arrange view, from ADR 0034 (the lane heads), with the
solo on a lane of ADR 0027:

| Key | Action | Mode |
| --- | --- | --- |
| `s` | On a part row: solo the head. On a lane row: solo the lane ([mute, solo and arm](#37-mute-solo-and-arm)) | Normal |
| `M` | On a part row: mute the head. On a lane row: mute the lane | Normal |
| `r` | On a part row: arm the lanes that record. On a lane row: arm the lane | Normal |
| `I` | Pick the input of the lane, or of the lane that `r` arms | Normal |
| `+` `-` `Ctrl-a` `Ctrl-x` | The gain of the head. On a lane row: the gain of the strip that it feeds | Normal |
| `[` `]` | The pan of the head, or of the strip that the lane feeds | Normal |
| `gc{motion}` | Mute, as an operator | Normal |
| `za` | Open or fold the lanes and the child parts | Normal |
| `K` | Describe the head, what feeds it, where it goes, its sends and VCAs | Normal |
| `<Space>to` | Choose where the head goes (a wire from its `out`) | Normal |
| `<Space>ts` | Add a send (a send node and its wire) | Normal |
| `<Space>tg` | Make a group: a new part with a bus head | Normal, visual |
| `<Space>tv` | Make a VCA: a new part with a VCA head | Normal, visual |

The keys of the mixer:

| Key | Action | Mode |
| --- | --- | --- |
| `h` `l` | Move by column; the children of a folded group are skipped | Normal |
| `za` | On a bus column: fold or open its group | Normal |
| `+` `-` `[` `]` | The gain and the pan of the node of the column | Normal |
| `s` `M` `r` | As on a part row of the arrange view | Normal |
| `Enter` | Open the inserts of the node in the device panel | Normal |
| `gC` | Open the curve of the gain | Normal |
| `K` | Describe the node: its role, what feeds it, where it goes | Normal |

The new commands:

| Command | Action | Mode |
| --- | --- | --- |
| `:bus.new Hall` | Add a part with a bus head after the part of the cursor | Ex |
| `:group.sum off`, `:group.sum on` | Make the group of the cursor a folder, or a group again | Ex |
| `:lane.strip`, `:lane.strip off` | Give the lane of the cursor its own strip, or send it back to the head | Ex |
| `:e paw://part/<name>/devices` | Edit the part graph as chain text; `:w` applies it | Ex |

### 6.9 The key rule, checked

- `h j k l w b e 0 ^ $ gg G` only move. In the mixer, `h` and `l` skip
  folded children and change nothing.
- `+ -` and `Ctrl-a` `Ctrl-x` change the main value: the gain of the
  head or of the node. `[ ]` change the second: the pan. A VCA has no
  second value, and `[` says so.
- `s M r` keep their meaning on every row, and a row that cannot do the
  action refuses it with a message (ADR 0034).
- `K` describes and changes nothing. `Esc` cancels.
- MX adds no key on `<localleader>`, and no leader key: the new actions
  are commands.

---

## 7. Nests

Each nest has its own root part, with a master
(`nests/<name>/master/devices.chain`). A nest joins the parent graph by
these rules:

1. The master of a nest feeds the head of the host part: the part whose
   lane holds the clip of the nest. The lane of subprojects is a lane
   like the others, and its content is the output of the nest's master,
   at the time of the clip. `expand()` (`crates/paw-core/src/sync/nests.rs:281`)
   keeps placing it.
2. A stem clip (`NestPlay::Part`, `crates/paw-core/src/model/nest.rs:120-130`)
   names a part of the nest, and plays the head node of that part.
3. No other wire crosses the edge of a nest. compose refuses one, and
   the message says to go through the master of the nest.
4. Adopt (TASK-420) moves parts between a nest and the song. A wire that
   would cross the edge goes, and the message of the adopt names it, in
   the same undo step.
5. Inside a nest, the mixer shows the strips of the nest and its master,
   with `→ ⧉Bridge`. The master has no output on the device.

The outputs of a device to other parts (`DeviceInst.outputs`,
`crates/paw-core/src/model.rs:575`) stay as today: compose makes them
edges. G8b (TASK-308) makes them ports of a strip.

Screen 7.1 before, real: inside Bridge, the mixer under the arrange
view, at 80 by 24.

```text
 ⧉Bridge 1.1        │1       3       ┃ end of ⧉Bridge · zw: the song
 1 ▌ Part 1    MSRI │▏   ▏   ▏   ▏   ┃
   ▌in ──────── 0.0 │▏   ▏   ▏   ▏   ┃
   ▌   C            │▏   ▏   ▏   ▏   ┃
       o new part   │
                    │
   ▌ Master         │
   ▌   ▀▀▀▀▀▀▀▀ 0.0 │
▌ Mixer  1 part
     Part 1   ┃ Master
              ┃
              ┃
              ┃
     ││  │    ┃ ││  │
     ││ ━━━   ┃ ││ ━━━
     ││  │    ┃ ││  │
     ││  │    ┃ ││  │
     ││  │    ┃ ││  │
         -inf ┃     -inf
          0.0 ┃      0.0
     ───┃───  ┃ ───┃───
     M S R I  ┃ master
 NORMAL·arrange  ■ 1.1.00 │ 120 bpm 4/4 │ loop 1–4     ⧉Bridge 1.1 │ ● untitled
added the subproject Bridge over bars 1-4, on its own row; inside it now: `zw`…
```

Screen 7.1 after, designed: the same, at 80 by 24.

```text
 ⧉Bridge 1.1        │1       3       ┃ end of ⧉Bridge · zw: the song
 1 ▌ Part 1    MSRI │▏   ▏   ▏   ▏   ┃
   ▌in ──────── 0.0 │▏   ▏   ▏   ▏   ┃
   ▌   C            │▏   ▏   ▏   ▏   ┃
       o new part   │
                    │
   ▌ Master         │
   ▌   ▀▀▀▀▀▀▀▀ 0.0 │
▌ Mixer  ⧉Bridge: 1 strip
     Part 1   ┃ Master
     → Master ┃ → ⧉Bridge
              ┃
              ┃
     ││  │    ┃ ││  │
     ││ ━━━   ┃ ││ ━━━
     ││  │    ┃ ││  │
     ││  │    ┃ ││  │
     ││  │    ┃ ││  │
         -inf ┃     -inf
          0.0 ┃      0.0
     ───┃───  ┃ ───┃───
     M S R I  ┃ master
 NORMAL·arrange  ■ 1.1.00 │ 120 bpm 4/4 │ loop 1–4     ⧉Bridge 1.1 │ ● untitled
added the subproject Bridge over bars 1-4, on its own row; inside it now: `zw`…
```

---

## 8. Undo, events and the API

### 8.1 Undo

One user action is one undo step, also when it changes several parts.
A move of an output changes the part that held the old wire and the part
that holds the new one. A `:w` of a part graph can change the files of
several parts. The session already keeps several parts in one step
(the undo groups of ADR 0047). Each change copies only the `PartGraph`
of the parts that it changes, because the graph is behind an `Arc`.

### 8.2 Events

`part.changed` (`crates/paw-core/src/sync/mod.rs:373-376`) keeps its
shape. Its list of fields (`crates/paw-core/src/model.rs:420-455`)
loses `volume`, `pan`, `mute`, `solo`, `armed`, `output`, `sends`,
`devices`, `input`, `monitor`, `midi_input`, `midi_output`, `attr_map`
and `automation`, and keeps `graph` (the part graph changed) and
`clip_lanes` (the arm or mute of a lane changed). A new optional field
`nodes` lists the ids of the nodes that changed, so the mixer draws only
their columns. The Teal record is in
`runtime/lua/paw/events/kernel.tl:44-48`.

### 8.3 Each change of a contract

| Contract | Today | After MX |
| --- | --- | --- |
| `Part` (saved type) | The fields of the mix | `graph: Arc<PartGraph>` ([the part graph and the head node](#31-the-part-graph-and-the-head-node)) |
| `ClipLane` (saved type) | No mute, no arm | `mute`, `arm` |
| `Project.master`, `MASTER_ID` | A part with id 0 | The root part, whose head is the master |
| `OwnerRef` (`model/owner.rs:22-24`) | `Part` | `Part`, `Node` |
| Files | `devices.json`, the mix in `part.json` | `devices.chain` ([the files](#5-the-files)) |
| `paw.api.part_get(id)` | The fields of the mix | `graph = { head, nodes, wires }`; lanes with `arm` and `mute` |
| `paw.api.part_set(id, patch)` | 19 keys, with the mix | No key of the mix |
| `paw.api.node_get(id)`, `node_set(id, patch)` | None | gain, pan, solo, mute of a node; `level` and `pre` of a send |
| `paw.api.wire_add(from, to)`, `wire_remove(from, to)` | None | An end is `{ node = id }`, `{ node = id, port = "pre" }`, `{ lane = id }` or `{ node = id, param = "gain" }` |
| `paw.api.lane_set(id, patch)` | None for these fields | `mute`, `arm = { armed, monitor, input }` |
| Part objects of Lua | `part.volume`, `part.pan`, `part.mute`, `part.solo`, `part.armed`, `part.output` read fields | The same names read and write the head node and the lanes (question 21) |
| `paw.graph.of(owner)` | None | The part graph of a part, as a table |
| `paw.chain.of(owner)` | The chain of a part | The inserts of the head, or of a node with `OwnerRef::Node` |
| `meter_watch_set(who, part)` (ADR 0047) | A part | The head node of the part |
| Commands | `:send`, `:part.output`, `:group`, `:vca.*` | The same words, writing nodes and wires; new `:bus.new`, `:group.sum`, `:lane.strip` |
| `paw-scene` and the protocol | | No change: the mixer and the heads draw cells as today |

`tools/apidoc.lua` makes `docs/reference/api.md` from the doc comments
of these functions.

---

## 9. Speed

### 9.1 The key budget on 200 parts

A key stays well under 100 ms on a large project (rule 7). Today each
sync pays for all parts (P8). After MX the work of a key is in
proportion to what it changed, and a test counts it. The counts are not
times, so the tests do not depend on the machine. `bench/edit.lua scale
200` and `scale 1000` measure the time before and after MX-2, with the
spread, in `bench/RESULTS.md`.

### 9.2 The count tests

On a song of 200 parts, with groups, VCAs and sends:

| Action | Parts composed | Order built | `SetMix` messages | Other messages |
| --- | --- | --- | --- | --- |
| A sync with no change | 0 | No | 0 | 0 |
| `+` on a strip | 1 | No | 1 | 0 |
| `+` on a VCA of 3 members | 1 | No | 3 | 0 |
| `s` on a part | 1 | No | The slots whose audibility changed | 0 |
| A new output of a part | 2 | Yes | 0 | 1 `SetSchedule` |
| A new send | 2 | Yes | 0 | 1 `SetSchedule` |
| `r` on a lane | 1 | No | 0 | 1 `SetInput` |
| A clip edit | 1 | No | 0 | 1 `EditClips` or `SetClips` |
| A clip file changed on disk (TASK-418) | 1 | No | 0 | 1 `SetClips` |

### 9.3 The audio thread

The audio thread rules do not change: no lock, no allocation, no wait.
compose and the plan run on the main thread, and the engine gets
finished plans. The test of no allocation
(`crates/paw-engine/tests/no_alloc.rs`) gets a case for a slot that no
part owns (a bus) and for gains with VCAs added.

### 9.4 The load of the processor

The DSP is the same, and a song uses fewer slots: a VCA and a folder
have none. The CPU of a song should be the same or lower. `bench/`
measures it before and after MX-2 on a shared machine, so the report
gives the spread and the counters that do not depend on the load.

---

## 10. Risks and their tests

| Risk | Test |
| --- | --- |
| The sound changes: a new order of the sums gives other bits | The render gate with 15 songs and no new hash; the property test of the order; the test of 1 and 16 threads |
| compose keeps a piece that is out of date | The property test of random edits (`compose` with `was` equals `compose` without) |
| A move of an output is two undo steps, or undo leaves one part changed | Tests with real keys: `<Space>to`, then `u`, then the files of both parts |
| The converter loses a field | The golden test of the converter on a fixture, and a round trip of each corpus song |
| A key gets slower on a large song | The count tests of [the count tests](#92-the-count-tests); `bench/edit.lua` before and after |
| An extension reads `part.volume` or the raw table of `part_get` | Part objects keep the names (question 21); the suite runs each extension; a search of `\.volume`, `\.armed`, `sends` in `extensions/` |
| Two armed lanes record out of time with each other | A test with the null backend and a capture into two lanes: both takes start at the same beat |
| A wire crosses a nest edge after an adopt | A test of adopt with a send from a nest part to a song part: the wire goes, the message names it |
| A hand edit or a merge leaves a broken `devices.chain` | A test opens a song with a bad file: the part is silent, the file stays the same after `:w` of the song, `:checkhealth` names the line |
| The work collides with other bundles in `sync/` | MX-1 to MX-3 run alone in `sync/`, `model.rs` and `session/` ([build tickets](#12-build-tickets)) |
| A change of `paw-scene` stops the build of the window | MX changes no type of `paw-scene`; a ticket that must change it says so in its report |

---

## 11. Questions for the owner

The questions 1 to 13 are those of the product owner. The questions
from 14 are new. "Owner" marks a question that the owner must see,
because it changes what the user sees or what a decision said.
"Internal" marks a question that the builders can take as recommended.

| # | Question | Options | Recommendation | Who |
| --- | --- | --- | --- | --- |
| 1 | Do automation lanes show as lanes from MX on, or after CV? `Part.clip_lanes` and `Part.lanes` share the word. | A: MX joins them. B: MX keeps `clip_lanes` and `lanes`, and CV joins them | B. MX adds arm and mute to `clip_lanes` only. The user already calls automation lanes "lanes", so no page lies in between (plan V2.16 P12) | Internal |
| 2 | The fields of the mix go to nodes, and the key `graph` to `chain`: is a step of compatibility needed? | A: a reader of both layouts. B: one converter on open, gone at the release | B (ADR 0008). The key `graph` goes away, because the chain moves into `devices.chain`, so no rename is needed | Internal |
| 3 | Several lanes into one strip: is one strip for each part the default? | A: one strip for each lane that makes sound. B: one strip for each part; `:lane.strip` gives a lane its own | B. Bass keeps its sound (its audio clip stays inside its compressor), a part keeps one fader, and the mixer keeps one column for each part. ADR 0051 restates ADR 0027 with this rule | Owner |
| 4 | A lane whose strip is gone: silence? | A: silence, `∅`, a message and `K`. B: paw wires it to the head again. C: paw refuses to remove a strip that a lane feeds | A. The text of the graph is the truth, and undo brings the wire back. B hides an edit, and C blocks the text editor | Owner |
| 5 | Solo: is the command for a lane enough? | A: the command of P2. B: solo as a field of the lane | A. Solo in place already keeps the returns that a soloed strip sends to, so MX needs no solo safe | Internal |
| 6 | Arm: the rules for input, monitor and the MIDI input, and a part with two lanes that record | [Arm, input and monitor on lanes](#38-arm-input-and-monitor-on-lanes) | `r` on a part arms each lane that records, and `R` records a take into each. An empty part gets a lane on `r`. An audio lane with no input records nothing and says so | Owner |
| 7 | Groups and VCAs: are `meta.group_head`, `meta.vca` and `meta.vcas` converted on open, and the converter removed at the release? | A: yes. B: the core keeps reading the meta | A. The core then reads no key of the runtime (P4) | Internal |
| 8 | Freeze: what does MX do with `meta.frozen` and the frozen files? | A: MX keeps `meta.frozen` and `freeze.rs`; the head strip plays the file. B: MX makes freeze a render | A. RD makes freeze a render with replace; MX keeps the same bits | Internal |
| 9 | `devices.chain`: a root file with the master, one for each part? When does `racks.json` move? | [The files](#5-the-files) | One file for each part, the root graph in `master/devices.chain` (question 17). `racks.json` moves with B8, not MX | Internal |
| 10 | compose and the null test: which corpus, is the property test enough, is the order fixed for 1 and 16 threads? | [How the render-equality gate proves the same bits](#43-how-the-render-equality-gate-proves-the-same-bits) | The 7 songs of the gate and 8 new songs; two property tests; a count test; a test of 1 and 16 threads | Internal |
| 11 | MX runs alone: what waits, and is a quiet batch needed after TASK-421 and TASK-418? | [Build tickets](#12-build-tickets) | No quiet batch. Merge TASK-418 and TASK-413 before MX-2, because they touch the sync and the session. PR tickets that do not touch the mixer can run beside MX | Internal |
| 12 | Nests: how does the master of a subproject join the parent graph? | [Nests](#7-nests) | It feeds the head of the host part through the lane of the clip; a stem plays the head of its part; no other wire crosses the edge | Internal |
| 13 | Do meters and CPU figures stay for each strip? | | Meters stay for each slot, now a node; the head of a part shows the meter of its head. CPU for each node is TASK-339, after the release | Internal |
| 14 | Where is a wire between two parts stored? | A: in the part of its `to` end (ADR 0024). B: in the part of its `from` end | A, as ADR 0024 decided: a part that reads another changes no file of the other. The buffer of a part also shows the wires that leave it, so the user edits an output where they think of it | Internal |
| 15 | Is the output of a part an explicit wire, or a default? | A: a wire for each part. B: a default from `parent`, and a wire only when it differs | B. A group needs no wire for each member, and `parent` and the output cannot disagree (P5) | Internal |
| 16 | Is a VCA a part, or a node of the root graph? | A: a part with a VCA head (a row and a column). B: a node in the root graph, only in the mixer | A. The VCA keeps its row, its automation lane and its keys, as today | Owner |
| 17 | Where does the graph of the root part go? | A: `devices.chain` at the top of the folder (plan V2.6). B: `master/devices.chain` | B. Each nest has a `master/` folder already, and the writer writes the root part as any part | Internal |
| 18 | How does a path name a node that is not a head? | A: `@"Bass#42"`. B: `@"Bass/To Reverb"` by name | A. Names of nodes are not unique; ids are | Internal |
| 19 | How does the converter choose a bus for a return? | A: every part gets a strip. B: a part with no lanes that sends feed gets a bus | B. The sound is the same (a bus and a strip run the same way), and the return shows `M S` and `bus ←2` | Internal |
| 20 | The mixer: a bracket over a group, folded groups that hide their children, VCAs in their own part before the master, `›` for more columns | Screens 6.4 and 6.5 | Yes, as the screens show. GV later makes the mixer one filter of the graph view | Owner |
| 21 | Do part objects of Lua keep `part.volume`, `part.solo`, `part.armed` and the like? | A: yes, as names of the head node and the lanes. B: no; scripts use `paw.api.node_set` | A. The names are the common case of a script and of the configuration. They are the API of the head, not a step of compatibility | Owner |
| 22 | Do the `.state` files of devices stay? | A: they stay beside `devices.chain`. B: their bytes go into the text | A (TASK-281 AC 1). The text stays readable | Internal |

---

## 12. Build tickets

All tickets are in milestone m-17. MX-1, MX-2 and MX-3 run one after the
other, each alone in `crates/paw-core/src/sync/`,
`crates/paw-core/src/model.rs`, `crates/paw-core/src/session/` and the
part modules of the runtime (`groups.tl`, `vca.tl`, `routes.lua`,
`freeze.lua`, `views/mixer.lua`, `heads/`). MX-4 and MX-5 can run in
parallel after MX-3, because they share no file but the list of events,
and MX-4 merges first. MX-6 comes after MX-4.

Other work during MX:

- TASK-418 and TASK-413 merge before MX-2 starts.
- Tickets of PR (the piano roll, TASK-421 and after) can run beside MX
  when they do not touch the mixer, `sync/` or `model.rs`.
- RD, CV, TY, GV, G5, G8b and PM3 wait for MX-3. GV also waits for MX-6.

### The composed graph beside the routing of today

Ticket MX-1. Label `agent:builder`. Depends on LA (done), G2 and CL2.

1. `crates/paw-core/src/model/graph.rs` has the types of [the part graph and the head node](#31-the-part-graph-and-the-head-node)
   (`PartGraph`, `Node`, `Body`, `Strip`, `Inserts`, `SendNode`, `Vca`,
   `Io`, `Wire`, `PortRef`, `End`, `Arrow`, `NodeId`), with doc
   comments. No field of `Part` changes yet.
2. A function gives the part graph of a part of today, by the table of
   [what moves](#53-what-moves) and the rules of [old projects](#54-old-projects). A unit test covers each row
   of the table.
3. `crates/paw-core/src/sync/compose.rs` has `compose(project, was)`,
   which keeps the piece of each part that `Arc::ptr_eq` finds the same,
   and `ComposeStats`.
4. A property test of random projects: the edges (output, sends with
   their level and `pre`, keys, outs), the order and the gains of `compose`
   equal those of `routing_of`, `build_schedule` and `mix()`.
5. A property test of random edits: `compose(p, Some(was))` equals
   `compose(p, None)`.
6. A count test on 200 parts: a sync with no change composes 0 parts,
   a fader change 1 part and no order, an output change 2 parts and one
   order.
7. The corpus of the render gate gets the eight songs of [how the render-equality gate proves the same bits](#43-how-the-render-equality-gate-proves-the-same-bits),
   with hashes made on this code, and `tools/render-gate.sh` passes.

### The sync plans the slots from the composed graph

Ticket MX-2. Label `agent:builder`. Depends on MX-1, TASK-418 and TASK-413.

1. The sync gives one slot to each strip, bus and master node of the
   composed graph. A group has the slot of its bus, a VCA has none, and
   the master of the song has slot 0.
2. `mix()`, `vca_lanes()`, `routing()` and the loops of `inputs()` over
   all parts go. `SetMix` goes only to slots whose gain, pan, mute or
   audibility changed, and `SetSchedule` only when compose built the
   order.
3. `removed_parts` costs the number of parts, and `deliver_clips` runs
   only for the parts that changed.
4. The clips of a slot are those that `Part::plays` keeps. A test: a lane
   with two takes plays only the active take.
5. A frozen part plays its file and its feeders are held, as today. The
   master of a nest feeds the head of its host part, and a stem plays
   the head of its part.
6. `tools/render-gate.sh` passes with no change of
   `tests/render-gate/hashes.sha256`.
7. A render on 1 and on 16 threads gives the same bytes, and the test of
   no allocation passes, with a case for a bus slot and for gains with
   VCAs.
8. The count tests of [the count tests](#92-the-count-tests) pass. `bench/RESULTS.md` has
   `bench/edit.lua scale 200` and `scale 1000` before and after, with
   the spread.
9. `MAX_PARTS` is `MAX_SLOTS`. The graph of each corpus song is a
   snapshot of chain text.

### The part graph is the truth

Ticket MX-3. Label `agent:builder`. Depends on MX-2.

1. `Part` has `graph: Arc<PartGraph>` and no field of the mix.
   `Project.master` is the root part, its head is the master node, and
   `MASTER_ID` goes.
2. `validate` checks each graph: one head at most, ends that resolve, no
   cycle in the project, no wire from a VCA to a VCA, each wire in the
   part of its `to` end, and no wire across the edge of a nest. A
   refused edit changes nothing, and its message names the wire.
3. The default output of [where a strip goes: the default output](#35-where-a-strip-goes-the-default-output). `paw.groups.make` sets only
   `parent`. A test of P5: a member of a group with a wire to the master
   shows `→ Master`, and the group sums the others.
4. The files of [the files](#5-the-files): `devices.chain` for each part and
   `master/devices.chain`, `part.json` with no key of the mix and no
   `graph`, no `devices.json`, the `.state` files beside the text. The
   golden test of the folder changes, and the converter has a golden test
   on a fixture of today's folder.
5. The API of [each change of a contract](#83-each-change-of-a-contract) (`part_get`, `part_set`, `node_get`,
   `node_set`, `wire_add`, `wire_remove`, `paw.graph.of`,
   `OwnerRef::Node`, the part objects of Lua), and
   `paw --clean --no-plugins -l tools/apidoc.lua check` passes.
6. `groups.tl`, `vca.tl`, `routes.lua`, `freeze.lua` and the commands
   `:send`, `:part.output`, `:group`, `:vca.*` write nodes and wires, and
   `:bus.new` and `:group.sum` exist. Each action is one undo step and
   says what it did. Tests with real keys for `<Space>tg`, `<Space>tv`,
   `<Space>ts` and `<Space>to`, with `u` after each.
7. The core reads no `meta.vca`, `meta.vcas` or `meta.group_head`.
   `meta.frozen` stays.
8. The golden test of the graphs of the corpus replaces the property
   test of MX-1.
9. The render gate passes with no new hash, and so does the full suite.
   The pages `project-files.md`, `routing.md`,
   `about-groups-and-vcas.md`, `lua-objects.md` and the API reference
   tell the new model, and the report gives the search for the old
   words.

### Arm, input, monitor and mute on lanes

Ticket MX-4. Label `agent:builder`. Depends on MX-3. Runs beside MX-5.

1. `ClipLane` has `mute` and `arm`, and `lane.json` keeps them. The
   converter arms lanes by rule 4 of [old projects](#54-old-projects).
2. `r`, `M`, `I` and `s` on a lane row and on a part row work by the
   table of [keys](#68-keys) and the rules of [arm, input and monitor on lanes](#38-arm-input-and-monitor-on-lanes). An empty part gets
   a lane on `r`, in one undo step, and the message names it.
3. `R` records a take into each armed lane. Two armed lanes of one part
   record two takes that start at the same beat. An armed audio lane with
   no input records nothing, and the message says so. Tests use the null
   backend and a capture.
4. A lane hears its input through the strip that it feeds, as
   `inputs()` did.
5. `s` on a lane row solos the strip and mutes the other lanes into it,
   in one undo step, and `s` again reverses it. `:lane.strip` and
   `:lane.strip off` work by [one strip for each part by default](#34-one-strip-for-each-part-by-default).
6. A muted lane plays nothing. The render gate passes with no new hash.
   The pages of recording, `arrange-view.md` and `keys.md` change.

### The text of a part graph

Ticket MX-5. Label `agent:builder`. Depends on MX-3. Runs beside MX-4. It holds AC 1
and AC 5 of TASK-281.

1. `:e paw://part/<name>/devices` shows the part graph as chain text 2:
   the file of the part, then the wires that leave it and its default
   output.
2. `:w` applies the text as one undo step and says what changed. Each
   wire goes to the part of its `to` end, and a line equal to the default
   output is not stored.
3. A text with an error changes nothing. The message gives the line,
   and the quickfix list has each error.
4. Outside ends resolve by the table of [wires to other parts, and edits by hand](#55-wires-to-other-parts-and-edits-by-hand). A rename writes the
   new paths at the next save. An end that does not resolve on open
   stays in the file and `:checkhealth` names it.
5. The language server gets the lanes and the outside ends of the part
   as its context (`chain_context: 2`), and W302 does not show in the
   buffer.
6. `devices.chain` saves and loads with the `.state` files beside it.
   `chain-language.md` tells how paw reads the paths, and a how-to page
   tells how to route a part by its text.

### The mixer and the heads show the graph

Ticket MX-6. Label `agent:builder`. Depends on MX-4.

1. The mixer shows strips, buses, VCAs and the master: the title counts
   them, a bracket shows a group, a folded group shows only its bus and
   `h` `l` skip its children, the VCAs have their own part before the
   master, and `›` says that more columns are to the right. Golden
   screens at 80 by 24 and 120 by 40 equal the after screens of 6.4 and
   6.5.
2. The heads of the arrange view show the chips of the kind of the head
   ([the part graph and the head node](#31-the-part-graph-and-the-head-node)). A part with two or more lanes shows `▸`, and `za`
   opens its lanes as rows. Golden screens equal the after screens of
   6.1 and 6.2.
3. `K` on a part tells the head, what feeds it, where it goes, its sends
   and its VCAs, and no raw key of `meta` (screen 6.3 after).
4. A lane that feeds no strip shows `∅`, and `K` says that it is silent.
5. `views/mixer.lua` and `mixer_rows.lua` move to Teal.
6. A fader key draws one column of the mixer again (a count of draws).
7. The pages `mixer-view.md`, `arrange-view.md`, `keys.md`,
   `key-rule.md`, the how-to pages of the mix, the tutor's lesson of the
   mix and the course made from it change, and the GIFs that show the
   mixer are made again.
