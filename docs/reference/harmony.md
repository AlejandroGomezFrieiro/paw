# Harmony

<!-- tags: harmony chords keys -->

`paw.harmony` reads the chords and the key of the song from its notes. The piano roll shows the chords, snippets and suggestions use them, and a language server can give its own reading. Without an extension, the module is there and uses its built-in reading, and [About the harmony reading](../explanation/about-the-harmony-reading.md) explains how that reading works.

## What paw reads

The reading uses the notes of each part, with the following exceptions.

- Drum parts, which means a part with a drum map (from the drums extension), a `drums` device, or a name that contains drum, perc, kit or beat.
- Muted parts.
- Muted clips.
- Parts that a solo leaves silent. When a part is soloed, the reading uses the soloed parts and the parts that play into them. A send does not carry a solo.
- Clips on a take that does not play, and clips on a muted clip lane.
- Parts inside a subproject, and the clips that place a subproject. The reading does not use what a subproject plays.

A looped clip counts its notes in each repeat, and cuts each note at the end of its repeat, as the engine does. The reading plays at most 65 536 repeats of one clip.

## Chords

| Property | Value |
| --- | --- |
| Roots | the twelve pitch classes |
| Qualities | major, minor, dim, aug, sus4, sus2, 5, 7, maj7, m7, m7b5, dim7, m(maj7), 6, m6, 7sus4, add9, 9, maj9, m9 |
| Step | `paw.opt.harmony_step` beats (0.5). The shortest chord is about two steps. |
| Inversions | The bass note names the inversion: `C/E`, `G7/B`. In an arpeggio, the bass is the lowest note. |
| End | A chord continues over rests until the next chord. The last chord ends with its notes. |

A melody alone, with one note on each beat, gives no chords, and the chord before it continues.

## Keys

The reading finds major and minor keys on all twelve tonics. A key changes only where the new key is established, usually at its dominant. A key that you set with `:key D minor` replaces the key that paw reads, in all of paw, except where a key change that you wrote applies (see below). The project keeps the key as `key` in its `project.toml` (`key = "D minor"`), and undo applies to it. In Lua, you use `paw.harmony.set_key`.

## Key changes that you write

A key change is a key from a beat on. The project keeps the key changes in its `project.toml` as `key_changes`, next to `key`. The pencil's `mk` writes one, and `:key D minor at 17` writes one at bar 17 in one undo step. In Lua, `paw.harmony.set_key("D minor", 64)` writes one at beat 64. A region can have a `key` field too, for example `paw.regions.add(32, 16, "Verse", { key = "E minor" })`, and its key holds over its time until a key change inside it changes the key.

| Command | Effect |
| --- | --- |
| `:key` | Shows the key of the song and each key change, such as `key: C major, then A minor from 85.1.00 and C major from 101.1.00`. With no key set, it names the key that paw works in: `no key set, so paw works in C major`. |
| `:key D minor` | Sets the key of the song. `:key off` clears it. |
| `:key A minor at 85` | Writes a key change at bar 85. `at 85.3` writes it at beat 3 of bar 85. |
| `:key.remove`, `:key.remove 85`, `:key.remove 85.3` | Removes the key change at the cursor, else the one change in the cursor's bar. `85`: the one change in bar 85. `85.3`: the change at that beat. The message says what key goes on. With no change at the place, the message names the nearest change before and after it, and a key that a region gives names its region. |
| `:key.move 77`, `:key.move 77 85` | Moves the key change at the cursor, or at the place after the bar, to bar 77. It takes the change as `:key.remove` does. |

Each of these commands is one undo step.

The key at a beat is the last key change at or before the beat, or the key of a region around it. With neither, it is the key of the project, and with no key set, it is the key that paw reads from the notes. Chord names and numerals use these keys, so a chord is F# in G major and Bb in F major. The key row of the piano roll and the pencil's chords use them too, and the ruler of the arrange view shows each key change over the bars, such as `♮Dm`. When you move or add a key change, paw does not read the notes again.

## Names and numerals

