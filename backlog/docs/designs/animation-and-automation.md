# Animation and automation: one model and one language

Status: approved for now by the owner on 2026-11-30, with the
recommendations of part 10. Refine it as needed. Milestone m-20 builds
it, and AN0 designs the user experience first, with real screens.
Ticket TASK-482. It gives the model and the language that the curve
editor bundles (TASK-483 to TASK-489) and the video lanes (TASK-320)
build on.

The owner asked for one design that serves four uses:

1. Automation of the DAW: a lane that moves a fader or a parameter,
   and the envelope of one clip (the gain of an audio clip).
2. MIDI data as curves: CC, pitch bend, pressure, the expression of one
   note, and the velocity of notes.
3. Animation as Blender does it: keys on any property, F-curves,
   drivers, layers of actions. paw reads and writes it with no loss.
4. The video editor: the transform and the opacity of a clip, speed
   ramps, the parameters of effects.

The owner also asked for automation that is a function of other
things: other curves, keys, marks, notes and live inputs.

## 1. What paw has today

| Part | Today | Where |
| --- | --- | --- |
| Points of a lane | `(beat, value)`, and a segment with a shape (`Linear`, `Hold`, `Smooth`) and a tension | `crates/paw-core/src/model.rs:1263-1326` |
| Interpolation | one function for each shape | `model.rs:1391` |
| Play | one value for each block, at the start of the block | `crates/paw-engine/src/automation.rs`, `engine/work.rs:263` |
| Modulation | the sources Macro, Lfo, Follower, Midi, Random; a link adds an offset to the base, once for each block (ADR 0056) | `crates/paw-engine/src/plan/modulation.rs:55-100` |
| Modifiers of notes | a stack of modifiers on the notes of a clip (transpose, velocity), built in or from an extension | `crates/paw-core/src/model/modifiers.rs:57` |
| Types | `StreamType` with properties (a frame rate is a `Ratio`), `ParamSchema` | `crates/paw-types/src/stream.rs`, `crates/chain-syntax/src/param_schema.rs` |
| The chain language | typed ports, fields, outside paths `@"Part"`, modulator lines; no expressions | `docs/reference/chain-language.md` |
| Expressions | none | |
| A gain envelope of a clip | none | |
| Transforms of a video clip | none (ADR 0023 decides the monitor view only) | |
| Time in frames | none: time is in beats, and the tempo map gives seconds | `crates/paw-types/src/tempo.rs` |

## 2. What other programs do

| Program | What we take | What we leave |
| --- | --- | --- |
| REAPER | point shapes: linear, square, slow start, fast start, fast end, Bézier with tension; automation items (a clip of automation with its own loop) | the numbers of the shapes in the file |
| Ableton Live, Bitwig | automation of a clip in the time of the clip; modulators that add to a value; the line that shows a value under automation and a value that the user moved | |
| Logic, Pro Tools | trim (an offset over the lane); write to the end, to the selection, to the loop | |
| Blender | F-curves: keys with Bézier handles of five types, interpolation and easing with parameters (back, elastic); F-curve modifiers (generator, noise, cycles, limits, stepped, envelope); drivers with variables and a safe subset of Python for expressions; NLA: actions as strips with blend modes, influence, repeat and scale | Python in drivers |
| After Effects | expression functions that motion designers know: `wiggle`, `loop_out`, `value_at_time`, `linear(t, t0, t1, v0, v1)` | JavaScript |
| FilmCraft (ArtCraft, Rust, MIT or Apache-2.0, alpha) | keys on Motion (position, scale, rotation, anchor), opacity, effect values, masks, and the volume of audio; a value graph and a velocity graph; an integer timebase, so 23.976 and 29.97 drop frame are exact; exchange through OpenTimelineIO, FCPXML, EDL, AAF | it has no expressions, drivers or links between properties, and no named easing |
| AniCraft (ArtCraft) | a timeline counted in frames at 24 fps by default, keys and "Classic Tween" | |

The gap in all of them: a music program can automate with care, and an
animation program can link properties with drivers. None does both on
one model. paw can, because the tempo map, the notes and the marks are
in the same project as the curves.

## 3. The model

### 3.1 Property

A property is a value that a curve can drive. It has an address, a
schema and a rate.

