# Sections, tempo, touch and utau

Superseded by architecture/decisions 0236, 0237, 0238 (accepted 2026-12-19). The owner accepted each recommendation of the questions for the owner.


Status: design, for the owner. No product code. Internal text
(ASD-STE100). Date: 2026-12-19. Base: main at f5d42e99.

Ticket: TASK-949 (all items and notes). Proposed ADRs: 0236, 0237 and
0238.

- ADR 0236: a song section is a region, and the kernel moves a stretch
  of time with all that it holds.
- ADR 0237: an edit of the time axis takes the change at the place, and
  the core owns the commands of key changes.
- ADR 0238: touch by keys rides, and a pass leaves the base value as it
  was.

Input: the third review of the song (problems [P4], [P5], [P6], [P11],
[P16], [P17]) and the symphonic review (the vocals, the messages, bug
[B9]).

## Summary

The song has one idea of a section, and paw keeps it in two stores. The
regions of the project (`paw://marks`) are core data. The sections
extension keeps a second list in `project.meta.sections`. A move of a
section in the extension moves the clips and the automation lanes in
Lua. The tempo, the meter, the key changes, the regions and the marks
stay. The move gives no message.

The design makes four changes:

1. **One store.** A section of the song is a region. The sections
   extension arranges the regions of one level, and `meta.sections`
   goes.
2. **One move of time.** The kernel rearranges a stretch of time from a
   plan of pieces. It applies the rules of ripple (ADR 0187) to each
   kind of data: clips, lanes, marks, regions, key changes, tempo and
   meter. The move is one undo step, and its message names what it
   carried.
3. **One rule for a change of the time axis.** A command that moves or
   removes a tempo, meter or key change takes the change at the place.
   When the place has no change, the command refuses and names the
   nearest changes. The core owns the commands of key changes.
4. **A ride for touch by keys.** In touch mode, a value key holds the
   control while keys come. After the pass, the base value returns to
   its old value, and the fader shows the value of the lane.

The utau items are in the extension and its engine, and they need no
ADR. The engine sends phonemes of an old request with the number of the
new one, so the extension sees notes with no phonemes. The engine of the
reviews was older than the extension and did not know the phonemizer of
a note, and nothing told the user. The design adds a check of the
protocol version and words for each render error. The utau commands act
on the selection, and the list of phonemizers opens in a pager.

## 1. Findings and causes

The causes come from a read of the code, the logs of the two reviews
and the OpenUtau source that the flake pins
(`bc194b6fe4897427a73066390b286e11205fd10f`). No probe ran: each cause is
clear in the code. "Confirmed" means that the code shows the cause.

