# About time stretch

<!-- tags: about-stretching -->

To stretch sound is to change its length without a change of pitch, or its
pitch without a change of length, and no single method is good for all
sound. The page explains which methods paw has and why. It also explains
why paw stretches a file one time and not while it plays. For the commands
and fields, see [Stretched and repeating clips](../reference/stretch.md).

## Two methods

paw has two methods, both written for paw in Rust
(`crates/paw-core/src/stretch.rs`):

- `tonal` is a phase vocoder with identity phase lock. It is good for held
  and melodic sound, at any ratio. A phase vocoder by itself smears an
  attack over its window of about 46 ms, and puts part of it early. So
  around each onset, for one window on each side, `tonal` doesn't stretch
  at all, and it starts its phases again from the file's. The sound
  around the onset takes up that part of the stretch. The attack then
  lands on its sample, complete, with no echo before it.

  A window of 46 ms can't keep apart two tones closer than about 130 Hz,
  and in a chord below middle C most tones are closer than that. So under
  about 500 Hz, `tonal` uses a second window of about 170 ms, which keeps
  apart tones about 32 Hz apart, and above 500 Hz it keeps the short
  window. A minor triad at 220 Hz then keeps each of its tones when you
  stretch it. The long window follows fast changes less well, so a
  vibrato under 500 Hz can come out up to a third deeper or a quarter
  shallower than it was. The long window would also hear an attack before
  its time, so for about a quarter of a second around each onset `tonal`
  uses only the short window, and the attack still lands on its sample.

  Before it stretches a file, `tonal` looks for held tones that are closer
  than its windows keep apart. If it finds tones above 500 Hz that are
  closer than about 130 Hz, it uses the long window up to about 1 kHz,
  or up to about 2 kHz when the tones are higher. If it finds tones below
  that limit that are closer than about 32 Hz, it doubles the long window
  to about 340 ms, which keeps apart tones 16 Hz apart. A file with no such tones
  stretches as it did before. `tonal` doesn't count two tones less than a
  semitone apart, because a vibrato makes such peaks from one tone, and a
  longer window would blur the vibrato. The harmonics of one note don't
  change the windows either, even when they're close, as in a bass note:
  they move together through the stretch as one note.
- `percussive` overlaps pieces of the file at their own speed (WSOLA). It
  puts each piece where it best continues the last piece, and it plays each
  onset one time, complete, at its position. It is good for drums and
  speech, where onsets are too close together for `tonal` to keep each one.

The default, `auto`, selects `percussive` for a sound with two or more
onsets each second, and for a sound that is mostly clicks or noise and has
no clear tone. It measures that with the spectral flatness, which is near
0 for a tone or a chord and near 1 for noise. Otherwise it selects `tonal`,
which also keeps the onsets that the sound has. Both methods keep the two
channels as one stereo image.

## Formants

A pitch shift is a stretch followed by a change of sample rate, and the
change of rate moves all frequencies, also the formants. Formants are the
peaks of the spectrum that tell which vowel a voice sings, so a voice that
is shifted far sounds smaller or larger.

When a clip keeps its formants, the vocoder finds the spectral envelope of
each frame from the cepstrum, liftered at 1.5 ms. It moves the envelope in
the opposite direction before the change of rate, and the change of rate
moves it back, so the harmonics move and the formants stay. Formant
correction needs the vocoder, so a clip that keeps its formants uses
`tonal` in all modes.

## Why paw stretches a file one time

A stretch while the sound plays costs CPU in each block on each play, and
its result can depend on where playback starts. paw stretches the file one
time on a thread of its own, and the engine plays the result like any
other file. A stretched clip therefore costs the same as any audio clip
when it plays, and a render is the same each time.

paw makes the result many times faster than real time, from the start of
the file, and the clip plays as far as the result is ready, so a long file
plays at once after a change. Before paw starts the result, the clip plays
a rough preview made of short pieces of the file at their own pitch, each
at the place where the stretch puts it. The preview is not exact, but you
hear the rhythm instead of silence.

paw keeps each result in the bake cache, by the bytes of its file and
its settings, for later runs and for other projects. With the result,
paw keeps what it was made from. So when a file changes after a save,
paw can tell that the old result is stale, and it does not play an old
version of the sound.

When you open a project, the clips whose result is kept play it at once.
paw makes no new result until your first edit, so you can open a project
to listen or to look without a wait for the whole project to bake. The
clips that the song plays still get their result at once, and so do the
clips that a render needs. The other clips play their preview until then,
and `:bakes` lists what waits
([Bakes](../reference/bakes.md)).

## Warp markers

A uniform stretch cannot correct a part that is not in time, so paw has
warp markers. A warp marker pins a moment of the file to a beat, and each
part between two markers stretches by its own amount. A move of a marker
changes only its two neighbors. paw saves the markers as moments of the
file with no stretch, so they stay on the sound when you trim, slip or
stretch the clip.
