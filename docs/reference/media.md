# Media files and audio clips

<!-- tags: media media-files relink offline-clips audio-clips fades -->

The sound files of a project are its media. The media page describes how a project finds its files, how paw reads them, and the operations on audio clips. For the steps to find lost files, see [How to relink lost media](../how-to/relink-missing-media.md).

## Paths

- A saved project names the sound files inside its folder by a path relative to the project file, and it names other files by their full path, so you can move or copy a project folder.
- When a project opens and a file is not at its path, paw looks for the file in this order:
  1. relative to the project (the last parts of its old path),
  2. in the directories where it found other lost files,
  3. by name, in the folder tree of the project,
  4. by size, in the folder tree of the project, when `media.json` has
     the file.

  When `media.json` has the file, paw uses a file that it finds only if the file has the same hash, so paw finds a file with a new name and does not use a different file with the same name. paw tells you about each file that it did not use ("…/take1.wav has the same name but other sound").
- A file found at a different place marks the project as changed, and a save then keeps the new place.
- paw reports the files that it cannot find in one message. Their clips stay in the project, silent, with `offline = true` in their state (`paw.clip(id).offline`, and in `paw.frontend.state`), and both frontends write "offline" before their names.
- A file that goes away while the project is open, or comes back, shows on its clips within a second. The same holds for a file whose folder, or a folder above it, gets a new name.
- A save keeps the path of a file that paw cannot find.
- Old projects with full paths open with no change.
- The media of a custom clip (the files that its kind names) and the audio file of its sound follow the same rules as sound files, so `paw.media.list` lists them and `relink`, `search` and `collect` change them.
- A kind can say that a file is derived, which means that the kind makes it from other files (in `media/derived`). paw never reports a derived file as missing, and `collect` does not copy it, because the kind makes it again.

## What a file is

paw knows each media file by the BLAKE3 hash of its bytes, so the path tells where the file is and the hash tells what the file is.

- A project folder keeps the hash, the size and the format of each file in `media.json` (see [Project files](project-files.md)).
- paw hashes a file one time on each computer. The index `~/.local/state/paw/media-index` keeps the hash of each file by its path, size, modification time and `inode` number, and when a project opens, paw reads the size and the time of each file and finds its hash in the index.
- paw hashes the other files in the background, so the project plays immediately and nothing that plays waits for a hash. A save hashes the files that do not have a hash yet.
- When a file has a different hash than `media.json` has, the file changed on the disk. Its clips play the new file, and paw tells you one time, with "take1.wav changed since the project was saved: its clips play the new file". The project is then changed, and a save keeps the new hash.
- `paw.media.list()` gives the `hash` and the `size` of each file when paw knows them.

## Commands