| Fault | Cause | Status | Fix |
| --- | --- | --- | --- |
| [P5] `\SH` and `:section.move` leave the tempo, the meter, the key and the regions, and give no message | Two stores of a section: `meta.sections` (`extensions/sections/lua/sections/init.lua:28-60`) and the regions of the project (`crates/paw-model/src/model/marks.rs:158`). The Lua rebuild moves clips, lanes and its own list only (`extensions/sections/lua/sections/arrange.lua:179-273`). The README says so (`extensions/sections/README.md:141`). The command gives no message (`extensions/sections/lua/sections/ui.lua:184-193`). | confirmed | S1, S2, S3 |
| [P5] `:region.move` moves the region, the marks and the key changes, and not the clips, the tempo or the meter. Its message does not say what stays | `M.move` (`runtime/lua/paw/regions.tl:463-507`) and `moved_text` (`regions.tl:752-768`) | confirmed | S5 |
| [P5] An export to RPP writes each section two times | `interop.sections()` reads the extension (`extensions/interop/lua/interop/init.tl:268-280`), and the RPP writer adds them as regions beside the regions (`extensions/interop/lua/interop/rpp/export.tl:789-796`) | confirmed | S1 |
| [P6] `:tempo.move 85` with the cursor in bar 89 moved the 100 bpm of bar 29 | The command takes the change in effect at the cursor (`runtime/lua/paw/tempolane.tl:475`, `M.point_at` at `tempolane.tl:232-241`). The change of 78 bpm was at 90.3.00, after the cursor. The message names the tempo and the target, and not where the change was (`tempolane.tl:486`). | confirmed | T1 |
| [P6] `:tempo.remove` and `:timesig.remove` take the change at or before the cursor | `runtime/lua/paw/tempo.tl:372-397` and `tempo.tl:456-485` | confirmed | T1 |
| [P17] No command removes a key change | Only `paw.harmony.remove_key` does it (`runtime/lua/paw/harmony.tl:464-479`). The command `:key` is in the musicops extension (`extensions/musicops/lua/musicops/keys.lua:384-422`). | confirmed | T2 |
| [P4] A note stores its phonemizer and sings with the phonemizer of the part | OpenUtau finds the phonemizer of a note by the display name of its factory (`OpenUtau.Core/Ustx/UPart.cs:157-175`). The extension sends the full type name. Main maps the type name to the display name since commit 5fcc15a (`extensions/utau/engine/PawUtau.Engine/NoteMapper.cs:13-17`, `:31`). The engine of the reviews is older: its library has no `OverrideName`. So OpenUtau found no match and used the phonemizer of the part with no word. The extension does not check the version of the engine (`extensions/utau/lua/utau/engine.lua:235-236`), and the protocol stayed at 1.0 when the field came (`extensions/utau/engine/PawUtau.Protocol/Messages.cs:9`). | confirmed for the reviewed engine | U1, U2 |
| [P4] The warning of the lyric language needs three words | `MIN_WORDS = 3` (`extensions/utau/lua/utau/sung.tl:159`). The warning does not read the phonemizer of a note. | confirmed | U3 |
| [P11] "41 notes cannot be sung" after `:t13,t49 105,120transpose 1` | The engine sends the phonemes of an older response with the number of the newest request (`extensions/utau/engine/PawUtau.Engine/Session.cs:402-413`: it sends before it checks `PhonemesUpToDate`). The extension then ends its wait (`extensions/utau/lua/utau/init.lua:755-773`). The check of problems reads the old phonemes, and the new notes have none (`extensions/utau/lua/utau/problems.tl:225-255`). The message only grows and never takes a count back (`problems.tl:402-420`). | confirmed | U4 |
| [P17] `:utau.phonemizer` lists into `:messages` only | `paw.notify(phonemizer_list(part))` (`extensions/utau/lua/utau/commands.lua:133`) | confirmed | U5 |
| [P17] The name `DiDiffSingerGermanMarzipanPhonemizerr` | The class of OpenUtau has that name (`OpenUtau.Core/DiffSinger/Phonemizers/DiffSingerGermanMarzipanPhonemizer.cs:7`). The list shows the last part of the type name first (`commands.lua:105-108`, `sung.tl:94-96`). | confirmed | U5 |
| [P17] The start shows a CUDA DETECTOR error with eight lines of library paths | OpenUtau logs an error when it finds no `libcuda.so` (`OpenUtau.Core/Util/CudaGpuDetector.cs:44`). The log sink of the engine sends each error to the extension (`extensions/utau/engine/PawUtau.Engine/Bootstrap.cs:21-24`). The extension shows its full text (`extensions/utau/lua/utau/init.lua:845-864`). | confirmed | U6 |
| [B9] `:utau.preset` changes one clip, not the clips of the selection | `vocal_clip()` takes the clip under the arrange cursor (`extensions/utau/lua/utau/commands.lua:16-24`, `runtime/lua/paw/cursor.tl:426-437`). `utau.preset` calls `batch.preset(id, clip.id)` with no notes (`commands.lua:206-227`), and `batch.preset` can take a set of notes (`extensions/utau/lua/utau/batch.lua:362-463`). `utau.batch`, `utau.retake` and `utau.timing` use `vocal_clip()` too. | confirmed | U7 |
| The error "render failed for phrase … CutOffBeforeOffsetError" names no note and no alias | The engine sends `e.Message` (`extensions/utau/engine/PawUtau.Engine/RenderScheduler.cs:513-526`). The error has no text (`OpenUtau.Core/Render/Worldline.cs:25`, `:488`). It carries the failed request (`Worldline.cs:653-670`), with the note index and the `oto.ini` entry of the phone (`OpenUtau.Core/Render/RenderPhrase.cs:57`, `:81`). The entry knows its file and line (`OpenUtau.Core/Classic/VoiceBank.cs:96`). | confirmed | U8 |
| The engine name of the docs is not found, and an old engine of another name runs | Main builds and finds `paw-utau-engine` (`extensions/utau/nix/default.nix`, `engine.lua:31-56`). The configurations of the reviews point at old builds. The fault on main: the extension accepts any engine, and the message "not found" does not say where it looked. | confirmed | U2 |
| An English part on a classic voicebank with no default phonemizer sings each lyric as an alias | `DefaultPhonemizerFor` gives no phonemizer when the user and the voicebank give none (`extensions/utau/engine/PawUtau.Engine/ProjectMirror.cs:278-292`). OpenUtau then uses its default phonemizer. | confirmed | U9 |
| [P16] Touch by keys writes a comb of bumps of 0.6 s | A change with no hold lets go after `TOUCH_RELEASE` (`crates/paw-core/src/session/write.rs:75`, `:240-242`). Each key is a new short pass. | confirmed | K1 |
| [P16] After the pass, the fader stays at the last key value (-8.5 dB against a lane at -6.5 dB) | `release_latch` joins the lane back and does not put the base value back (`write.rs:406-433`). The mixer shows the base value, not the lane (`crates/paw-core/src/api/mixer.rs:207`). | confirmed | K2, K3 |
| [P16] The undo step of the pass has the name of the first key | `open_write_step` takes the label of the turn (`write.rs:278-297`) | confirmed | K4 |
| Hand-off from TASK-948: a part stays "rendering N final" until `gR` | The extension drops the audio of a phrase when it finds no device for the part (`extensions/utau/lua/utau/init.lua:694-698`). The engine sends the audio of a phrase once while the phrase stays in the layout (`RenderScheduler.cs:360-370`, `:599-604`). Which drop happened in the review is not known. | guess | U10 |

## 2. The design

### S1. A section of the song is a region

What the user sees. The sections of the extension are the regions of
the song. A region that the user made with `:region` is a section, and
`\Sa` makes a region. `paw://marks`, the ruler row `regions`, `]r` and
`]]` show and go to the same things. The keys and the commands of the
extension stay.

The level of the sections. The option `section_level` of the extension
(default 1) chooses the level of the region tree. Level 1 is the regions
that no region holds. A song with one region "Song" over all of it sets
level 2. The regions inside a section are its subsections, and they
move with it.

