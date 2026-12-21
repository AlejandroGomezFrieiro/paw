# How to move a song between paw and other DAWs

You can move a song between paw and another DAW, in both directions, with
DAWproject files (`.dawproject`). Bitwig Studio, PreSonus Studio One and
Steinberg Cubase read and write them, and the `interop` extension reads and
writes them for paw. The [interop README](../../extensions/interop/README.md)
lists what comes across. For REAPER, see
[How to move a song between paw and REAPER](open-a-reaper-project.md).

## Load the extension

Type `:ext.load interop`. If you want it to load at each start, see
[How to load an extension](load-an-extension.md).

## Open a song from another DAW

1. In the other DAW, export the song as a DAWproject file, as the manual
   of that DAW explains.
2. In paw, type `:e song.dawproject`, with the path of the file. The
   parts and the clips appear in the arrange view, and paw puts the audio
   files in a folder beside the file, `song media`.
3. If the message counts things that paw leaves out, type `:copen` to list
   them, for example plugins that paw does not have. Press `q` to close the
   list.
4. To keep the song, save it as a project of paw: `:w song`.

To add the parts of the file to the open project, type
`:import song.dawproject`.

## Save a song for another DAW

1. Type `:w song.dawproject`. paw writes the song, the states of its
   plugins and its audio files into the one file.
2. The message counts what paw could not write, for example the built-in
   devices of paw. Type `:copen` to list it, and press `q` to close the list.
3. In the other DAW, open `song.dawproject`.

The file can be large, because it holds the audio. If you want the file to
refer to the audio files where they are, type
`:export song.dawproject embed=false`. Then keep the file and the audio
files on the same computer.

`:w song.dawproject` does not change the project file of paw, and the
project stays the folder `song`.
