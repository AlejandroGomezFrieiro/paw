# The project keeps the sung audio of a vocal part

Design of TASK-984, for the builds TASK-985 and TASK-986. Proposed ADRs: 0261, 0262 and 0263. No code changed.

## For the owner, in plain words

**What a musician sees change.**

- A saved song opens and its voices play at once. The singing engine does not start, and it does not have to be installed.
- After an edit, only the phrase that you changed is sung again, and at times the phrase right beside it. The old sound of the phrase plays until the new one is ready, as it does today.
- Undo, copy, move and a take that you had before give the sound back at once, with no new singing.
- A tempo change sings again only the phrases that play under the new tempo.
- A phrase that does not match its notes is named: on the ruler of the piano roll, in the Problems list and in an export. No part waits for ever.

**What it costs.** The song of the last review is 5 minutes and 23 seconds long and has 8 vocal parts. Its folder has 317 MB now. It gets about 27 MB more. The most that 8 parts of 5 minutes can cost, if they sing all the time, is 113 MB. A save copies only the phrases that are new.

**What it does not do.** The first time a phrase is sung takes as long as today. A computer with no engine plays the song, but it cannot sing a change. A song that you saved before this work is sung one more time, at the first play. Save it then, and it keeps the sound.

**Questions that only you can answer.**

1. When you change a phrase and save, the old sound is not in use any more. paw has the rule that it never deletes a file. Should the old sound go to `unused/`, or leave the project folder? I recommend that it leaves the folder. It is not something you made, paw still has it in its cache, and `unused/` would grow by 200 KB for each phrase that you change.
2. When you install a newer version of a voice or of the engine, should paw sing your old songs again by itself? I recommend no. The song keeps the sound that you approved. `K` says that the voice is newer now, and `gR` sings the clip with it.
3. You export on a computer with no engine, and one phrase is old. Should the export stop, or write the old sound? I recommend that it stops and names the phrase. `missing=skip` then writes the file with the sound that is there. A plugin that does not load does the same today.

## 1. Findings and causes

Line numbers are of main at the base of this ticket. "Confirmed" means that I read the code or ran a check. The checks are in part 11.

| Finding of the ticket | Result | Cause and place | Fix |
| --- | --- | --- | --- |
| The sung audio goes at exit | Confirmed | `extensions/utau/lua/utau/voices.lua:28` names the folder `utau-voices/<pid>`, and `voices.lua:49` removes it at `exit` | A3, A4 |
| An open starts the engine and asks for each phrase again | Confirmed | `extensions/utau/init.lua` calls `utau.schedule()` when it loads and on `project.loaded`. `sync_engine` (`init.lua:601`) starts the engine when a vocal part is there | A5 |
| 62 starts, 13392 requests, 346 phrases, 94 % of the finals under 200 ms | Confirmed with the log script | 327 phrases were asked for again 6337 times. Only 81 of these were new renders. The other answers came from the disk cache of OpenUtau. The loss is the start and the phonemizer, not the voice | A3, A5 |
| The state of a phrase is in many tables | Confirmed, and there are more | Lua: `layouts`, `received`, `waiting_audio`, `resent`, `fresh_after`, `expected`, `voices.voices`, `render_errors`. Engine: `States`, `Cache.Sent`, `SentStartSec`, `Quiet`, `Waiting`. The device has its own list too | A3 |
| Each edit describes the whole song | Partly wrong | Only an edit of a vocal part does it, or a change of a project field. A drum note costs nothing. But a mark or a region reads each vocal clip, because `project.changed` calls `schedule()` with no test | B1 |
| | Not in the ticket | The snapshot is one of three readers. `problems.refresh` (`problems.tl:465`) reads each vocal clip a second time, and `follow.lua:50` lists all of them two times | B1 |
| One new note sends the whole clip again | Confirmed, and worse | One **changed** note also does. `send_delta` (`init.lua:470`) removes each old note and sends each note. The engine can already take one note by its id (`ProjectMirror.cs`, step 7 of `Apply`) | B1 |
| A tempo change drops the audio in memory | Confirmed, and worse | `RenderScheduler.cs:317` drops it. `StampTimeAxis` (`ProjectMirror.cs:633`) also puts the whole tempo map in each phrase hash. So the disk cache misses too, and the engine renders each phrase again. The stamp also has the time signatures, which do not change the sound | A1, B2 |