The edits of the list, as regions:

| Key or command | Effect on the regions |
| --- | --- |
| `\Sa` (`section.add`) | A region from the cursor to the start of the next section, else to the end of the project (one bar at least). A section that holds the cursor ends at the cursor. |
| `\Sx` (`section.remove`) | Removes the region. The section before it then ends where the removed one ended. The clips stay. |
| `\Sr` (`section.rename`) | Renames the region. |

Messages, word for word:

```text
added the section Bridge, bars 85 to 94
removed the section Bridge: Breakdown runs to bar 94 now, and the clips stay
```

An old project. The extension finds `meta.sections` when a project
opens. For each entry, it makes a region of the section level, unless a
region of that level starts at the same beat. It then removes
`meta.sections`, and says:

```text
sections: the 6 sections of the old list are regions now (:w keeps them)
```

The owner decides if this step stays (question Q1).

What changes in the code.

- `extensions/sections/lua/sections/init.lua` reads and writes the
  regions through `paw.regions`, and keeps no list of its own. Its
  functions `list`, `at`, `find`, `add`, `rename` and `remove` keep
  their contract. The event `sections.changed` comes from the region
  events.
- The ruler row `sections` of the extension goes, because the core row
  `regions` shows the same names. The extension keeps the tint of the
  section under the cursor (`paw.view.set_marks`).
- `interop.sections()` goes. The RPP and DAWproject writers write each
  region one time.
- The tutor lesson of extensions and the README of the extension tell
  the new model.

Why this design.

- **One store, one owner.** Two lists of one thing drift. The user saw
  the regions in `paw://marks` and the sections on the ruler, with the
  same names. The export wrote both.
- **Regions, not a new section type in the core.** The regions are
  saved, nested, named and used by renders (`paw.render.ranges`). A
  section is a region with a role. The core does not need a second type.
- **Not the whole extension in the core.** The keys `\S`, the list and
  the text objects are for users who arrange by sections. The generic
  part, the move of time, goes into the kernel (see the next part).

### S2. The kernel moves a stretch of time with all that it holds

A new kernel edit, the rearrange. It replaces the time from `from` to
`to` of a timeline with a list of pieces. Each piece is a span of the
old time. The kernel puts the pieces in a row from `from`. The time after `to`
moves by the change of length, with the rules of ripple (ADR 0187).

```text
move Bridge before Breakdown (in bars, each end not included):
  old   | Verse 61-77 | Breakdown 77-85 | Bridge 85-95 | Outro 95- |
  plan    from 77, to 95, pieces [85,95] [77,85]
  new   | Verse 61-77 | Bridge 77-87 | Breakdown 87-95 | Outro 95- |
```

`\S&` (repeat) is the plan `[a,b] [a,b]`. `\Sd` (delete) is a plan with
no pieces. `\Sc` (copy before) is the plan `[c,d] [a,b]`, where `[c,d]`
is another section.

The rules for each kind, piece by piece:

1. **Clips** of each part are cut at each piece edge (`session/cut.rs`).
   A clip that one piece holds whole keeps its id and its `meta`. A
   piece of a cut clip gets a new id, as `d` does today.
2. **Curve and state lanes** of each part and of the master: each piece
   takes the value of the lane at its two edges as points, and keeps
   the points inside it. After the plan, each point that changes
   nothing goes. This rule is the rule of `arrange.lua:102-130` today,
   and it moves to Rust.
3. **Marks** move with their piece. A piece that the plan uses two times
   makes a copy of its marks. A copy gets no letter, because a letter
   names one mark. A held mark gets the seconds of its new beat.
4. **Regions** inside one piece move with it, and a copy gets a new id.
   A region that holds the whole span keeps its start, and its length
   changes by the change of length. Another region that a piece edge
   cuts stops the plan, and the message names it (see "Refusals").
5. **Held values**: key changes, tempo changes, signature changes, and
   the written chords of ADR 0240 (TASK-952). Each piece starts with a
   point at its new start, with the value in effect at its old start.
   The points inside the piece move with it. After the last piece, a
   point with the value in effect at the old `to` keeps the rest of the
   song as it was. After the plan, each point that changes nothing goes.
6. **The bar lines.** A signature change starts a bar (`SigChange`,
   `crates/paw-model/src/model/project.rs:189-195`). A piece that is not
   whole bars long then makes the next bar start at its end. A tempo
   ramp that a piece edge cuts ends at the tempo at that beat.
7. **A nest.** In the window of a nest, the timeline is the nest. Its
   marks, and its own tempo and meter, move as in `Nest::ripple`.
8. **The loop and the cursor** stay. The extension puts the cursor at
   the new start of the moved section, as it does today.

A plan has a `carry` mode: `all` (the rules 1 to 7) or `parts` (the
rules 1 and 2 only). The names come from the ripple modes.

The edit is one undo step, with the label that the caller gives. The
kernel emits `edit.rearrange { from, to, pieces, nest? }` before the
events of the moved clips, as `edit.ripple` does (ADR 0187). The utau
extension listens to it as it listens to `edit.ripple`, so that it does
not move its curves a second time.

What changes in the code.

- `crates/paw-model/src/model/rearrange.rs` (new): the plan types and
  the rules 3 to 7 (`Markings::rearrange`, `Project::rearrange_time`,
  `Nest::rearrange`). The held values share one trait, `Held`, for the
  four kinds above.