- The address is a path in the project: `@"Pad".cutoff` (a parameter
  of a node), `@"Pad".volume` (the head of the part, ADR 0070),
  `clip"Vox 3".gain`, `clip"Intro".transform.x`, `note.velocity`,
  `cc 11`, `scene"Stage".camera.focal`.
- The schema is a `ParamSchema`: the unit, the range, the scale
  (linear, log, decibel), the step, the kind (number, whole number,
  toggle, one of a list, color, vector of N numbers).
- The rate tells how often the property can change: once for each
  block (most parameters), for each sample (gain and pan of a clip, with
  a ramp in the block), for each frame (video), or for each note
  (velocity).

The kernel keeps a registry of properties. The core registers the
properties of parts, nodes, clips, notes and MIDI streams. An
extension registers its own (`paw.anim.property{...}`), for example the
objects of a scene. A vector property (a position, a color) has one
curve for each component, and the components show as one group, as in
Blender.

### 3.2 Time base

Each curve has a time base and an anchor.

| Time base | For | Exact on |
| --- | --- | --- |
| `beats` | music: lanes, clips, notes | ticks of the song grid |
| `seconds` | sound effects, speech, a fade that does not follow the tempo | samples |
| `frames 24000/1001` | video and animation | frames, as a ratio, so 23.976 is exact |

| Anchor | Time 0 is |
| --- | --- |
| `song` | the start of the song |
| `clip` | the start of the clip; the curve moves, loops and stretches with the clip |
| `note` | the start of the note (the expression of one note, ADR 0072) |

The tempo map converts between the bases. A curve in seconds keeps its
place in seconds when the tempo changes. A curve in beats moves with
the tempo. The kernel converts at compose time, not on the audio
thread.

### 3.3 Curve

A curve drives one property. It has one source and a stack.

```text
Curve
  target     Property address
  time       base and anchor
  source     Keys | Expression | Samples | Link
  modifiers  [Modifier]            (CE4)
  layers     [Layer]               (part 3.5)
  trim       a curve that adds     (CE6)
```

- **Keys**: a list of keys. A key has a time, a value and the shape of
  the segment after it. A shape has a name (part 3.4), its parameters
  (tension, the amplitude of `back`, the period of `elastic`) and, for
  `bezier`, two handles with a type. A key can have an anchor (part
  5.2).
- **Expression**: a formula of the language (part 4). This is a driver
  in Blender.
- **Samples**: dense values at a fixed step, as a MIDI recording gives
  them. `gS` thins them into keys.
- **Link**: the value of another curve, through a map of time (a delay,
  a scale of time, a loop). One edit of the source changes each link.

### 3.4 Shapes

The names are the same in paw, in the text and in the exchange with
Blender and REAPER.

| paw | Blender | REAPER |
| --- | --- | --- |
| `linear` | LINEAR | linear |
| `hold` | CONSTANT | square |
| `smooth` | BEZIER, auto-clamped handles | Bézier, tension 0 |
| `bezier` with handles | BEZIER | Bézier with tension |
| `ease <curve> in`, `out`, `in-out`; curve = sine, quad, cubic, quart, quint, expo, circle | the same names, with ease in, out, in and out | slow start (`ease quad in`), fast start, fast end |
| `ease back <mode> amount 1.7` | BACK with its amplitude | |
| `ease elastic <mode> amplitude 1 period 0.3` | ELASTIC | |
| `ease bounce <mode>` | BOUNCE | |
| `tension 0.6` on any shape | | tension |

The kernel plays each shape exactly (CE3). For a property of one block,
the value is the value at the start of the block. For a property of a
sample, the kernel ramps across the block with a step of at most 32
samples, so a fade of gain has no steps that the ear hears.

### 3.5 Layers and the order of evaluation

A property gets its value in a fixed order. Each stage is optional.

```text
 base value (the fader, the knob)
   ↓ replaced by the curve, where it has keys or a formula
   ↓ layers: motion clips, each with a blend mode and an influence
   ↓ the modifiers of the curve, in their order
   ↓ the trim curve, added
   ↓ live modulation (ADR 0056), added
   ↓ clamp to the range of the schema
 value that plays
```

A layer is a motion clip (part 5.3) on the lane of the property. Its
blend mode is `replace`, `add`, `multiply` or `mix`, and its influence
is a number from 0 to 1 that can have its own curve. Layers are the NLA
of Blender, and the automation item of REAPER.