Three more findings from this work:

- **The hash of the engine is not a full key.** It does not have the unison, the shift in cents, the AI pitch mode, the steps of DiffSinger or the version of the voicebank. An option that changes only these gives the same hash. `EnsureAudio` (`RenderScheduler.cs:379`) then sees `cached.Sent` and sends nothing. From the code, `:utau.unison` is not heard until `gR`. I did not run this case.
- **The hash can change when nothing changed.** OpenUtau computes the length of a phoneme as the difference of two absolute times. A move changes the last bits of that difference in 2034 of 4096 cases that I computed. Some of these lengths are in the hash.
- **Vocal parts in a subproject do not sing.** `M.vocal_parts` reads `api.part_list()`, which gives the parts of the song only.

## 2. The decision in short

A **maker** is an extension that makes the sound of notes outside paw. A **kept sound** is the sound that a maker gave for a group of notes, which is one phrase. The kernel owns the kept sounds.

```text
 notes, voice, curves, tempo              the maker (utau, later Rust)
          |                                        |
          v                                        |
   key of the phrase  ---- known? ----> play it    |
          |                                        |
          +---- not known: ask ------------------->|  sings
                                                   |
   kernel: table of phrases  <---- sound ----------+
          |            |
          v            v
   the clip plays it   bake cache, and `kept/` in the project at a save
```

### 2.1 Which kind of thing it is

It is a third thing, made from parts that the kernel has.

| Candidate | What fits | Why it is not enough |
| --- | --- | --- |
| Derived take (ADR 0082, ADR 0091) | A recipe, a result and a freshness | A take is a clip with an undo step. Each phrase that lands would be an edit, and a song has hundreds. ADR 0172 already rejected utau as a producer node |
| Kept result of the bake store (ADR 0048) | The name by content, the provenance, the limit of 16 GB, no undo step | A cache can go at any time and does not travel with the project |
| Freeze (`session/freezing.rs`) | The file is made in the cache and copied into the project. The key has one stamp for each group | It replaces a whole part or block with one clip, and one edit makes all of it stale |
| Files of a device, or `ext/<name>/` | They travel with the project | They are in memory and in base64. 27 MB is too much for that |

So the design takes the store and the provenance from the bake cache, and the group stamps and the copy into the project from the freeze. The new part is the unit, which is a phrase, and the maker that is not paw.

The bake scheduler does not fit. It runs jobs that start and end alone. A singing engine is an open session with drafts, and the phrase at the cursor comes first (ADR 0087). The queue stays in the engine.

### 2.2 How it plays

The clip plays its kept sounds. The sync adds one region for each phrase to the piece of the MIDI clip. An engine `Piece` can already hold notes and audio (`crates/paw-engine/src/clip.rs:430`). The sound enters the part before its devices.

The `utau` device adds its phrases to its input (`devices/utau.lua`, `mix`), so the sound passes through it. When the extension is not there, paw passes over the device (`sync/devices.rs`, `add_device`) and the effects after it still play. I rendered one phrase in both cases, and the two files have the same bytes.

The choice removes four things:

- the player in the device, its list of files and `device_post`;
- the `voice` parameter and `assign_voices`, which give wrong numbers (TASK-981);
- the file of 32-bit floats for each phrase;
- the start in seconds. A region starts at the beat of its first note, less the lead of the phrase. So a move of the clip or a tempo change before it moves the sound with no message.

The device stays for its curves and for the audition of a note.

### 2.3 What identifies a phrase

paw makes its own key. It has four stamps, as the key of a freeze has five (`crates/paw-model/src/model/freeze/key.rs`):

