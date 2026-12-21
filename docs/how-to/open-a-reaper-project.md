# How to move a song between paw and REAPER

You can move a song between REAPER and paw, in both directions, with the
`interop` extension, which reads and writes REAPER projects (`.rpp`
files). The [interop README](../../extensions/interop/README.md) lists
what comes across. For Bitwig Studio, Studio One and Cubase, see
[How to move a song between paw and other DAWs](move-a-song-to-another-daw.md).

## Load the extension

Type `:ext.load interop`. If you want it to load at each start, see
[How to load an extension](load-an-extension.md).

## Open a REAPER project

1. Type `:e song.rpp`, with the path of the REAPER project. The parts
   and the clips appear in the arrange view.
2. If the message counts things that paw leaves out, type `:copen` to list
   them, for example plugins that paw does not have. Press `q` to close the
   list.
3. To keep the project, save it as a project of paw: `:w song`.

If the MIDI parts are silent because their instrument stayed in REAPER,
type `:e song.rpp instrument=synth`, and paw gives each of the silent
parts a `synth`.

To add the parts of a REAPER project to the open project, type
`:import song.rpp`.

## Save a project for REAPER

1. Type `:w song.rpp`, and paw writes the project as a REAPER project.
2. The message counts what paw could not write, for example the built-in
   devices of paw. Type `:copen` to list it, and press `q` to close the list.
3. Open `song.rpp` in REAPER. The parts, folders, colors, clips, notes,
   controllers, automation, marks and regions are there, as REAPER's
   markers and regions.

`:w song.rpp` does not change the project file of paw, and the project
stays the folder `song`.

## Work in both programs

You can move the same song from paw to REAPER and back many times, and
each time, paw reads what REAPER saved. Plugins that paw cannot use stay in
the song as placeholders. When you save for REAPER again, they return to
their places with their settings.