- `crates/paw-core/src/session/rearrange.rs` (new): `Session::rearrange`
  runs the rules 1 and 2 on each part with the code of `cut.rs` and
  `paste.rs`, then the model rules, then the ripple of the rest.
- `crates/paw-core/src/session/words.rs`: the words of a rearrange.
- `crates/paw-core/src/api/arrange.rs`: `time_rearrange(plan)`, which
  gives a report: the counts and the words.
- `runtime/lua/paw/time.tl`: `paw.time.rearrange(plan)`, with a doc
  comment for the API reference.
- `extensions/sections/lua/sections/arrange.lua`: `rebuild`, `segment`,
  `simplify` and the lane code go. The functions `move`, `duplicate`,
  `delete` and `copy` build a plan.

Why this design.

- **One rule for each kind, in one place.** The ripple rules of ADR
  0187 already give the correct result for each kind. A second copy of
  the lane rule in Lua is a defect (`CODING_STANDARDS.md`, "one helper
  has one home").
- **The kernel owns the edits of time** (ADR 0148). A plan of pieces in
  Rust is one pass over the parts, and it stays fast on a large project.
  The Lua rebuild makes one API call for each clip and each lane.
- **Held values start each piece.** A moved section then plays at its
  own tempo, meter and key, and the song after it plays as before. The
  alternative, "the time axis stays", is the bug of [P5].

### S3. What a section move says

The message is the report of the turn. The extension gives the names,
and the kernel gives the words of what moved:

```text
moved Bridge before Breakdown, now bars 77 to 86: 14 clips on 9 parts, 2 marks and 1 region, with 78 bpm, 6/8 and A minor
```

- The words name the tempo, meter and key that the section brings when
  they differ from the values at its new place. With no difference, the
  words say nothing of them.
- A section that is not whole bars long adds: `Bridge is 9 bars and 2
  beats long, so a new bar starts at its end`.
- `\S&`: `repeated Chorus after itself, bars 41 to 49: 12 clips on 9
  parts`. `\Sd`: `deleted Bridge, bars 85 to 94, into register ": 14
  clips on 9 parts, and the song after it moved 10 bars earlier`.
- The undo label is the command: "move section Bridge". After `u`, the
  report of the turn names it (ADR 0233).

`:section.move` gets two more forms. `:section.move Bridge before=Breakdown`
and `:section.move Bridge after=Outro` move a section to any place in
one step. The review needed 11 commands for that move.

### S4. Refusals and the form with `!`

- A region that a piece edge cuts stops the move. Nothing changes:

  ```text
  cannot move Bridge: the region Build (bars 92 to 98) crosses its end. Move Build with :region.set, or move only the clips and lanes with :section.move!
  ```

- `:section.move!`, `:section.duplicate!` and `:section.delete!` use the
  mode `parts`. They move the clips and the lanes only:

  ```text
  moved the clips and lanes of Bridge before Breakdown: 14 clips on 9 parts. The tempo, meter, key, marks and regions do not move.
  ```

- The keys `\Sp` and `\SP` put a register of a section. Until step 5 of
  the build plan, the register holds the clips and the lanes only. The
  message says what stays: `put Bridge after Outro: 14 clips on 9
  parts. The register holds no tempo, meter or key yet.`

### S5. `:region.move` says what stays

`:region.move` keeps its meaning: it moves the label of a time, with
the marks, the regions and the key changes inside. Its message adds the
things that do not move:

```text
moved the region Bridge to bar 77, with 2 marks and regions and 1 key change inside. The clips, the tempo and the meter do not move.
```

Why. The core does not name an extension in its words. The region move
and the section move are two meanings, and each message says its own.

### T1. A change of the time axis is the change at the place

One rule for each command that moves or removes a tempo, meter or key
change. One helper in `runtime/lua/paw/tempo.tl` holds it:
`paw.tempo.change_at(changes, place, what)`.

| The place | The change that the command takes |
| --- | --- |
| No place | The change at the cursor beat, else the one change in the bar of the cursor |
| `17` (a bar) | The one change in bar 17 |
| `17.3` or `@19` (a beat) | The change at that beat |

- No change there: the command refuses and names the nearest change
  before and after.
- Two changes in the bar: the command refuses and names each one.

Messages, word for word (the review case: the cursor in bar 89, a change
of 78 bpm at 90.3.00):

```text
no tempo change in bar 89. The nearest: 100 bpm at 29.1.00, 78 bpm at 90.3.00. :tempo.move 85 90.3 moves the one at 90.3
bar 89 has 2 tempo changes: 90 bpm at 89.1.00 and 78 bpm at 89.3.00. Give the beat: :tempo.move 85 89.3
moved 78 bpm from 90.3.00 to 85.1.00
removed 78 bpm at 90.3.00: 100 bpm from 29.1.00 plays on
removed 6/8 at 85.1.00: 4/4 from 1.1.00 goes on
```

`:tempo.move` keeps its refusal "the start's tempo does not move".
`:tempo.ramp` keeps the change in effect, because a ramp changes the
change before the cursor, and its message already names the bar.

Why. A command that takes the change in effect can change a bar far
from the cursor, with a message that does not say where. The rule "at
the place" is the rule of `x` on a point of the tempo lane. A refusal
that names the nearest changes costs one more command, and the user
sees which change it is.

### T2. The core owns the commands of key changes

Key changes are core data (ADR 0058). The core gets:

| Command | Effect |
| --- | --- |
| `:key` | Shows the key and its changes |
| `:key <name> [at <place>]` | Sets the key, or a key change at a place |
| `:key off` | Removes the key of the project |
| `:key.remove [place]` | Removes the key change at the place (T1) |
| `:key.move <to> [place]` | Moves the key change at the place to `to` |

Messages:

```text
key: C major, then A minor from 85.1.00 and C major from 101.1.00
removed the key change to A minor at 85.1.00: C major from 1.1.00 goes on
moved the key change to A minor from 85.1.00 to 77.1.00
the key A minor at 85.1.00 comes from the region Bridge: :region.set Bridge key= removes it
```

The musicops extension removes its command `key` and its alias. It
listens to the event of the core for its scale. A region with a key is a
key change for the harmony (`runtime/lua/paw/harmony.tl:661-720`). So
`:key.remove` names the region in place of a silent failure.

Why. A command that edits core data is core. The extension keeps the
scale and the operators.

### U1. The phonemizer of a note is sung, and the engine says which one sang

- The engine sends a field `fallback` in its `Phonemes` message: the
  indexes of the notes whose own phonemizer it could not use.
  `NoteMapper` gives no name when it does not know the type. The engine
  then logs the type at the level `warn`.
- The check of problems adds a problem of kind `phonemizer` for each
  such note:

  ```text
  `amor` asks for DiffSinger Spanish Phonemizer and sings with Arpasing: the engine does not know DiffSinger Spanish Phonemizer
  ```

- The phoneme row of the piano roll shows the phonemes that the engine
  sang. The review saw `en/…` because the old engine sang English. The
  design adds no change there. The test of U1 proves the row.

### U2. The extension and the engine agree on the protocol

- The protocol goes to 1.1 on both sides
  (`extensions/utau/engine/PawUtau.Protocol/Messages.cs:9`,
  `extensions/utau/lua/utau/proto.lua:11`). The engine adds the
  capability `note-phonemizer` to its `Hello`.
- At `Hello`, the extension compares the major and the minor version.
  An engine with another major is refused. An engine with an older
  minor runs, with one warning:

  ```text
  utau: the engine at /nix/store/…/bin/old-engine speaks protocol 1.0, and this extension needs 1.1. Notes with their own phonemizer sing with the part's. Build the engine again (nix build .#utau-engine) or set utau_engine to a new one.
  ```

- When no engine is found, the message names each place that the
  extension looked:

  ```text
  utau: paw-utau-engine not found. Looked at: the option utau_engine (not set), $PAW_UTAU_ENGINE (not set), <extension>/bin/paw-utau-engine (no file), PATH (no match)
  ```

- `:utau.status` shows the path, the version, the protocol and the
  capabilities of the engine.

Why. The bug of [P4] was an old engine that kept its silence. A version
check at the start finds each such case, not only this field.

### U3. The language warning reads fewer clues and the phonemizer of each note

- A verdict needs two words of one language and none of the other
  (`MIN_WORDS = 2`). A word with `ñ`, `¿` or `¡` counts as two words.
- The check groups the notes of a clip by the phonemizer that sings
  them: the phonemizer of the note, else the one of the part. A note
  with a Spanish phonemizer is not in the group of the English one.
- The cost: a rare false warning, for example a lyric of two words of
  a name with an accent. The quick fix and `:utau.phonemizer` stay the
  answer. Question Q5 asks the owner.

### U4. No false "cannot be sung"

- The engine sends phonemes only when the part is up to date
  (`part.PhonemesUpToDate`), and stamps them with the number of the
  request that they answer. The fix is in `Session.OnPhonemized`
  (`Session.cs:402-413`): the check comes before the send.
- The extension keeps its wait until phonemes come with a number at or
  past the number of its last change. It already does this
  (`init.lua:755-773`). With correct numbers, the check of problems
  waits for the final phonemes.
- `tell()` (`problems.tl:402-420`) takes a count back. When the count
  of a clip falls to 0, the message is:

  ```text
  utau: Lead vocal: each note can be sung now
  ```

### U5. `:utau.phonemizer` lists in a pager, with display names

`:utau.phonemizer` with no name opens a pager (`paw.ui.page`), as
`:musicops.scales` does:

```text
Phonemizers for Lead vocal: English Arpasing (the singer's default)
  ● EN ARPA      English Arpasing                        en
    DIFFS DE MARZ DiffSinger German Marzipan Phonemizer  de
    DIFFS ES     DiffSinger Spanish Phonemizer           es
    …
```

- Each line gives the tag, the display name and the language. The type
  name goes. A query matches the tag, the display name and the type
  name, so `:utau.phonemizer DIFFS ES` and `:utau.phonemizer spanish`
  both work.
- The engine sends the tag in its list of phonemizers. The fix is in
  `extensions/utau/engine/PawUtau.Engine/Lists.cs`.

### U6. The start shows no CUDA error

- The log sink of the engine (`Bootstrap.cs:15-46`) sends the line of
  the CUDA detector at the level `info`. `:utau.status` says
  `no CUDA GPU: DiffSinger renders on the processor`.
- The extension shows the first line of a log message only. The full
  text goes to the log file of paw.
- The lines "`UTAU voice` is not installed" come from a start without
  `PAW_HOME`. They are in the area of TASK-951.

### U7. The utau commands act on the selection

`:utau.preset`, `:utau.batch`, `:utau.retake` and `:utau.timing` take
their targets as `note.set` does (`runtime/lua/paw/views/pianoroll_note.tl:361-378`):

1. In the piano roll: the selected notes, else the note at the cursor,
   else the notes of the clip.
2. In the arrange view: the selected clips, else the clip under the
   cursor.
3. A range (`:'<,'>`) gives its clips.

Each command calls its batch function once for each clip, with the set
of notes, in one undo step. The message names the clips:

```text
preset vib_gentle on 3 clips of Lead vocal: 48 notes
```

### U8. A render error names the note, the alias and the line of `oto.ini`

- The engine catches `SynthRequestError` and reads its `Item`: the
  note index of the phone, the lyric, the alias, the file of `oto.ini`
  and its line (`FileTrace`, read through `OuInternals`). It sends the
  error with these fields, and the part and the note id from the mirror.
- The extension puts the error in the quickfix list, and `]q` goes to
  the note. The message:

  ```text
  utau: Lead vocal, bar 86.2, `love`: the alias `l ah` ends before it starts (cutoff before offset), oto.ini line 212 of Milk/B4. Change the lyric, or fix the line in the voicebank
  ```

- An error with no request (other errors) keeps `e.Message`, with the
  phrase as a bar range in place of its hash.
- The words "ends before it starts" come from the class of the error.
  `CutOffExceedDurationError` gives "ends after the end of its sound
  file".

### U9. A part with no phonemizer gets one that fits its lyrics

When a part has no phonemizer and its voicebank gives none:

1. The extension guesses the language of the lyrics (U3).
2. For English, the engine tries each English phonemizer on a short
   fixed text, and counts the phonemes that the voicebank has an alias
   for. It takes the phonemizer with the most, and keeps the result for
   the voicebank.
3. The part sings with it, and the project does not change. The
   message, one time for each part:

   ```text
   utau: Lead vocal: Milk has no phonemizer of its own, and the lyrics are English. It sings with English Arpasing (41 of 44 test phonemes in the voicebank). :utau.phonemizer changes it.
   ```

Why a probe and not a fixed default. The classic English voicebanks use
different alias sets (`Arpasing`, `VCCV`, `CVVC`). A fixed default sings the
wrong aliases on many of them. Question Q4 asks the owner.

### U10. The audio of a phrase always arrives (hand-off from TASK-948)

- The extension keeps the audio of a phrase whose part has no device
  yet, and puts it when the device comes.
- After each layout, the extension asks the engine again for each final
  phrase with no audio. A new protocol message `AudioWanted { track,
  hashes }` makes the engine clear `Sent` for those phrases and call
  `EnsureAudio`.
- TASK-948 adds the provider of renders (its ADR 0228). This fix makes
  its wait end.

### K1. Touch by keys rides

- In touch mode, while the song plays, a change of a control that no
  hold holds starts a ride: a key, a knob of a controller, or a command.
  The control stays held while changes come.
- The ride ends when no change comes for `touch_ride` (a new option,
  2 s by default), or when the song stops. Then the lane joins back to
  its old values over 1/8 beat, as now.
- A drag of a fader keeps its hold (`automation_hold`).

```text
before: + every 1 s for 8 s -> 8 bumps of 0.6 s, 40 points
after:  + every 1 s for 8 s -> one ride of 10 s, the steps of the keys
```

### K2. A pass leaves the base value as it was

A pass ends when the ride ends, when the latch ends, or when the song
stops. Then the kernel puts the base value of the control back to the
value before the pass. The undo step of the pass holds the change of
the base value.
The lane holds the pass. The same rule applies to latch mode.

### K3. The fader shows the value that plays

When a lane drives a control, the mixer strip and `K` show the value of
the lane at the playhead, with the mark `A`:

```text
 Bass        Bass
 -8.5 dB     -6.5 dB A
 (before)    (after)
```

`mixer.rs` `facts()` reads the lane at the playhead for the volume and
the pan when a lane drives them.

### K4. The step and the message of a pass

The undo step of a pass is "touch pass on Bass: volume". At the end of
the pass, the message is:

```text
touch pass on Bass: volume, 12.1.00 to 20.3.00, 14 points
```

## 3. Contracts

| Contract | Change | ADR |
| --- | --- | --- |
| `project.meta.sections` (saved data of an extension) | Goes. The regions hold the sections. | 0236 |
| `paw.time.rearrange(plan)`, `paw.api.time_rearrange` | New | 0236 |
| Event `edit.rearrange { from, to, pieces, nest? }` | New | 0236 |
| The Lua module `sections` | Same functions, read from the regions. `interop.sections()` goes. | 0236 |
| `:section.move` | New forms `before=` and `after=`, and `!` | 0236 |
| `:tempo.move`, `:tempo.remove`, `:timesig.remove` | Take the change at the place (T1) | 0237 |
| `paw.tempo.change_at(changes, place, what)` | New | 0237 |
| `:key`, `:key.remove`, `:key.move` | Core commands. musicops loses `key`. | 0237 |
| Option `touch_ride` | New | 0238 |
| The touch pass: base value, step label, mixer value | Changed behavior of the kernel and of `paw.mixer` facts | 0238 |
| The utau protocol (1.0 to 1.1): `fallback` in `Phonemes`, the capability `note-phonemizer`, `AudioWanted`, the fields of a render error, the tag in the list | Internal to the extension and its engine. No ADR: the engine and the extension ship together. | none |

## 4. Tests

| Fix | The test that guards it | The test that would have caught the bug |
| --- | --- | --- |
| S2 | Rust, `model/rearrange.rs`: a table of plans (move, repeat, delete, copy) against each kind (a clip cut at an edge, lane edges, a mark, a held mark, a region inside, a parent region, a cut region, key, tempo, meter, a ramp cut, a piece of 9 bars and 2 beats). A property: a move and its reverse give the old project, for sections of whole bars. | The row "tempo and key move with their piece" |
| S1, S3 | `extensions/sections/tests.lua`: a song with three regions, a tempo change, a meter change and a key change in the bridge. Real keys `\SH`. Asserts: the order of regions, the tempo, meter and key at the new place, the message word for word, `u` gives the old project in one step. | The same test, on main: the tempo stays |
| S1 | The same file: a project with `meta.sections` opens with regions and the message | none (new behavior) |
| S4 | The same file: a region across the end of Bridge refuses the move, and the project does not change | none |
| S5 | `tests/regions.lua`: the message of `:region.move` | none |
| T1 | `tests/tempo.lua`: a table of places (none, a bar with one change, a bar with none, a bar with two, a beat) for `:tempo.move`, `:tempo.remove` and `:timesig.remove`, with the messages | The row "the cursor in bar 89, the change at 90.3" |
| T2 | `tests/harmony.lua`: `:key.remove`, `:key.move`, the region key, with the messages | `:key.remove` exists |
| U1, U2 | `extensions/utau/tests.lua`: a `Hello` of protocol 1.0 gives the warning. `extensions/utau/tests_singing.lua` (skips without the engine and the test voicebank): a note with its own Japanese phonemizer on a part with another one sings with its own, and the reply has no `fallback` | The test of `tests_singing.lua`, on the old engine |
| U3 | `extensions/utau/tests.lua`: a table of lyrics (two Spanish words, one word with `ñ`, an English line with `café`, a note with a Spanish phonemizer) | The row of two Spanish words |
| U4 | `extensions/utau/tests_singing.lua`: `:transpose 1` over 40 notes gives no "cannot be sung". `extensions/utau/tests.lua`: a count that falls to 0 gives the message of U4. | The transpose row |
| U5 | `extensions/utau/tests.lua`: the pager opens, a line has the tag and the display name, `:utau.phonemizer DIFFS ES` sets it | none |
| U6 | `extensions/utau/tests.lua`: a `Log` of several lines shows its first line | none |
| U7 | The test `batch edits and tuning presets change the vocal clip under the cursor` moves from `extensions/utau/tests_singing.lua` to `extensions/utau/tests.lua`, so that it runs without the engine. With real keys, `vic` over two clips, then `:utau.preset vib_gentle` changes both. A second row: two notes selected in the piano roll, and only they change. | The new test, on main |
| U8 | `extensions/utau/tests.lua`: an `Error` with the fields of a failed request gives the message and a quickfix entry that `]q` reaches | none |
| U9 | `extensions/utau/tests_singing.lua`, tier `release`: a classic English voicebank gets an English phonemizer | none |
| U10 | `extensions/utau/tests.lua`: audio that comes before its device plays when the device comes | none |
| K1, K2, K4 | Rust, `session/write.rs`, with the clock of the session: changes every 1 s for 8 s make one pass and one join. The base value after the stop is the value before the pass. The label of the step. | The row "one pass for keys 1 s apart" |
| K3 | Rust, `api/mixer.rs`: the facts of a strip with a lane give the lane at the playhead. `tests/automation.lua`: the test of a pass of `+` and `-` in touch mode (keys 0.7 s apart, `T.advance`) asserts one ride with no return to the lane between the keys, the base value after the stop, and the strip text. | The same test with its new asserts, on main |

## 5. The build plan

| Step | Work | Files | Agent | Size |
| --- | --- | --- | --- | --- |
| 1 | The rearrange rules of the model, the `Held` trait, the Rust tests and the property | `crates/paw-model/src/model/rearrange.rs`, `ripple.rs`, `marks.rs` | paw-builder | L |
| 2 | `Session::rearrange`, the API, `paw.time.rearrange`, the event, the words | `crates/paw-core/src/session/rearrange.rs`, `words.rs`, `api/arrange.rs`, `runtime/lua/paw/time.tl` | paw-builder | M |
| 3 | The sections extension on regions: the data, the old list, `\Sa` `\Sx`, the ruler row | `extensions/sections/lua/sections/init.lua`, `ui.lua`, `README.md`, tests | paw-builder | M |
| 4 | The section edits through the rearrange: the messages, `!`, `before=` `after=`, delete the Lua rebuild | `extensions/sections/lua/sections/arrange.lua`, `ui.lua`, tests | paw-builder | M |
| 5 | The register of a section holds its time axis (ADR 0236, part 4) | `crates/paw-core/src/session/paste.rs`, the registers, `extensions/sections` | paw-builder | L |
| 6 | The interop writers read the regions only | `extensions/interop/lua/interop/init.tl`, `rpp/export.tl`, `dawproject/export.tl`, `tests_rpp.lua` | paw-worker | S |
| 7 | The message of `:region.move` | `runtime/lua/paw/regions.tl`, `tests/regions.lua` | paw-worker | S |
| 8 | `paw.tempo.change_at`, `:tempo.move`, `:tempo.remove`, `:timesig.remove` | `runtime/lua/paw/tempo.tl`, `tempolane.tl`, `tests/tempo.lua`, `docs/reference` | paw-worker | M |
| 9 | Core `:key`, `:key.remove`, `:key.move`. musicops loses `key`. | `runtime/lua/paw/harmony.tl` or a new `keys` command module, `extensions/musicops/lua/musicops/keys.lua`, tests, docs | paw-worker | M |
| 10 | The engine: phonemes only when up to date, `fallback`, protocol 1.1, the capability, the tag in the list | `Session.cs`, `NoteMapper.cs`, `Lists.cs`, `Messages.cs`, `EngineHost.cs` | paw-builder | M |
| 11 | The extension: the version check, the places it looked, `fallback` problems, the count that falls, `:utau.status` | `engine.lua`, `proto.lua`, `init.lua`, `problems.tl`, `commands.lua`, tests | paw-builder | M |
| 12 | The language clues and the phonemizer of each note | `sung.tl`, `problems.tl`, tests | paw-worker | S |
| 13 | The pager of phonemizers and the query by tag | `commands.lua`, `sung.tl`, tests | paw-worker | S |
| 14 | The start noise: the sink and the first line | `Bootstrap.cs`, `init.lua`, tests | paw-worker | S |
| 15 | The utau commands on the selection | `commands.lua`, `batch.lua`, `tests.lua`, `tests_singing.lua`, README | paw-worker | M |
| 16 | The render error with the note, the alias and the line of `oto.ini`, in the quickfix list | `RenderScheduler.cs`, `InternalAccess.cs`, `init.lua`, tests | paw-builder | M |
| 17 | The probe of English phonemizers | `ProjectMirror.cs`, a new probe in the engine, `init.lua`, tests | paw-builder | M |
| 18 | The audio that always arrives: `AudioWanted`, the audio kept for a late device | `RenderScheduler.cs`, `Messages.cs`, `proto.lua`, `init.lua`, tests | paw-builder | M |
| 19 | The touch ride and the option `touch_ride` | `crates/paw-core/src/session/write.rs`, `runtime/lua/paw/options.tl`, Rust tests | paw-builder | M |
| 20 | The base value after a pass, the label, the message | `write.rs`, Rust tests | paw-builder | S |
| 21 | The fader shows the lane | `crates/paw-core/src/api/mixer.rs`, the mixer view, `tests/automation.lua` | paw-builder | M |
| 22 | The pages: the sections README, the utau README, `docs/reference` (options, commands), the tutor lesson of extensions | the pages | paw-worker | S |

The order of the steps:

- Steps 1 to 4 are one bundle: the core change of the ticket. Steps 6,
  7, 8, 9 and 22 can go in parallel with it.
- Steps 10 and 11 go together, because they change the protocol on both
  sides. Steps 12 to 18 then follow in any order.
- Steps 19 to 21 are one bundle.
- Step 5 can wait for a later milestone. The message of a put tells the
  user what stays.

## 6. Questions for the owner

1. **Q1. The old list of sections.** Convert `meta.sections` to regions
   when a project opens, or drop it, by the rule of no compatibility
   before a release? Recommendation: convert, and remove the converter
   before the first tagged release. It is 20 lines, and the projects of
   the reviews have sections.
2. **Q2. The level of the sections.** The top level of the regions,
   with the option `section_level` for a song with one region over all
   of it? Recommendation: yes.
3. **Q3. A section that is not whole bars long.** Move it and start a
   new bar at its end, with the words of S3, or refuse the move?
   Recommendation: move it and say it. A pickup bar is common, and a
   refusal blocks the move.
4. **Q4. The default phonemizer of an English part.** A probe of the
   voicebank (U9), or one fixed phonemizer for each family?
   Recommendation: the probe, with its result in the message.
5. **Q5. The language warning with two clues.** Accept a rare false
   warning to catch two Spanish words? Recommendation: yes.
6. **Q6. The length of a touch ride.** 2 s by default, or a latch until
   the stop for each key? Recommendation: 2 s, with the option. A latch
   until the stop writes the last key value over the rest of the song.

## 7. Overlaps with the other designs

- **TASK-948 (renders), ADRs 0228 and 0229.** The provider of utau
  renders is theirs. U10 is the engine side of "rendering N final" that
  their F5 gives to this ticket. A render error of utau goes into the
  quickfix list, as their writers do.
- **TASK-950 (feedback and keys), ADRs 0233 to 0235.** The words of
  `\SH` are in this design (the part "What a section move says"). Their step words stay the net. The report
  of `u` names the step "move section Bridge". `q` in the curve editor,
  which starts a macro, is a key with two meanings: ADR 0235.
- **TASK-951 (load and save), ADRs 0230 to 0232.** The path of the
  engine, `PAW_HOME` and the doctor are theirs. U2 gives the message of
  the extension when it finds no engine.
- **TASK-952 (note entry), ADRs 0239 to 0241.** ADR 0240 puts the
  written chords beside the key changes. The rearrange carries them as
  held values (S2, rule 5). The key change of `mk` in insert mode stays
  theirs, and it uses the core key commands of T2.