| Stamp | What is in it |
| --- | --- |
| `notes` | Each note of the phrase: start from the first note, length, pitch, lyric, and `meta.utau`. Also each note nearer than 1 second before or after the phrase |
| `voice` | `meta.utau` of the device (singer, phonemizer, renderer, options) and what the maker adds: the default lyric, the language that it found |
| `curves` | The values of the lanes of the device under the phrase, on a grid of 5 ticks |
| `tempo` | The tempo under the phrase, counted from its start. No tempo before or after it, and no time signature |

The key has no id, no place in the song and no name. The times of notes are rounded to the 480 ticks of the engine.

**Which edits change it.**

| Edit | Key |
| --- | --- |
| Pitch, length, lyric, tuning or phoneme of a note | Changes for its phrase, and for a neighbor nearer than 1 second |
| Move or copy of the clip, or of the whole phrase | Same |
| Another voice, option or renderer | Changes for the part |
| A point of a curve | Changes for the phrases under it |
| Tempo change under the phrase | Changes |
| Tempo change before or after it, a mark, a region, a time signature | Same |
| A newer engine or voicebank | Same. The record names the version, and `K` says that it is another one |

**The hash of the engine has a second use.** An edit near a phrase changes its key, but often not its sound. The engine cuts the clip and gives its hash. If a known sound has the same hash, the same `voice` stamp and the same version, it is the same sound. paw gives it the new key and asks for nothing.

### 2.4 How paw finds the phrases with no engine

Only the engine knows where a phrase ends. So the record of each sound says how many notes it has and gives the hash of its first note. paw walks through the notes of a clip. At each note it looks for the longest known sound that starts with that note and has the same key.

No record names a clip or a note id. So most of these cases need no code of their own:

| Case | What happens |
| --- | --- |
| Undo, redo | The notes are as before, so the key is known. The sound is there at once |
| Copy, move, glue, paste | The same notes have the same key. Two copies share one file |
| Another take of the clip | Its notes have their own keys |
| Split between phrases | Each half finds its phrases |
| Split inside a phrase | Both halves are stale. Each plays its part of the old sound until the new one lands |
| Trim | Notes that the edge hides are not sung. A phrase that lost a note is stale |
| Freeze | A freeze renders what plays. Its key gets the hash of each kept sound, so a new phrase makes the freeze stale. Today a change of the voice does not (`NOT_SOUNDED` leaves out `meta`) |
| Subproject | The key uses the tempo at the place of each block. Blocks with the same tempo share one file. To sing there is new work of the maker (part 9) |
| Delete | The part is silent there. An undo brings the sound back |

For a stale phrase, the table keeps what each clip played last. A new clip takes what played at its place, so a split stays audible.

### 2.5 Where the sound is

- **While you work:** in the bake cache, `bakes/<id>/sound.flac` with `about.json`. A crash loses no phrase that landed. A draft is only in memory.
- **At a save:** paw copies each sound that the project plays, and does not have yet, into the folder. Other takes count.

```text
song/
├── kept/utau/3f9a0c…e1.flac    the sound of one phrase
├── kept/utau/3f9a0c…e1.json    its record
└── kept.json                   the clips that play a stale sound, if there are some
```

The record has the maker, the version, the four stamps, the count of notes, the lead, the gain, the hash of the sound and of the engine, the phonemes and the sung pitch. The roll shows the phonemes and the pitch with no engine.

The folder has no index file. The name of a file is its key, a file never changes, and two people who merge with git get no conflict.

- **After a save:** a phrase that lands goes into the folder by itself, when the notes on the disk are still the notes that it sings. It never makes the project "changed", because it can always be made again.
- **Not in use:** see question 1. A save removes only files of `kept/` that paw wrote.
- **`:pack` and `:media.collect`** take `kept/` with them. `media/derived/` is not the place: collect leaves it out, because the kind of clip makes it again. The other computer cannot do that.
- **A project with no folder yet** has its sounds in the cache only. The first `:w` copies them.
- **A file that is broken or gone** is a phrase with no sound. paw says so, and does not stop the open.

