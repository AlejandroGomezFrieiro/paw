# How to build a guitar bus for metal

The steps below show how to put the rack `Metal guitar bus` on a rhythm guitar
part. It assumes that the song has a part that plays the kick and a part for the
vocal, and that the guitar part has its amp or its instrument. Of the three metal
chains in these guides, the guitars come first, because a wall of rhythm
guitars is the part of a metal mix where the lows, the middle range and the fizz fight
most, and one rack answers all three.

1. Put the cursor on the guitar part and press `<Space>dd`, then `Ctrl-w k`.
   Press `$` to put the cursor on the last device, which is the amp.
2. Press `a`, type `metal guitar` and read the preview at the right. It lists 14
   devices, and it says that the rack has two keys, Kick and Vocal.
3. Press `Enter`. A window shows the part that paw chose for each key. Press
   `Enter` again if Kick and Vocal are the parts that you mean, or press `Tab`
   and `Ctrl-n` to choose other parts.
4. Press `l` until the cursor is on the rack, then `zR` to open everything.
   The rack holds, in this order, a high and low cut, a band split that tames the
   lows (keyed by the kick), the low middle range and the fizz, a layer that adds a hard
   compressed and saturated copy, a mid/side split that widens the sides, and a
   rack `Glue` that lowers the middle of the guitars while the vocal sings.
5. Play the song. Press `\b` to hear the amp alone, and press `\b` again to hear
   the whole chain. Play each version for a few seconds, because paw matches the
   level of the two with the last 3 seconds that played.

To change a value, put the cursor on a device, press `Enter` and use the keys of
the inspector. To make the crushed copy quieter, put the cursor on its branch
and press `-`. To use the rack on a second guitar so that one change reaches both,
press `Ctrl-l` in the picker of step 2, or see
[How to save a rack and share it between parts](save-a-rack-and-share-it-between-parts.md).

If a key stays empty, the device listens to nothing, and a message says which key
to set with `gS`. `u` takes back the rack in one step. The checks of the rack run
with `paw chain test`.
