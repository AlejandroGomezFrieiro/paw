# How to write automation with the faders

You can record the moves of a fader or a parameter while the song plays.
Each mode is described in [Automation](../reference/automation.md).

1. Select the part and type `:automation touch`. The fader then writes
   only while you move it, and for 2 seconds after its last move
   (`paw.opt.touch_ride`), so that `+` and `-` typed one after the other
   write one pass.
2. Play the song, and move the fader, the pan, or a parameter. You can use
   the keyboard, the graphical window, a MIDI controller, or the editor of
   a plugin. The header shows `T` in red while the part writes.
3. Let go of the control, and the lane controls it again. The message
   says what the pass wrote, for example `touch pass on Bass: volume,
   12.1.00 to 20.3.00, 14 points`.
4. Stop the song, and type `:automation read` so that later moves write
   nothing.

If you want a control to keep its new value until the song stops, use
`:automation latch`. When the song stops, the control gets back the value
that it had before the pass, and the lane holds what you wrote. The mixer
shows the value of the lane at the playhead, with `A` after it.

To write on all parts, type `:lane.write`, and each part that is in
`read` mode then latches. Type `:lane.write` again to stop.

To undo a sweep, press `u` one time, because one sweep is one undo step.