| Command | Effect |
| --- | --- |
| `:media.relink` | List the files that paw cannot find. Select one, then the file that it is now, and paw then looks for the others next to it. You can also select "Search a directory" and a directory. |
| `:media.relink <dir>` | Look for these files in a directory. |
| `:media.relink <old> <new>` | Point a file that paw cannot find to a new file. If the new file has other sound than the old file had, paw asks first. |
| `:media.missing` | List the files that paw cannot find. |
| `:media.collect` | Copy each file from outside the project folder into `media` next to the project, and point the clips to the copies. The original files stay. paw copies the same bytes one time, so a file with the same hash as a file in the folder is not copied, and its clips play that file. |
| `:pack <dir>` | Write a copy of the project that holds every file it uses into the new folder `dir`, and leave the project as it is. See [A portable copy](project-files.md#a-portable-copy). |

`paw.opt.copy_imports = true` makes each import copy its file into `media` immediately.

| Function | Result |
| --- | --- |
| `paw.media.missing()` | The files that paw cannot find. |
| `paw.media.list()` | Each file: `{ path, missing, inside, on_disk, hash, size }`. |
| `paw.media.relink(old, new, anyway)` | Point a file to a new file. A file with other sound fails, unless `anyway` is true. |
| `paw.media.search(dir)` | Look for these files in a directory. |
| `paw.media.collect()` | Copy the files into `media`. Gives `{ copied, same, missing, dir }`. |
| `paw.media.pack.ask(dir)` | Show what a pack into `dir` copies, and write it on `<CR>`. |
| `paw.media.pack.start(dir)` | Write the pack into `dir` without a question. Gives false and says why when paw refuses it. |
| `paw.pick.file({ directory = true })` | Select a directory. |

Each change is one undo step. The event `media.missing` (`{ files, found }`) comes after a project opens with files that paw did not find, or found at a new place.

## Sample rates

paw converts a sound file at a different rate than the engine (or than a render) one time, when it loads the file. The converter is a band-limited windowed-sinc resampler (`rubato`, 256 taps), so no frequency above the Nyquist frequency of the new rate folds back, and a tone keeps its level and position. A change of the engine rate converts the file again.

## Waveforms

paw keeps the waveform overview of each file in the bake cache, `~/.cache/paw/bakes`, by a hash of the bytes of the file, so after the first time paw draws a long file zoomed out from the overview, without a decode. The same holds after you move or copy the file or the project, and for each project that uses the same file, and a changed file gets a new overview.

The hash is the hash of [What a file is](#what-a-file-is). Until paw knows the hash of a new file, paw makes its overview from the sound, and when paw knows the hash, the overview goes into the cache.

## Long files

paw decodes a sound file on a thread of its own when the file has more than 8 megabytes of decoded sound (about 22 seconds of stereo at 48 kHz), or when its header does not tell how long it is (an MP3 file with no length in its header, for example). No key waits for this decode. paw converts the file there too, and makes its waveform overview.

- Until the decode ends, a clip of the file plays silence and shows a flat waveform.
- When the decode ends, paw builds the clip again, and the clip plays and draws its file.
- A clip that you add before the decode ends takes its length from the header of the file. When the header gives no length, paw guesses the length from the size of the file.
- If the decode finds a length that differs by more than 10 ms, paw corrects each clip that still has the length it took, and says so: `stream.mp3: length set from the decoded file (was 0:01.0, now 0:00.2)`. A clip that you trimmed or looped before the decode ended keeps its length.
- The correction is part of the undo step that added the clip, when that is the last step. Otherwise it is an undo step of its own, "set the length of" the clip "from its decoded file". While an undo group is open, the correction waits until the group closes.
- A render waits for the decodes at its own sample rate, so it is the same to the bit, and it plays each clip with the length that the decode found.

paw decodes a shorter file at once, when a clip first needs it.

A file whose decoded sound is larger than `paw.opt.media_stream` megabytes (64, which is about three minutes of stereo at 48 kHz) does not stay in memory.

- paw writes the decoded sound into files in `~/.cache/paw/media` (converted there, if its rate is not the rate of the engine), and paw maps these files into memory.
- The engine reads them as any other samples, and the system reads the pages from the disk and releases them when memory is low.
- The kernel asks for the next seconds before the playhead (and before the loop start), so the audio thread does not wait for the disk.
- paw keeps the decoded sound between runs, by the identity of the file, so a recording of one hour opens immediately the second time.
- The cache stays within `paw.opt.media_cache` gigabytes (16), and the files used least recently go first.
- `paw.media.list()` tells for each file if it is `on_disk`.
- `paw.opt.media_stream = 0` keeps all files in memory.
- Renders read the same files, and are the same to the bit.
- A render, and the decode that makes the waveform overview, give the pages that they read back to the system every few seconds, so a long file never counts whole in the memory of paw.

## Fades

An audio clip has `fade_in` and `fade_out`, in beats, and the curve of each fade, `fade_in_curve` and `fade_out_curve`.

| Way | Effect |
| --- | --- |
| `clip.fade_in = 1` | A fade-in of one beat. |
| `clip.fade_in_curve = 0.5` | The curve of the fade-in. |
| `:clip.fade in=1 out=2 curve=0.5`, `<Space>cf` | Set the fades of the clip. `curve` sets the curve of both fades. |
| `\fi`, `\fo` | In the arrange view: a fade-in up to the cursor, a fade-out from the cursor. A count gives the beats. `:clip.fade.cursor in curve=-1` gives the curve too. |
| `:clip.crossfade 1` | Extend the clip under the start of the next clip by one beat, and fade the two across each other. The curve of both fades is -1, so the sound keeps its power, and `curve=` gives another. |
| `<Space>.` after `\fi`, `\fo` or `\fx` | Open the [adjust panel](keys.md#the-adjust-panel) on the curve of the fade. `+` and `-` change it by 0.25, and `<Esc>` keeps it as one undo step. |

The curve is a number from -1 to 1, and 0 is a straight line. A fade in or a fade out starts with the curve 0, and a crossfade (`\fx`) starts with the curve -1. A fade has the gain `x` to the power `2^curve`, where `x` goes from 0 at the edge of the clip to 1 at the other end of the fade.

| Curve | The gain halfway through the fade | The level near the edge of the clip |
| --- | --- | --- |
| `1` | 0.25 | changes slowly, then fast |
| `0` | 0.5 | changes at the same rate all the way |
| `-1` | 0.71 | changes fast, then slowly |

Two fades with the curve `-1` across each other keep the power of the sound, because the squares of their gains add up to 1, so a crossfade has no dip in the middle. Two fades with the curve `0` keep the sum of the levels, and the power dips by 3 dB in the middle of a crossfade of two different recordings.

The message of each fade gives its length and its curve, for example `Guitar fades in over 2 beats, with the curve 0.5`. A split keeps the curve of each fade on the half that keeps the fade, and `:clip.reverse` swaps the curves with the fades.

An edge that cuts into a recording always gets a fade of three milliseconds, so splits and cuts of audio do not click.

## Operations on audio clips

| Command | Effect |
| --- | --- |
| `:clip.reverse` | Play the audio clip at the cursor backwards. A `reverse` goes into the edit list of the clip, and a second `:clip.reverse` takes it away. The fades of the clip change ends. |
| `:clip.gain 1.2 1.3 -12` | A gain of -12 dB on a part of the clip, from 1.2 to 1.3 seconds of the clip, in its edit list. |
| `:clip.gain.by -1` | Change the gain of the whole clip by -1 dB, inside -60 dB to +24 dB. In the [audio clip view](audio-clip-view.md), `+` and `-` run it with 1 dB, or with the count. |
| `:clip.edits` | List the edit list of the clip. |
| `:clip.edits.clear` | Take away the edit list of the clip. It plays its file again. |
| `:clip.normalize -1` | Set the gain of the clip so that its loudest sample is at -1 dB. |
| `:clip.glue` | Join the clip and the audio clips that touch or overlap it on its part into one clip. The new clip plays a new file of what they played together (gains, fades and overlaps, without the devices of the part). |

No operation changes the original file. Each is one undo step.

`:clip.normalize` and `:clip.glue` read the whole sound of their clips, so they run in the background, and the key returns at once with a message such as `normalizing Vox…`. When the work ends, the result is one undo step with its own message. The same command again on the same clip while it runs stops it, and so does `Esc`.

If the sound of a clip changes, if a clip to glue moves, if the tempo changes or if a clip is deleted before the work ends, nothing changes, and the message says so. A new name changes nothing. The file of a glue that lands nowhere goes to the `unused/` folder beside `media/`, because paw never deletes a file. Opening another project stops the work too.

| Function | Effect |
| --- | --- |
| `paw.media.reverse(clip)` | `:clip.reverse` |
| `paw.media.gain_part(clip, from, to, db)` | `:clip.gain` |
| `paw.media.gain_by(clip, db)` | `:clip.gain.by`. It returns the new gain, or nil and the reason when the gain is at its limit. |
| `paw.media.pencil(clip, at, values, channel)` | Draw samples over the samples of the clip from `at` seconds of the clip (a pencil fix), in channel 0 or 1, or in both. |
| `paw.media.edits(clip)` | The edit list: `{ { kind = "reverse" }, { kind = "gain", from, to, db }, { kind = "pencil", at, channel, values } }`, in seconds of the sound. |
| `paw.media.clear_edits(clip)` | `:clip.edits.clear` |
| `paw.media.normalize(clip, level, done)` | `:clip.normalize`. It returns the number of the job, and `done(result)` gets `{ state, gain }` when it lands. |
| `paw.media.glue(clip, done)`, `paw.media.glue({ a, b, c }, done)` | `:clip.glue`. It returns the number of the job, and `done(result)` gets `{ state, id, file, glued, unused }` when it lands. |
| `paw.media.stop(job)` | Stop a job of `normalize` or `glue`. Nothing lands. |

### The edit list of an audio clip

An audio clip has two kinds of change that keep its file as it is.

- The settings of the clip are where it starts in the file and its length (a cut), its gain, its fades, and its stretch and pitch, and the engine applies them as it plays.
- The edit list holds play backwards, a gain on a part, and pencil fixes, in order. The clip plays a version of its file that paw makes with the list, on a different thread, as it makes a stretched clip.

The edit list has more facts.

- paw keeps a large version in the bake cache, `$XDG_CACHE_HOME/paw/bakes` (`paw.api.media_store` sets its size). The version comes again from the file and the list, so deleting the cache loses nothing.
- In a project folder, the edit list is the file of the clip, `parts/<part>/lanes/<lane>/takes/<take>/<clip>.edits.json`, and `take.json` names it as `edits_file`.

For stretch, pitch and loops of clips, see [Stretched and repeating clips](stretch.md), and for import, see [Recording](recording.md#import-sound-files).