- Chord names use the letters of the key, so a chord is Bb in F major and A# in B major. In C major, and with no key, the names are C#, Eb, F#, Ab and Bb.
- A diminished chord that is not in the key has the name of the leading note that it is, for example G#dim7 before A minor.
- Roman numerals count from the tonic as in the major scale, in each mode, for example `bVII`, `bVI`, `i`, `V7`, `viiø7` and `ii°`.

## In the piano roll

The piano roll shows the chords in a row above the ruler, each chord at its start, and the key at the left edge. In the graphical window, the row is the top of the ruler. The arrange view does not show chords.

After an edit of the notes, the row shows the chords from before the edit until the new reading is complete, which is about 50 ms after the edit on a song of 50 000 notes.

| Option | Values |
| --- | --- |
| `paw.opt.chords` | `"names"` (default), `"roman"`, `"both"`, or `false` for no row |

## Lua

Positions are in project beats. paw reads the harmony again only when the notes change, and then only the clips that changed, so a call on each key press costs almost nothing. A call after an edit waits for the new reading. A view that is drawn on each key gives `true` as the last argument of `chords`, `at` or `key`, and it then gets the reading as it is and does not wait.

```lua
paw.harmony.chords(0, 16)   --> { { at = 0, length = 4, root = 9, quality = "min", bass = 9,
                            --      tones = { 9, 0, 4 }, name = "Am", roman = "i" }, ... }
paw.harmony.at(8)  paw.harmony.next(8)  paw.harmony.prev(8)   -- a chord, or nil
paw.harmony.key(8)          --> { tonic = 9, mode = "minor", name = "A minor", root = 9, scale = "minor", steps = {...} }
paw.harmony.keys()          --> every key, { at, length, tonic, mode, name }
paw.harmony.marked_key(8)   -- the key that you wrote for the beat, or nil
paw.harmony.set_key("D minor")   paw.harmony.project_key()   -- the key set, or nil
paw.on("harmony.changed", fn)    -- the reading changed
```

| Function | Result |
| --- | --- |
| `paw.harmony.chords(from, to, latest)` | The chords in a range. With `latest`, those of the reading as it stands. |
| `paw.harmony.at(beat, latest)`, `next(beat)`, `prev(beat)` | The chord at a beat, after it, before it. Nil if there is none. |
| `paw.harmony.key(beat, latest)` | The key at a beat: a key change or a region's key, else the key of the project, else the key read from the notes. |
| `paw.harmony.marked_key(beat)` | The key that you wrote for a beat with a key change or a region, or nil. |
| `paw.harmony.keys()` | Each key over the song, with `at`, `length`, `tonic`, `mode`, `name`. |
| `paw.harmony.notes(range)` | The notes that sound in the song, each with its `part` and `clip`. `range` has `from`, `to`, `low`, `high` and `except` (a clip to leave out), and a bound that is left out is open. Give a range on a long song. A bound that is not a number, a `from` after `to`, or a `low` above `high` is an error. |
| `paw.harmony.set_key(name, at)` | Set the key of the project. With `at`, write a key change at that beat. |
| `paw.harmony.remove_key(at)` | Remove the key change at a beat. True if there was one. |
| `paw.harmony.key_changes()` | The key changes, `{ beat, key }` each, in order of time. |
| `paw.harmony.project_key()` | The key that is set, or nil. |
| `paw.harmony.provider()` | The name of the provider whose reading paw uses. |
| `paw.harmony.invalidate()` | Tell paw that the answer of a provider changed. |
| `paw.harmony.fresh()` | True if the reading agrees with the notes now, so that `chords`, `at` and `key` answer at once. A view that is drawn on each key asks this first. |
| `paw.harmony.read` | The built-in reading, as pure functions on lists of notes. |

The event `harmony.changed` comes when the reading changes.

### Providers

The reading comes from the provider with the highest priority that gives an answer, and the built-in reading has priority 0. A language server or a script can give a reading, as in this example.

