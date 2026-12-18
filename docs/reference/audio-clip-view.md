# The audio clip view

<!-- tags: audioclip audio-clip-view -->

The audio clip view shows the sound of one audio clip close up, so you can put the cursor on a hit, split there, fade to it and change the gain of the clip. It's the editor of audio clips, as the piano roll is the editor of MIDI clips.

## Open the view

`Enter` on an audio clip in the arrange view opens the clip in the audio clip view, in the same window. `zw` goes back up to the arrange view, and `zW` goes up to the song. `]z` and `[z` open the next and the previous clip of the lane. `:e audioclip://loop` opens the clip named `loop` in the window.

The view and the arrange view share one time cursor. The cursor of the view is a point in time on the part of the clip, so the arrange view shows the cursor where you left it in the audio clip view. When the point moves onto another audio clip of the same part (after a split, for example), the view shows that clip.

## What the view shows

From the top, the view has these rows:

| Row | What it shows |
| --- | --- |
| Title | The path of the clip, then the place of the point and the grid. While `i` holds the clip, it shows `GRAB` and what the hand holds. |
| Ruler | The bars and beats of the song over the clip. |
| `fade` | The gain of the fades along the clip. The band rises over the fade in, stays at the top, and falls over the fade out. |
| `hits` | The band of the slices of the sound. A mark shows where each slice starts, dim for a quiet slice. See [Slices](#slices). |
| The waveform | The sound of the clip. |
| The line of facts | The peak and the RMS level in the column of the point, the gain of the clip, its fades, and the zoom of the amplitude. |

A window lower than 14 rows leaves out the `fade` and `hits` bands. A window narrower than 40 columns leaves out the scale of levels on the left.

The waveform has a line at zero across the middle. Each column draws the highest sample of its stretch of time above the line and the lowest sample below it, on a linear scale, so a hit is as tall as it is loud. The cursor is a block from the point to the next line of the grid, with a bright left edge at the point. The scale on the left gives the level in decibels at the top and the bottom rows and at the quarters.

`z+` makes the wave twice as tall, up to 64 times, so that quiet sound shows. A peak that no longer fits shows in amber on the top or the bottom row, and the line of facts says `(cut)`. `z=` gives back the true height.

With `paw.opt.waveform` set to `"level"`, each column draws the level of its sound in decibels up from the bottom, from -48 dB to full scale. See [the options](options.md).

## Keys

| Keys | Effect |
| --- | --- |
| `h` `l` | One line of the grid back or on, inside the clip. A count moves more lines. The grid is the grid of the arrange view at the zoom of the window, down to 1/4096 of a beat. |
| `w` `b` | The start of the next slice, or of the slice before. A count moves over more slices. See [Slices](#slices). |
| `e` | The end of the next slice: where its sound ends. |
| `^` | The start of the first slice: the first sound of the clip. |
| `0` `$` | The start of the clip, and the last line of the grid in the clip, whose block ends at the end of the clip. |
| `zi` `zo` | Zoom the time in and out about the point. |
| `z+` `z-` `z=` | Make the wave twice as tall, half as tall, or its true height. |
| `+` `-` `<C-a>` `<C-x>` | Raise or lower the gain of the clip by 1 dB, or by the count: `3+` raises it 3 dB. |
| `v` | Start visual mode at the point. The motions then grow a range of time from there to the block of the cursor, and `v` or `Esc` ends it. |
| `S` | Split the clip at the point. |
| `<localleader>fi` `<localleader>fo` | Fade in from the start of the clip to the point, or fade out from the point to its end. |
| `i` | Hold the clip at the point. See [The hand](#the-hand). |
| `zw` `zW` | Go up to the arrange view, or to the song. |
| `]z` `[z` | Open the next or the previous clip of the lane. |

Each edit is one undo step, and `u` undoes it. In visual mode, `+` `-` `<C-a>` `<C-x>` change the gain of the range alone: the clip splits at each edge of the range, and the piece between them gets the new gain, in one undo step.

## Slices

A slice is one hit or one note of the sound. paw finds the slices from the onsets of the file of the clip: the places where a new hit or note starts. A slice starts where the sound of its onset starts to rise, or where sound starts after a silence. It ends at the next slice, or where a silence starts. A silence is at least 30 ms of sound 45 dB or more under the loudest part of the file. A slice 24 dB or more under the loudest part is quiet, and its mark is dim.

paw measures the onsets of a file one time, in the background, when the view first shows a clip of it. Until the measure ends, the `hits` band is empty and `w` `b` `e` `^` say that the slices are being measured. The slices are the same in each clip of the file. A looped clip has no slices.

The slices use the onsets that the sensitivity 0.5 keeps, as `:clip.warp onsets` does. Scripts get the slices of a clip with `paw.api.clip_slices`.

## The hand

`i` holds the clip at the point. While the hand holds it, each motion moves the held thing with the point, and the waveform also shows, dim, the sound of the file that is outside the clip.

| Keys | Effect |
| --- | --- |
| `h` `l` | Move what the hand holds by lines of the grid. |
| `w` `b` `e` `^` | Move what the hand holds to a slice. |
| `0` `$` | Hold the start or the end of the clip. A motion then trims the clip at that edge. An edge stops at one line of length and at the end of the sound of the file. |
| `s` | Hold the sound: a motion slips the sound inside the clip, and the clip stays where it is. |
| `<Esc>` | Let go. All the moves of the hand are one undo step, and the message says what changed. |
| `<C-u>` | Put back what the hand moved. The hand still holds it. |