## 3. The state of a phrase has one owner

The owner is the kernel: the table `KeptSounds`. Lua and the engine keep no state of a phrase. The engine keeps its queue (`RenderQueue` of TASK-973), where "these two lists are the only record" of the work.

| State | Shown as | What plays | Means |
| --- | --- | --- | --- |
| `sung` | `sung` | its sound | The key is known |
| `stale` | `stale` | the old sound | Something changed, and nobody asked for it yet |
| `absent` | `not sung` | nothing | No sound, and nobody asked for it yet |
| `waiting` | `waiting` | the old sound or nothing | Asked for |
| `rendering` | `rendering` | the old sound or nothing | The engine said that it started |
| `draft` | `draft` | the draft | The final sound comes |
| `failed` | `failed` | nothing | The engine refused, with a reason |

| From | What happens | To |
| --- | --- | --- |
| any | an input changed, and the new key is known | `sung` |
| any | an input changed, the key is not known, a sound was there | `stale` |
| any | the same, and no sound was there | `absent` |
| `stale`, `absent` | the gate is open, or a command or a render asks | `waiting` |
| `waiting` | the engine cut the clip, and its hash is known | `sung` |
| `waiting` | the engine starts it | `rendering` |
| `rendering` | a draft lands | `draft` |
| `waiting`, `rendering`, `draft` | the final sound lands | `sung` |
| `waiting`, `rendering`, `draft` | the engine refuses, or the sound is all silence | `failed` |
| `waiting`, `rendering`, `draft` | the engine says "gone", or its connection ends | `stale` or `absent`, and asked for again when an engine is there |
| `failed`, `sung` | `gR` | `waiting` |

**Why no part can wait for ever.** Each ask has a number and one end: a sound, a refusal, "gone", or the end of the connection. An answer for an older version of the clip is dropped, because the newer version is already asked for. One rule of time is left: the engine sent nothing at all for one minute while an ask is open. paw then starts it again, as `M.stalled` does today. `PHONEMIZE_GRACE` and `fresh_after` go.

## 4. When the engine starts

The rule is the gate of ADR 0048. It is closed at an open. An edit of a vocal part, `gR`, a command that needs the engine, or a render that needs a phrase opens it. The engine then sings each phrase of the song that is `stale` or `absent`, and the phrase nearest to the cursor comes first.

The start of playback opens the gate too, but only when a phrase in the song is not `sung`. **A song saved before this build has no kept sound.** It opens silent, says so, and its voices are sung at the first play. `:utau.render` does it for one part. After the next save it plays at once.

The engine hears only the clips that need singing. A clip whose phrases are all `sung` is not sent. An open of the reviewed song, and then one edit, sends 1 clip and not 126.

## 5. What the user sees

The ruler row `sung`, on a computer with no engine, after an edit of the second phrase:

```text
 bars  |41       |42       |43       |44       |45       |46
 sung  |sung     |stale              |sung     |not sung
```

| Where | Words |
| --- | --- |
| Open, all phrases sung | nothing |
| Open, some are not | `3 phrases are not sung as written: 1 stale on Lead, 2 not sung on Adlibs (:copen)` |
| Open, a song from before this build | `the voices of 8 parts are not sung yet: play sings them` |
| `K` on `stale` | `stale: the notes and the tempo changed since it was sung. The old sound plays. gR sings the clip` |
| `K` on `sung`, newer voice | `sung with another version of the voice or the engine. gR sings the clip again` |
| `:copen` | `Lead 42.1: "hold me down" is stale: the notes changed` |
| `:copen` | `Adlibs 45.1: "oh yeah" is not sung yet` |
| `:copen` | `Lead 83.1: "fade away" failed: the phonemizer does not know "zh" (D4)` |
| `gR`, no engine | `utau: the singing engine is not installed, so nothing can be sung. The old sound plays (:checkhealth utau)` |
| Export, no engine | `export stopped: 2 phrases are not sung as written, and the singing engine is not installed. missing=skip writes the sound that is there` |
| Save while phrases are sung | `saved song/project.toml; 3 phrases are still sung, and go into the project when they land` |