`K` on a property tells each stage and its value now, for example:
"volume −4.2 dB: curve −6 dB, motion clip swell +3 dB (add), trim −1.2
dB, modulation 0".

## 4. The language

The language of curves is one text form for every curve. The saved
file of a curve is this text (decision 1 of the curve editor design).
The text buffer of a curve (CE0) shows it. It uses the conventions of
the other text of paw: one thing on each line, two spaces between
fields, a field that starts with its word, `@"Name"` for a path, `#`
for a comment.

### 4.1 A curve of keys

```text
curve  @"Pad".cutoff  time beats
1.1.00     300 Hz
2.1.00     820 Hz   smooth  tension 0.3
3.1.00     4.1 kHz  ease sine in-out
4.3.00     2.0 kHz  hold
6.1.00     900 Hz
modifier   lfo sine  rate 1/2  depth 12 %
modifier   limits  top 5 kHz
```

The first line names the target and the time base. A key line is a
time, a value and a shape. A time is `bar.beat.hundredths` in beats,
`0:01.250` in seconds, or `f120` in frames. A value has a unit, and
paw converts `2k`, `-6 dB`, `50 %` and a bare number in the unit of the
schema.

### 4.2 A formula

```text
curve  @"Pad".cutoff
= 300 Hz * 2 ^ (4 * follow(@"Kick", attack 5 ms, release 120 ms))
```

A line that starts with `=` makes the curve a formula. The formula
gives the value for each time. It can read:

| Name | Value |
| --- | --- |
| `t` | the time of the curve, in its base |
| `beat`, `bar`, `sec`, `frame` | the time of the song in each unit |
| `phase(1 bar)`, `phase(1/4)` | 0 to 1 over each bar, each beat |
| `tempo` | the tempo now, in bpm |
| `@"Pad".volume` | the value of another property now |
| `@"Pad".volume(t - 1/8)` | the value of another property at another time |
| `mark("Drop")` | the time of a mark |
| `in("Chorus")`, `progress("Chorus")` | 1 inside a region, else 0; 0 to 1 through the region |
| `macro("Mood")` | a macro of the part (ADR 0056) |
| `cc(1)`, `pressure`, `bend` | a live MIDI input |
| `follow(@"Kick", attack, release)` | the level of the sound of a part (the Follower source of ADR 0056) |
| `note.velocity`, `note.pitch`, `note.length`, `note.age` | the fields of the note, in a curve with the anchor `note` |
| `random(seed)`, `noise(seed, speed)` | values that are the same in each render |

Functions: `lerp`, `clamp`, `map(x, from_lo, from_hi, to_lo, to_hi)`,
`smoothstep`, `ease("cubic in-out", x)`, `min`, `max`, `abs`,
`floor`, `sin`, `cos`, `exp`, `log`, `db(x)` (gain to decibels),
`gain(x)` (decibels to gain), `step(x, edge)`, `wiggle(rate, amount)`,
`loop_out("cycle")`, `value_at(t)`.

The syntax of a formula is the subset of Blender's drivers that
Blender runs without Python, with units: numbers, `+ - * / ^ %`, comparisons,
`if ... else`, `and`, `or`, `not`, parentheses, calls. A Blender driver
in that subset reads as a paw formula with no change. paw adds units:
a formula that adds hertz to decibels is refused, with the line and
the two units in the message.

### 4.3 Keys with a formula

A key can have a formula for its time or its value.

```text
curve  @"Vocal".volume
mark("Drop") - 1 bar        -inf dB
mark("Drop")                 0 dB    ease expo out
= prev + 3 dB  at mark("Outro")
```

The first two keys follow the mark "Drop": when the user moves the
mark, the swell moves with it. `prev` is the value of the key before.
Such a key has an anchor (part 5.2).

### 4.4 Motion clips

```text
motion  swell  length 2 bars  params depth=6 dB  shape="sine in-out"
0.0.00   0 dB
1.1.00   depth   ease {shape}
2.1.00   0 dB
```

```text
curve  @"Pad".volume
layer  swell  at 9.1.00  depth=3 dB  blend add
layer  swell  at 17.1.00  depth=6 dB  blend add  repeat 2
```

A motion is a curve with parameters, in the time of its clip. A layer
puts it at a place with values for the parameters, a blend mode, an
influence, a repeat and a scale of time. A motion clip is linked: an
edit of the motion changes each layer that uses it (the definitions of
B4, ADR 0011). A motion is a template of the kind `motion` (ADR 0085).

