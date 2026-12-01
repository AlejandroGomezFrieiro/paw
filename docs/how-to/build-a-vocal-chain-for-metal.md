# How to build a vocal chain for screamed vocals

The steps below show how to put the rack `Scream vocal` on a vocal part. It
assumes that the part holds the vocal, as audio or from a plugin. Of the three
metal chains in these guides, the vocal comes third, because screamed vocals have
sharp highs, a loud and uneven level and little body, and the rack answers each of
them in turn.

1. Put the cursor on the vocal part and press `<Space>dd`, then `Ctrl-w k`.
   Press `$` to put the cursor on the last device.
2. Press `a`, type `scream vocal` and read the preview. It lists 9 devices and no
   keys.
3. Press `Enter`. The rack goes after the node under the cursor.
4. Press `l` until the cursor is on the rack, then `zR` to open it. The rack holds
   a high-pass at 100 Hz, a band split at 6 kHz that compresses the highs to
   remove the sharp edge, a rack `Level` with two compressors in series, a boost
   of the presence, a layer that adds a copy with hard clip distortion, and a
   softer band split at 7 kHz at the end.
5. Play the part. Press `\b` to hear the part without the rack, and press `\b` again
   to hear it with the rack.

To make the dirt more or less present, put the cursor on the branch `Dirt` and
press `-` or `+`. To lower the drive of the distortion, press `Enter` on its device and change `Drive`
in the inspector.

`u` takes back the rack in one step. The other metal chains are in
[How to build a guitar bus for metal](build-a-guitar-bus-for-metal.md) and
[How to build a drum bus for metal](build-a-drum-bus-for-metal.md).