The words come from the core. The maker gives its title, "the singing engine". No key is new.

## 6. An edit sends only what changed

The kernel says which clips need singing, with the event `kept.changed`. The adapter does not listen to `clip.*` for this work.

| Edit | paw reads | paw sends |
| --- | --- | --- |
| A note | the notes of that clip | the notes that differ, by note id |
| A clip is moved | the head of the clip | its new place |
| A curve | that lane | the curve, for the clips under the change |
| Voice or option | the config of the part | the config. The engine makes the phonemes again by itself |
| Tempo | the tempo map | the tempo map |
| Mark, region, name | nothing | nothing |
| Undo to notes that were sung | nothing | nothing. The clip is sent when it needs singing again |

**Stable note ids.** The model has them: `Note.id` names a note for its whole life (`crates/paw-model/src/model/clip.rs:479`). I changed, removed, saved and loaded notes, and each note kept its id. The adapter sends `note.id` in place of `index` (`init.lua:373`). Some places read a note by its place in the clip, and must change: `payload.encode`, `keep_own`, `unsingable`, `renderer.note_ids`, `take_info`, `problems.tl:248` and `singer.tl:139`.

The adapter keeps one short text for each note that it sent, so that it can find the notes that differ. It is a record of the wire, not of the model (ADR 0120).

**What a tempo change sings again.** Only phrases whose `tempo` stamp changed. The engine gets a constant global stamp, and puts the tempo under each phrase in the hash of that phrase. The stamp of the axis has one reader in OpenUtau, the hash itself (`RenderPhrase.cs:565`), so a constant is safe. `AiPitch.cs` already changes a hash in this way.

**The cost of one key.** Counted on a copy of the reviewed song, with 54 parts, 705 clips and 13806 notes. 8 parts are vocal, with 126 clips and 831 notes.

| One changed note | Now | After |
| --- | --- | --- |
| Calls of the API | 2056 | about 15 |
| Vocal clips read | 126, two times | 1 |
| Notes encoded | 830 | the notes of the clip, 7 on average |
| Notes sent | each note of the clip | 1 |
| Grows with the song | yes | no |

The kernel computes keys only for the clip that changed. "After" is a count from the design, not a measurement.

## 7. Size of a project

Measured on 194 final phrases of the review, 850 seconds in all. The median phrase has 4.2 seconds.

| Format | Size of 1 second | A median phrase | The reviewed song (575 s) | 8 parts that sing for 5 minutes (2400 s) |
| --- | --- | --- | --- | --- |
| 32-bit floats, as today in the cache | 176 KB | 734 KB | 101 MB | 423 MB |
| WAV, 16 bits | 88 KB | 367 KB | 51 MB | 212 MB |
| FLAC, 16 bits | 47 KB | 196 KB | **27 MB** | **113 MB** |
| WavPack, 16 bits | 48 KB | 199 KB | 28 MB | 115 MB |
| Opus, 96 kbit/s | 14 KB | 59 KB | 8 MB | 34 MB |

The notes of the reviewed song sing for 508 seconds, counted from the project. 575 is my estimate with the lead and the tail of each phrase. The project has 317 MB before and about 344 MB after.

**FLAC with 16 bits.** paw reads and writes it already. It loses nothing here, because the disk cache of OpenUtau has 16 bits too, so a phrase that comes from that cache never had more. A phrase can be louder than full scale, so paw stores it at full scale and keeps the gain in the record. FLAC with 24 bits costs about two times more for a true float sound. Opus loses sound, and paw does not write it.

A record has about 2.5 KB, so the records of a song are under 1 MB.

## 8. Contracts that change

