# Recording

<!-- tags: recording input-and-recording inputs monitoring -->

A part records audio from the input device, or MIDI from the MIDI ports.
For the devices, see [Audio devices](audio-devices.md), for MIDI ports and
MIDI files, see [MIDI](midi.md), and for the takes that recording makes, see
[Takes](takes.md).

## The input of a part

A part takes audio from one channel, or from a pair of adjacent channels,
of the input device. The input goes into the part before its devices, so a
guitar goes through the amp simulator on its part.

```lua
local gtr = paw.add_part({ name = "Guitar" })
gtr.input = "1/2"            -- or "1", "3", nil for none
gtr.monitor = true           -- hear it without arming
gtr.armed = true             -- record it
paw.transport.record()       -- recording on, and play
paw.transport.stop()         -- the take becomes a clip where recording began, a moment later
paw.transport.recording = false

local keys = paw.add_part({ name = "Keys" })
keys.midi_input = { port = "Keystation 49", channel = 1 }   -- MIDI from one port (and channel); nil for all
```

| Field of a part | Value |
| --- | --- |
| `input` | `"1"`, `"1/2"`, `"3"`, or nil for no audio input. A pair is two adjacent channels, so `"1/3"` is an error. A project file with a bad input does not load. |
| `monitor` | True: you hear the input, also when the part is not armed. |
| `armed` | True: the part records. |
| `midi_input` | `{ port, channel }`: MIDI from one port, and optionally one channel. Nil: all ports. |

### The input list

`I` in the arrange view (or the input button on the part header in the
graphical window) lists all the inputs of a part:

| Heading | Entries |
| --- | --- |
| audio | no audio input, each channel, each adjacent pair, named with the device: `UR22mkII · 1`, `UR22mkII · 1/2` |
| MIDI | all ports, or one port |
| MIDI channel | all channels, or one channel |
| MIDI out | the port and channel where the part sends MIDI (see [MIDI](midi.md#midi-output)) |

- A choice that is saved but not available now (a pair that the device
  does not have, a port that is disconnected) shows as selected, with the
  mark `missing`.
- `paw.audio.choices(part)` gives the list, and
  `paw.audio.choose(part, choice)` selects an entry.

| Command | Effect |
| --- | --- |
| `:part.input 1/2` | Set the audio input of the part. |
| `:part.midi Keystation ch=1` | Set the MIDI input of the part: a port by some of its name, and a channel. |

`Tab` completes the port and the channel.

### The header

- The part header shows the input (`UR22mkII · 1/2`) and the level at the
  input, and the level shows even when the part is not armed or monitored.
- While a part is armed or monitored, its meters, the master's meters
  and a tuner on it move with the input, even when the song is stopped.
- In the terminal, `I` next to `M S R` on the header switches the monitor
  on or off. In the graphical window, the loudspeaker next to the input
  button does the same. `<A-i>` also switches the monitor.

## Rules

- **Monitor.** You hear the input of a part when the part is armed, or
  when its monitor is on. An armed part always monitors, so what you hear
  is what paw records. A part with no input ignores both. A part without
  an audio input that is monitored plays MIDI input, and records nothing.
- **The selected part plays the keyboard.** While no part is armed, the
  part of the cursor plays MIDI input as if its monitor is on, and it
  records nothing. `paw.opt.midi_follows_selection = false` turns the
  behavior off, and the project does not change.
- **A part that always plays the keyboard.** A script can give a part
  to `paw.api.engine_follow_always`, and [step input](piano-roll.md#step-input)
  gives it the part of the active clip while it's on. The part plays MIDI
  input even while another part is armed, in place of the part of the
  cursor, and it records nothing. The armed part still plays and records
  the input.
- **Filtered controls.** A key or a controller in the input filter doesn't
  sound on any part and isn't recorded (see [MIDI](midi.md)).
- **What records.** While `paw.transport.recording` is on and the
  transport plays:
  - each armed part with an audio input records its dry input (before
    its devices) to a WAV file.
  - each armed part without an audio input plays and records MIDI input:
    from all ports, or from the port (and channel) of its `midi_input`.
- **Where a take starts.** `R` (`:transport.record`) with the song
  stopped moves the playhead to the cursor and records from there, as
  `<Space><Space>` plays from the cursor. If you put the playhead on
  purpose (`gs`, `gp`, a click on the ruler) and did not move the cursor
  after that, `R` records from the playhead, and it also does so while the
  song plays. `paw.transport.record()` always records from the playhead. With `paw.opt.play_from = "playhead"`, `R` still records from
  the cursor, and `<Space><Space>` plays from the playhead.
- **What you hear while you record.** An armed part with an audio input
  plays only its input while the take records, so its clips under the take
  are silent. With a punch, its clips play before
  the punch in and after the punch out. Other parts play as usual.
- **The end of a take.** A stop, or recording off, ends the take, and a seek
  starts a new take. `Esc` in normal mode, with nothing else to cancel,
  stops the song and keeps the take, and the message names the take. paw adds the clips of a take, audio and MIDI, as one
  undo step, and it cuts notes that are held at the end.
- **When the clips come.** The stop key returns at once and doesn't wait
  for the audio engine. The clips of the take come a moment later, when the
  engine has let go of the take and its files are complete. paw then sends
  the event `transport.recorded` with the number of the take, and
  `paw.api.transport_get().closing` counts the takes that stopped and have
  no clips yet. A script that reads the clips after `paw.transport.stop()`
  waits for that event.
- **A recording round the loop.** With the loop on, recording continues
  round the loop, and each time round becomes a take of one clip over the
  loop (see [Takes](takes.md)). The last take plays, and the name of the
  clip shows which take it is (`take 3 ‹3/3›`).
  - What you played before the loop start becomes a separate clip before
    it.
  - The first time round counts if it started at the loop start or
    before. The last time round counts if it reached at least half of the
    loop.
  - With the loop off, a take is one clip.
- **A take in a subproject.** The clips and the notes of a take are on the
  beats of the [subproject](subprojects.md#time-inside-a-subproject) that
  played when you recorded them. With a tempo of its own, the clip has the
  length in beats of the subproject. A subproject that plays in more than
  one place gets the take through the block that you entered, or else
  through the block at the playhead or the nearest one. The place is fixed
  when the take starts: you can leave the subproject or move its block
  while it records. A clip cannot start before beat 0 of the subproject.
  If the take started earlier, the clip starts at beat 0, and a message
  says how many seconds it leaves out. The file has all of the sound. A
  take that ended before beat 0 goes to beat 0 whole, as a clip of its own
  also over another clip, and a message says so. If the take goes on after
  the block ends, a message says how many seconds of it make no sound
  there. A take from after the end of the block is after that end, and a
  message says so too. A take that `:recover` puts back from a safety copy
  starts at the same beat.
- **Audio recorded over a clip.** When you record audio over an audio clip
  on the same part, the new recording becomes the active take of that
  clip, and what the clip played before stays as a take that does not
  play. paw cuts the clip where the recording starts and ends, so the
  takes line up. A recording round the loop over a clip adds all its takes
  to the clip. The part of the recording where no clip was stays a clip of
  its own. Use `[t` and `]t`, or `zt`, to choose a take (see
  [Takes](takes.md)). The recording and these changes are one undo step.
  MIDI recorded over a clip follows `paw.opt.midi_record` instead.

## Count-in

`paw.opt.count_in` is the number of bars that the metronome counts before
a take that starts with the song stopped. It is a whole number from 0 to
16, and 0 (the default) gives no count-in. Any other value, such as 2.5,
gives an error that names the value, and the count-in does not change.

| Keys, command | Effect |
| --- | --- |
| `:countin 1` | Count one bar. |
| `:countin off` | No count-in. |
| `:countin`, `gM` | Count-in on or off. |

- The record button, `R` and `paw.transport.record()` count in. Play with
  record mode on also counts in. A punch in by hand while the song plays
  does not.
- The clicks use the tempo and time signature at the playhead. paw plays
  one click on each beat, and a higher click on the first beat of each bar. They
  sound when the metronome is off too, with the same latency as the song.
- The playhead does not move during the count, and the song and the take
  start on the frame after the count, so the recording lines up as it does
  without a count-in.
- `paw.transport.counting` is the number of beats that remain (0 when no
  count runs). The status line and the clock of the graphical window show
  `count 3`, and the record button blinks on the beats.
- A stop, or `Esc`, during the count cancels it, which leaves no take,
  nothing recorded, and record mode off.

## The click

The metronome and the count-in play the same click, and the commands below set it.

| Command | Effect |
| --- | --- |
| `:click` | Shows the level, the accent and the output of the click. |
| `:click level=-6` | The level of the click in dB, -60 to +12 (`paw.opt.click_level`). |
| `:click accent=off` | The same click on each beat. `accent=on`: a higher click on the first beat of a bar (`paw.opt.click_accent`). |
| `:click output=3` | The click plays on outputs 3 and 4 of the audio device, and not in the main output (`paw.opt.click_output`). `output=song`: with the song. |

- An output that the device does not have plays no click.
- A render never has the click.

## MIDI overdub

`paw.opt.midi_record` tells what a MIDI take over a clip becomes.

- `"new"` (the default): the take is a clip of its own, on top of the
  clip. `J` or `:j` merges them later.
- `"merge"`: when the take ends, paw joins its notes into the MIDI clips
  that it is over, in the same undo step as the take. A take round a loop
  stays a clip of takes.

## Punch in and out

With `paw.transport.punch_enabled` on, a take records only from
`punch_start` to `punch_end` (in beats). The song plays before and after.

- Recording starts and stops on the frames at those points, so the clip
  covers the range exactly, and a note held across the punch out is cut there.
- If recording starts inside the range, it records from the playhead to
  the punch out. If it starts after the range, it records nothing and
  says so.
- With the loop on too, each time through the range is a take of one clip
  over it. The first time counts if it started at the punch in or before.
  The last time counts if it reached at least half of the range. A range
  that goes past the loop end is cut there.
- The range is saved with the project, as the loop is, and undo does not
  change it.
- The range is red on the ruler of both frontends. In the graphical
  window, it is below the loop, you drag its ends as you drag the ends of the
  loop, and the timeline menu has the entries.

| Keys, command | Effect |
| --- | --- |
| `:punch` | Punch on or off. The first `:punch` with no range set uses the visual selection, or the loop. |
| `:punch 5 8` | Punch over bars 5 to 8 (as `:transport.loop` counts them). |
| `:punch selection` | Punch over the visual selection, or the loop if there is no selection. |
| `gI` | Punch on or off. On a selection: punch over it. |

## Pre-roll

The pre-roll is how long the song plays before the punch in, or before the
playhead when punch is off, for a take that starts from a stop.

| Option | Range | Effect |
| --- | --- | --- |
| `paw.opt.pre_roll` | 0 to 16 bars | Whole bars before the punch in or the playhead. |
| `paw.opt.pre_roll_seconds` | 0 to 30 s | Seconds before that, in parts of a bar. |

| Command | Effect |
| --- | --- |
| `:preroll 2` | Two bars. |
| `:preroll 3s` | Three seconds. |
| `:preroll off` | No pre-roll. |
| `:preroll` | Pre-roll on or off. |

The timeline menu of the graphical window has the same entries.

- Pre-roll applies when the transport is stopped and recording starts. The
  playhead moves back by the bars, from the bar line at or before the punch
  in (or before the playhead when punch is off), and then by the seconds, and
  the song plays from there.
- paw records nothing until the punch in, or until the playhead when punch is
  off, so the take starts on that frame and the clip starts exactly there.
  With punch off, the take has no end and stops when you stop.
- A playhead that is already further back does not move.
- A playhead inside or after the punch range gets no pre-roll. A take that
  starts while the song plays also gets no pre-roll.
- A count-in comes before the pre-roll. It counts at the start of the
  pre-roll, and then the song plays from there.
- The pre-roll belongs to you, as the count-in does, and it is not saved with
  a project.

## Recording offset

Sound that you play with the song is heard late and arrives late, so paw
moves each take earlier by the sum of these delays:

- The delay of the devices. paw delays the song and the metronome by the
  latency of the slowest chain, so that all chains stay in time.
- The output latency that the audio system reports, or one block when it
  reports none.
- The input latency that the audio system reports, for an audio take.
- `paw.transport.record_offset` milliseconds, for the latency that the
  audio system does not report.

`paw.api.engine_get()` gives the first three, in milliseconds, as
`latency`, `output_latency` and `input_latency`. See
[How to set the recording offset](../how-to/set-the-recording-offset.md).

## Files

- Recordings go into the `media` directory next to the project file.
- A project that is not saved records into
  `~/.local/share/paw/recordings`. When you save it, paw links or copies
  these files into `media` next to it, and points the clips there. The
  original files stay for the earlier undo steps.
- Every two seconds, paw updates the WAV header of a take and writes the
  file to the disk, so a file that a crash or a power loss leaves is a
  valid WAV with all but its last seconds.
- A safety copy names the audio files of a take from its start, and it
  holds the notes and the controller moves that you played up to the
  moment of the copy. paw makes a copy at most `paw.opt.autosave` seconds
  after you play a note, as after a change of the project. So after a
  crash you can lose the notes of the last 60 seconds, and about the last
  two seconds of audio. If `paw.opt.autosave` is 0, paw makes no copies,
  and a crash loses all the notes of the take.
- After a crash, `:recover` puts the take back on its part as a stop does.
  A take that went round the loop comes back with its takes. Sound that you
  recorded over a clip becomes a take of that clip. Notes that you recorded
  over a clip become a clip of their own or join the clip, as
  `paw.opt.midi_record` was set for the take. A note that you held at the moment of
  the copy ends there. One `u` takes back every take that came from the
  copy.
- A take for a slot of the launcher comes back as a clip of its own on the
  timeline, not in the slot.
- If a safety copy names an audio file that paw cannot put back as a clip,
  a message names the file, and `:recover` lists it as a take that no clip
  uses. A copy that an older version of paw wrote is such a case.
- If the `media` directory holds takes that no clip uses and that paw
  wrote after the last save, paw says so when the project opens.
  `:recover` lists them so that you can add them, and it works even after
  you move the project folder.
- The name of a take file comes from the name of the part, as in
  `Lead-Vox-take1.wav` for the part `Lead Vox`, and it has the name of the
  lane too when the lane is not `Audio`, as in `Drums-Overhead-take1.wav`.
  When you add a take with `:recover`, paw puts it on the part and lane
  whose names give that file name. A lane that records sound comes before
  a part that only has the name. If two or more parts or lanes give the
  file name, paw puts the take on the first lane, or on the first part when
  no lane gives it. The message names all of them, and it gives the number
  of a part when two have the same name. If none gives it, for example because you renamed or removed the part after the
  take, paw puts the take on a new part and says so.
- A take file doesn't record where the take began, so `:recover` puts it at
  the start of the song, or at the start of the subproject for a part in a
  subproject. One `u` takes back the import.
- If paw cannot write a file (the disk is full), recording stops. paw
  keeps what it wrote as a clip, and a message names the part, the file
  and the reason.
- If paw cannot finish a file (its last header fails, or the program that
  writes it stops), recording stops and paw never changes or removes the
  file. It copies the sound that the file holds to a new file beside it,
  `<name>-recovered.wav`, and the clip plays the copy. The message names
  the part and both files.
- paw removes a take's file only when the take recorded no sound at all.
- If the disk falls behind while you record, the sound that it could not
  take in is lost, and a message says which part lost sound while the
  take goes on. paw writes silence there, so the sound after it stays in
  time on every part. Each clip that lost sound shows a `!` in the
  columns where the silence is, and `K` on the clip names the part and
  the range, as in `lost while recording mic: 1.1.250 to 1.1.500`. The
  project keeps these marks when you save it.
- If the disk has room for less than `paw.opt.record_warn_minutes` (30)
  minutes when recording starts, paw says how many minutes remain.

## Import sound files

| Way | Effect |
| --- | --- |
| `:import take.mp3` | Import a sound file. With no name, it shows a list of files. |
| `:clip.import` | Put a file on the part at the cursor. |
| `paw.import_audio(path, { part = ..., lane = ..., start = ... })` | Import in Lua. It returns the clip, the number of cue points it made into marks, the number it left out, and the limit. |
| a file name on the command line | Open the file where a project would open. |

A WAV can hold cue points, which other programs write as markers. paw
puts a mark of the kind `cue` at each cue point that the clip plays, with
the label of the point as its name and the note of the point as its note
(see [Marks and regions](marks.md)). paw reads the first 1000 cue points
of a file, and the message of `:import` counts them, and says how many it
left out. One `u` takes back the clip and its marks.

`paw.pick.file` is the list of files that extensions use.
