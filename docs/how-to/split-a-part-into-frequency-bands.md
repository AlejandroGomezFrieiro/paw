# How to split a part into frequency bands

The steps below show how to treat the lows, the middle range and the highs of a part
with different devices, for example a bass that gets saturation in the middle
range only. It assumes that you know the keys of
[The devices view](../reference/devices-view.md).

1. Put the cursor on the part and press `<Space>dd`, then `Ctrl-w k`.
2. Type `a`, type `saturation` and press `Enter`, then press `l` to put the
   cursor on it.
3. Type `gsin3b`. `gs` wraps the node that `in` names, the `3` asks for three
   branches, and `b` is the letter of a band split. The saturation is in the
   first branch, which is the low band.
4. Type `:xover 120 2k` and press `Enter`. The crossovers are now 120 Hz and
   2 kHz, so the branches are the lows below 120 Hz, the middle range and the highs.
5. Press `zo`, then `l` two times to put the cursor on the saturation, and
   press `Alt-j` to move it to the branch below, which is the mid band.
6. Press `\s` on a branch to hear that band alone, and press `\s` again to
   hear all of them. Press `\S` to let the solo follow the cursor from branch
   to branch.

To lower a band, put the cursor on its branch and use `-` and `+`, which
change the gain of a branch. To mute a band, press `gcc` on its branch.

`u` takes back each step, one at a time. To remove the band split and keep a branch, type
`:unwrap`.

To make the bands with one command, select the nodes and type
`:wrap band 120 2k`.
