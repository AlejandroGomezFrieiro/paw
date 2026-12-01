# How to compress a part in parallel

The steps below show how to keep the dry sound of a part and add a heavily
compressed copy of it, for example on drums. It assumes that the part has an
instrument or an effect, and that you know the keys of
[The devices view](../reference/devices-view.md).

1. Put the cursor on the part and press `<Space>dd`, then `Ctrl-w k` to go up
   to the devices view.
2. Type `a`, type `compressor` and press `Enter`. The compressor goes after
   the node under the cursor.
3. Press `l` to put the cursor on the compressor.
4. Type `gsin`, then `l`. `gs` wraps the node that `in` names in a split, and `l`
   is the letter of a layer split. The compressor is now in the first branch
   of a layer, and the second branch is empty, so it passes the dry sound.
5. Press `zo` and then `l` to put the cursor on the first branch, and type `12-`
   to lower the compressed branch by 12 dB. Press `+` to raise it again.
6. Press `l` to go to the compressor and `Enter` to go to the inspector. Press
   `jj` to go to the threshold, type `c`, press `Ctrl-u`, type `-35` and press `Enter`. Press `j`,
   type `c`, press `Ctrl-u`, type `10` and press `Enter` to set the ratio.
7. Play the part. Press `\s` on a branch to hear it alone, and press `\s` again
   to hear both.

If the compressed branch sounds thin, put an EQ or a saturation after the
compressor in the same branch, with `a`. The branch then keeps them together,
and the dry branch stays clean.

If you want a parallel mix in one device, the compressor has a `mix` value
below 100 %, and the preset `Drums: parallel smash` sets it. Use the layer
when the compressed copy needs devices of its own.

Each step is one undo step, so `u` takes back the last one. To keep the layer
for other parts, see
[How to save a rack and share it between parts](save-a-rack-and-share-it-between-parts.md).
The rack `Parallel crush` of paw is this layer with an EQ and a saturation.