| Contract | Change | ADR |
| --- | --- | --- |
| Model | `Reads` (what a maker reads), `KeptKey` (the four stamps) | 0261 |
| Bake store | `Operation::Outside`, a closed case with the maker and the key | 0261 |
| `paw.kept.maker(name, options)` | Registers a maker: its title, its kind of device, what it reads, and `sing(asks)` | 0261 |
| `paw.api.kept_cut`, `kept_put`, `kept_fail`, `kept_lost` | The maker gives the cut of a clip, a sound, a refusal, or the end of its connection | 0261 |
| `paw.api.kept_phrases`, `kept_ask` | A view reads the phrases of a clip. A command asks for them | 0261 |
| Event `kept.changed` | `{ part, clip, maker }` | 0261 |
| Need of an offline span | `Need::Kept`. The provider of utau goes | 0261 |
| Key of a freeze | The group `clips` gets the hash of each kept sound that plays | 0261 |
| Project folder | `kept/<maker>/`, `kept.json` | 0262 |
| Protocol of the engine | Version 2.0, below | 0263 |
| States of the row `sung` | `stale` and `absent` are new (ADR 0172, point 5) | 0263 |

Another extension can use all of this: a synthesizer of speech, a bridge to a commercial singing program, or a render on another computer. Nothing in the kernel names utau or a phoneme.

**Protocol 2.0.** The engine sends no sound that paw did not ask for.

| Message | Change |
| --- | --- |
| `ClipCut` (was `PhraseLayout`) | For one clip: each phrase with its hash, note ids, lead and length. No state |
| `Sing` (was `AudioWanted`, `Invalidate`) | The phrases of one clip to sing, in order, with "draft first" and "not from the cache" |
| `PhraseAudio` | Gets the clip. Loses the start |
| `PhraseEnd` (new) | Started, refused with note and reason, or gone |

`RenderScheduler.cs` loses `States`, `CachedAudio`, `Quiet`, `EnsureAudio`, `SendAgain` and `InvalidateAllCaches`. The disk cache of OpenUtau stays.