### 4.5 Notes

```text
curve  notes.velocity  over 1.1.00 to 5.1.00
= map(t, 0, 4 bars, 70, 112) + random(7) * 6
```

A curve on `notes.velocity` gives each note the value of the curve at
the start of the note. By default `:w` writes the velocities into the
notes, because the notes are the truth (ADR 0019). With `live`, the
curve is a modifier of the notes of the clip (the stack of
`model/modifiers.rs`). It then changes what plays and keeps the notes.

```text
curve  note.bend  time note  for pitch C4..C6
= if note.age < 200 ms then 0 ct else 30 ct * note.velocity / 127 * sin(phase(1/16))
```

A curve with the anchor `note` is the expression of each note that it
selects, here a vibrato that starts after 200 ms and is deeper on
loud notes.

### 4.6 Video and animation

```text
curve  clip"Intro".transform  time frames 24000/1001  anchor clip
f0      x 0 %   y 0 %    scale 100 %  rotate 0°
f48     x 0 %   y -8 %   scale 112 %  rotate 0°   ease cubic out
curve  clip"Intro".opacity
= 1 - progress("Intro end")
curve  clip"Intro".speed
f0      100 %
f96     40 %   ease quad in-out
```

A key of a vector property gives all of its components on one line. A
speed curve maps the time of the clip to the time of its source. The
same map is the time stretch of an audio clip, so one curve gives a
speed ramp to the picture and to the sound.

## 5. Parametric automation

The owner asked for automation that depends on other animations,
keys and inputs. Four mechanisms give it, from the simplest to the
most general.

### 5.1 A link

A curve that gives the value of another curve, with a map of time.
Example: the cutoff of the pad follows the volume curve of the vocal,
one eighth later. An edit of the vocal curve changes the pad.

### 5.2 An anchor

A key whose time or value is a formula of marks, notes or other keys.
Example: a riser that starts four bars before each mark of the kind
`drop`. The user moves the marks, and the automation moves with them.
`:anim.anchors` lists the keys that follow a mark.

### 5.3 A motion clip with parameters

One shape, used in many places, each with its own values. Example: a
swell of 6 dB at each chorus and 3 dB at each verse. An edit of the
shape of the swell changes all of them.

### 5.4 A formula (a driver)

A value as a function of other values, time, structure, notes and live
inputs. Examples:

- side-chain without a side-chain: the volume of the bass is
  `-6 dB * follow(@"Kick", attack 2 ms, release 80 ms)`;
- an effect that opens through the song: the wet of the reverb is
  `lerp(10 %, 40 %, progress("Chorus"))`;
- a camera that moves with the music: `scene"Stage".camera.y =
  wiggle(tempo / 60, 0.2 m) * follow(@"Drums")`.

### 5.5 The graph of dependencies

