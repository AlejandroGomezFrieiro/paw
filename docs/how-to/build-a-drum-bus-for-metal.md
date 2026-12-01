# How to build a drum bus for metal

The steps below show how to put the rack `Drum bus smash` on the drums. It assumes
that the drums are one part, for example the built-in `drums` device or a plugin
with its outputs on one pair. Of the three metal chains in these guides, the
drums come second, because fast double bass and blast beats need a bus that
stays tight, and parallel compression gives them weight without losing the
attack of the hits.

1. Put the cursor on the drum part and press `<Space>dd`, then `Ctrl-w k`.
   Press `$` to put the cursor on the last device.
2. Press `a`, type `drum bus smash` and read the preview. It lists 9 devices
   and no keys, so no window asks for parts.
3. Press `Enter`. The rack goes after the instrument.
4. Press `l` until the cursor is on the rack, then `zR` to open it. The rack holds
   a high-pass at 30 Hz and a cut of the boxy 400 Hz, a layer with a copy at -9 dB
   that is compressed hard and given more lows and highs, a slow compressor
   for glue, a band split at 150 Hz with a fast limit on each band, a tilt, and a
   meter.
5. Play the part. Press `\b` to hear the instrument alone, and press `\b` again
   to hear the whole bus.

To make the hard copy louder or quieter, put the cursor on its branch and press `+` or
`-`.

`u` takes back the rack in one step. The rack has checks, and `paw chain test` runs
them. For the other chains, see
[How to build a guitar bus for metal](build-a-guitar-bus-for-metal.md).
