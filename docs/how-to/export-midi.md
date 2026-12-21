# How to export MIDI for another program

You can write the notes of paw to a MIDI file for another program, such
as a notation program or a different DAW. The rules are in
[Export](../reference/export.md#midi-files) and
[MIDI](../reference/midi.md#midi-files).

## Export the whole song

Type `:export /home/ana/Music/song.mid`, and paw writes each MIDI part as
a part of the file, each on a channel of its own, with the drums on
channel 10. The file also gets the tempo map, the time signatures, the
key of the song, and the marks and the sections of the song as markers
(a mark of kind `cue` as a cue point). The message says how many notes
paw wrote, and the quickfix list names what the file leaves out.

## Export one clip

1. Put the cursor on the clip in the arrange view.
2. Type `:export clip /home/ana/Music/riff.mid`.

## Export some parts

1. Select the parts in visual mode, for example `Vj` for the current
   part and the next part.
2. Type `:`, and paw types the range of the selection, `'<,'>`. Then type
   `export /home/ana/Music/part.mid`.

## Export each part to a file of its own

Type `:export /home/ana/Music/{part}.mid each=part`, and paw writes
`Bass.mid`, `Lead.mid` and a file for each other part.

paw writes a standard MIDI file of format 1, without the audio clips and
the muted clips. If you want to send the sound, export it as
[How to export a song as WAV, FLAC or MP3](export-a-song.md) shows.

To bring a MIDI file into paw, see
[How to import audio and MIDI files](import-audio-and-midi-files.md).