```lua
paw.harmony.provide("my-analysis", function(from, to)
  return { { at = 0, length = 4, root = 2, quality = "m7" }, ... },   -- chords
         { { at = 0, length = 64, tonic = 0, mode = "major" } }     -- keys
end, 100)
paw.harmony.provide("my-analysis", nil)   -- removed
```

- A provider that returns nil gives the reading to the next provider.
- The answer of a provider applies to the range that it covers, and the providers below it give the rest of the song. For example, MIDI LSP gives the chords of the clip that it gets, with their function (`T`, `S`, `D`), and the built-in reading gives the other chords.
- paw adds the names and numerals that a provider does not give.
- paw accepts other names of qualities, such as `major`, `min7`, `dom7` and `half-dim`.

### The keys of an instrument

`paw.harmony.compass(part)` gives the keys that the instrument of a part plays, `{ low, high }` in the keys that you write, or nil when no source knows them. A range that you set on the part (`part.meta.range`) comes before each source, and paw asks the sources in the order of their names. It passes over a source that fails or gives something else, and the log names it. 

It is not `paw.harmony.range`, which guesses from the name of the part. A source is added with `paw.harmony.compasses:put(name, fn)`, where `fn(part)` returns `{ low, high }` or nil. `paw.harmony.compasses` is a [registry](extensions.md), so `:ext.unload` takes the source of an extension away. The articulations extension adds one. A source that learns something new, such as a sampler that loaded, sends the event `harmony.compass_changed` (`paw.emit`).

The table of a source can also have `silent`, a table with `true` for each key between the two that does not sound. `paw.harmony.start_key(part)` gives the key nearest to the middle that sounds, where step input starts in an empty clip.

### Theory

| Function | Result |
| --- | --- |
| `paw.harmony.parse_key("F# dorian")` | A key from its name. |
| `paw.harmony.key_name(key)` | The name of a key. |
| `paw.harmony.pc_name(pc, key)` | The name of a pitch class, spelled for the key. |
| `paw.harmony.in_key(key, pitch)` | True if the pitch is in the scale. |
| `paw.harmony.snap(key, pitch, dir)` | The nearest pitch in the scale. |
| `paw.harmony.degree(key, pitch)` | The scale degree of a pitch. |
| `paw.harmony.degree_pitch(key, degree)` | The pitch of a scale degree. |
| `paw.harmony.step(key, pitch, n)` | The pitch `n` scale degrees away. |
| `paw.harmony.scales`, `paw.harmony.scale_names()` | The scales. |
| `paw.harmony.tones(root, quality)` | The pitch classes of a chord. |
| `paw.harmony.parse_chord("F#m7b5/C")` | A chord from its name. |
| `paw.harmony.chord_name(chord, key)` | The name of a chord. |
| `paw.harmony.chord_roman(chord, key)` | The Roman numeral of a chord. |

### Voicings

`paw.harmony.voice.voice(tones, opts)` gives the pitches for a chord, where `tones` are pitch classes with the root first, as numbers (`{ 9, 1, 4 }`) or note names (`{ "A", "C#", "E" }`). A tone that is neither is an error that names it.

| Field of `opts` | Effect |
| --- | --- |
| `low`, `high` | The range of the pitches, as MIDI note numbers or note names (`"A3"`). |
| `style` | `"close"`, `"drop2"`, `"open"`, `"spread"`, or `"smooth"`, which is the style that moves least. |
| `prev`, `next` | The pitches of the chords before and after. The voicing moves least from `prev` and into `next`. |
| `bass` | Put the bass note lowest. |
| `count` | The number of voices. For more voices, the root doubles. For fewer, the fifth goes. |

### Ranges

`paw.harmony.range(part)` is the range of the music for the part, and it comes from the first of the following that applies.

1. `part.meta.range = { low, high }`, if it is set.
2. A range from words in the names of the part and its devices, for example bass (E1 to G3), guitar, strings, voices by part, woodwinds and brass. The ranges are those of MIDI LSP, made smaller to where the instrument sounds well.
3. C3 to C6.