The kernel builds a graph of the curves: an edge from each value that a
formula, a link or an anchor reads, to the curve that reads it. It
refuses a loop with the names of the curves in the loop, as the part
graph does ("the formula makes a loop: Pad cutoff, Vocal volume, Pad
cutoff"). A formula can read a value of the past (`@"Pad".volume(t -
1/8)`) because the past is known. The graph view (GV, TASK-318) draws
these edges as dashed wires to the property.

## 6. Evaluation in the kernel

- A new crate `paw-curve` holds the model, the shapes, the parser and
  the printer of the language, the check of units and the compiler.
  It depends on `paw-types` only, so the chain tools and an outside
  tool can use it.
- The compiler turns a formula into a flat program for a small stack
  machine, with a size that it knows. The audio thread runs the
  program with no allocation, no lock and no wait.
- The compose step (ADR 0053) puts the curves in the order of the
  graph of dependencies, next to the modulation of ADR 0056. A formula
  that reads `follow()` or a live input runs in the plan for each
  block, as modulation does today. A formula that reads only curves,
  marks and time can also be baked.
- A key that edits one curve compiles only that curve and the curves
  that read it, so a key stays well under 100 ms.
- A render gives the same bits each time: `random` and `noise` have a
  seed, and live inputs are recorded or absent in a render.
- Lua runs no formula on the audio thread. Lua can make a curve with a
  producer (RD, ADR 0082), for example a curve from the analysis of a
  sound file. The derived lane keeps the recipe and the result.

## 7. Editing

The curve editor design (`curve-editor.md`) gives the views. The
animation design adds these parts:

| What | Keys and commands |
| --- | --- |
| Make a formula for the curve | `\=` opens the line `=` in the text of the curve |
| Show what a formula reads | `K` lists the sources; `gd` goes to the curve of a source |
| Draw a formula | the strip draws the result with an `ƒ` badge; the points are not there to drag |
| Bake a formula or a link into keys | `\b`, one undo step, with provenance |
| Anchor a key to a mark | `\A` on a key, then the mark from a picker |
| Turn a selection of keys into a motion clip | `\M`, then a name and the parameters |
| Put a motion clip | `:anim.layer swell at 9.1 depth=3dB` or from the picker |
| See every key of many properties | a dope sheet: the lane rows of the arrange view with one diamond for each key, in the same keys as the arrange view |

## 8. Exchange

| Format | Reads | Writes | Loss |
| --- | --- | --- | --- |
| Blender (a paw extension of Blender, in Python, through ADR 0087 as an outside program) | F-curves, handles, easing, modifiers, drivers in the subset, NLA | the same | a driver outside the subset is baked, and paw says so |
| glTF 2.0 animation | linear, step, cubic spline | the same | easing is baked into samples |
| DAWproject | automation points, linear and hold | the same | other shapes are baked |
| REAPER `.rpp` | envelopes, shapes, tension, automation items | the same | |
| Standard MIDI file, MIDI 2.0 clips | CC, bend, pressure, per-note controllers as samples | samples, thinned | |
| OpenTimelineIO | clips and time warps (`LinearTimeWarp`, `FreezeFrame`) | the same | OTIO has no keys: transforms go in its metadata |

Each format is an extension (the DAWproject and RPP extensions of the
owner's plan), and the core gives the model and the language.

## 9. Bundles

| Bundle | Content | Waits for |
| --- | --- | --- |
| AN1 | `paw-curve`: model, time bases, units, every shape, evaluation, parse and print of keys; the saved file; CE0 builds on it | TASK-315 (CV), an ADR for the model and the file |
| AN2 | Formulas: the language, the check of units, the compiler, the stack machine, the graph of dependencies, the plan | AN1, an ADR for the language and the order of evaluation |
| AN3 | Anchors of keys to marks, notes and keys | AN2 |
| AN4 | Motion clips: the kind `motion`, layers, blend, influence, parameters, linked | AN1, B4 (done), templates (TASK-298.1) |
| AN5 | Curves of notes: velocity and fields of notes, written or live as a modifier; formulas with the anchor `note` | AN2 |
| AN6 | Envelopes of clips: gain, pan, pitch, speed of audio clips, with the ramp in the block | AN1 |
| AN7 | Properties of video clips: transform, opacity, crop, speed, effect parameters; frames as a time base | AN1, VD (TASK-320) |
| AN8 | Exchange with Blender: the extension of Blender, import and export, live link through the editor of ADR 0087 | AN2, AN4, TASK-478 |
| AN9 | Exchange with DAWs: DAWproject, RPP, MIDI files | AN1 |

The curve editor bundles map to these: CE0 needs AN1, CE3 is the
editor part of the shapes of AN1, CE4 builds the modifiers of part 3.3
on AN1, and CE6 builds the trim of part 3.5.

## 10. Decisions (owner, 2026-11-30, as recommended)

1. **The syntax of a formula.** Recommendation: the subset of
   Blender's drivers that runs without Python, with units. People who make drivers in
   Blender know it, and a driver moves between the two programs with no
   change.
2. **A formula on the curve, or a modulator device on the graph.**
   Recommendation: one model, two views. A formula belongs to its
   curve. A source that many targets share (an LFO, a follower) is a
   modulator device of the graph (ADR 0056), and a formula reads it by
   name.
3. **The rate.** Recommendation: one value for each block, as today,
   and a ramp in the block for the gain and the pan of a clip. A rate of
   one sample only for the properties that state it.
4. **Scenes for animation.** Recommendation: the core gives the model,
   the registry of properties and the language. Scenes (objects,
   cameras, 2D and 3D) are an extension, and Blender is an outside
   program of ADR 0087 for 3D.
5. **Velocity from a curve.** Recommendation: `:w` writes the
   velocities into the notes by default, because the notes are the
   truth. A live curve is a modifier of the notes, and the user asks
   for it with `live`.
