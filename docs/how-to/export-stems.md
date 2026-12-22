# How to export stems

You can export the parts of a song to separate files, called stems. Each
word is in [Export](../reference/export.md#stems).

## One file for each group

1. Put the parts of each stem into a group (`<Space>tg` on the selected parts).
2. Type `:export stems`, or press `<Space>es`. paw shows the plan, with
   each file and the parts that it holds.
3. Press `y` or `Enter` to export. The files go into the folder
   `renders/stems` of the project, for example `song/renders/stems`.

Each file has all the sound that its group goes through, but not the
devices of the master, so a compressor or a limiter on the master does not
make each file louder than its share of the mix. A mastering engineer adds
those again.

To use a different folder, type `:export stems out/`. To export FLAC, add
`format=flac`. To export through the devices of the master, add
`tap=master`.

## A file for each return

A return is a part that other parts send to, such as a reverb or a delay,
with no clips of its own. To get a file for each return, add
`returns=own`, as in `:export stems returns=own`. The file of a return
holds the return alone. The files of the groups are then dry, without the
returns, so the files still add up to the mix.

## Bring the stems to one level

To export the stems at a peak level or a loudness, add `normalize=` or
`loudness=`, for example `:export stems normalize=-1`. paw first renders
the mix and measures it. Then it gives each stem the gain that brings the
mix to that level, so the stems still add up to the mix. The plan says so
in a note.

## One file for each part

1. Type `:export parts`, or press `<Space>et`.
2. Press `y` or `Enter`.

Each file has the part with its devices, fader and pan, but not its
groups or the master.

## One group

Type `:t/Strings/export`, and paw writes `renders/Strings.wav` in the
folder of the project.

A compressor or a limiter on a shared bus hears each stem alone, so the
stems then do not add up exactly to the mix. The plan says when this
happens.

A plugin can play at random, as some synths do with the start of each
note. Then two renders differ a little, and the stems add up to the mix
only nearly. The plan names the plugins that play in its files. The built-in
devices play the same in each render.