**ADR 0007 stays as it is.** The new logic is in the kernel (Rust) and in the engine (C#). Both stay when utau moves to Rust. The Lua side gets smaller: `voices.lua` and most of `init.lua:398` to `init.lua:810` go, and an adapter of about 200 lines is left to throw away.

## 9. Build plan

Each step is one commit that can go to main alone. TASK-981 comes first.

| Step | What | Useful alone because | Type, size |
| --- | --- | --- | --- |
| **A1** | Model: `Reads`, `KeptKey`, and the search of phrases by content. New file `crates/paw-model/src/model/kept_sound.rs` | It is the rule of freshness, with its tests | `paw-builder`, M |
| **A2** | Kernel: the table, the asks, the store in the bake cache, the regions in `sync/clips.rs`, the API, the need of a span, the key of a freeze. New folder `crates/paw-core/src/kept_sounds/` | Each extension can give a clip a sound | `paw-builder`, L |
| **A3** | utau is a maker. Protocol 2.0, note ids, the adapter, the thin device. `voices.lua` goes | No part waits for ever, and a song that opens again takes its sound from the cache | `paw-builder`, L |
| **A4** | Project folder: save, land after a save, remove, `:pack`, `:media.collect`, subprojects. `session/folder/` | The song plays on another computer | `paw-builder`, M |
| **A5** | The gate, the words of part 5, `:copen`, the export, the phonemes and pitch of the record in the roll | An open starts no engine | `paw-builder`, M |
| **B1** | One clip for one edit. `follow.lua` and `problems.tl` read only the clip that changed | A key does not get slower on a long song | `paw-builder`, M |
| **B2** | Engine: a constant stamp of the axis, and the tempo under the phrase in its hash | A tempo change uses the disk cache too | `paw-worker`, S |

A1 to A5 are TASK-985. B1 and B2 are TASK-986. A3 already meets the second criterion of TASK-986, because paw then asks by its own key. B1 needs A3.

**Tests of each step.**

- **A1**, Rust: a table with one row for each edit of part 2.3. A property test: move, copy and undo give the same key. A property test: a change of one input changes its stamp and no other stamp.
- **A2**, Rust and Lua, with a small maker in the test: each row of the state table in part 3. A render with the extension and without it gives the same file. An ask that never gets a sound ends when the connection ends. The audio thread does not allocate.
- **A3**, Lua with the fake engine: for random edits, if the payload of a phrase changes, its key changes. The test finds an input that the key forgot. A C# check: each `Sing` gets one end.
- **A4**, Rust: save, load with an empty cache, and each phrase is `sung`. A phrase that lands after a save is in the folder, and the project is not changed. A broken file gives `absent` and one message. Two saves with no edit write nothing.
- **A5**, Lua with real keys and no engine: open, play, export, and `K` on each state. A counter shows zero starts of an engine at an open.
- **B1**, Lua: a song with 8 vocal parts of 16 clips. One note is changed, and the test counts 1 read, 1 note sent, and 0 reads for a mark. The same counts on a song of two times the size.
- **B2**, C# check: a tempo change after a phrase gives the same hash, and one under it gives another.

**Pages to change with the build.** `extensions/utau/README.md` says "paw does not save the rendered audio" and tells of the `voice` parameter and of `utau-voices/`. Also `docs/reference/project-files.md`, `bakes.md`, `freezing.md`, `piano-roll.md` (the row `sung`), `extensions.md` (the states and the new registry), `events.md`, `media.md`, `limits.md`, and `docs/explanation/about-project-files.md`.

**Not in these tickets.** Each one is a small ticket after A5:

- A take of `:utau.retake` becomes a field of the note, so `u` brings the old take back. Today a retake has no undo step.
- Vocal parts in subprojects sing.
- `:utau.freeze` becomes the freeze of the core. Its reason was to stop the engine, and a kept sound does that.

## 10. Risks

| Risk | What holds it |
| --- | --- |
| The key forgets an input, and a wrong sound looks right | The test of A3 with random edits. `gR` always sings again |
| 1 second is too little for the neighbors | OpenUtau limits the lead of a phoneme by the gap before it (`UPhoneme.cs:135`), and a lead is normally under 1 second. A phonemizer that reads farther would break the rule. I did not examine each phonemizer |
| A song opens with 140 files to decode | A bake thread decodes them into the disk store, and the phrases near the cursor come first. I did not measure this |
| To encode FLAC costs time | It runs on a bake thread after the phrase already plays. I did not measure it |
| Two answers of the engine for one clip cross | An answer names the version of the clip. An old one is dropped |

**What the fake engine cannot show.** No automatic test uses the real engine, as the owner chose. So these need one session with the real engine and one listener, before A3 and B2 merge:

- if a real phonemizer cuts a clip as the design expects, also when notes overlap;
- if a constant stamp of the axis changes no sound;
- if the sound of a phrase from FLAC with 16 bits is the same to the ear;
- how long the first edit after an open takes, with the start of the engine.

**Overlap with other work.**

- TASK-973: this design needs its `RenderQueue`, and removes its changes to `init.lua` for waits.
- TASK-981: the voice numbers go in A3. Its fix is still right until then. Its message for a refused phoneme stays, and becomes a reason of `failed`.
- TASK-948 (`silent-renders.md`): `Need::Kept` takes the place of the utau provider. `paw.render.provide` stays for others.
- TASK-319: outside programs in bake jobs can use `Operation::Outside`.
- `sections-tempo-utau.md`, part U10: A3 replaces it.

## 11. How the numbers were made

- The log: `utau-engine-log.py` on the log of the review.
- The formats: copies of 194 final phrases, encoded with ffmpeg 9.0.2. FLAC has level 5.
- The counts: a copy of the reviewed song with no media, a dev build, and a counter around each function of `paw.api`. 962 calls are from the sync, 798 from the problems, and 296 from the edit and `follow.lua`.
- The render: one phrase as an audio clip at 44.1 kHz on a part with the `utau` device, and on a part with no extension. The two files of 7 seconds have the same bytes.
