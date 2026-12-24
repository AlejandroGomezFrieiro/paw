# Automation

<!-- tags: automation automation-modes lane-write -->

Automation lanes move a fader, a pan, the mute of a part, a parameter or a send while the song plays. The automation modes write lanes when you move a control, and they are the subject of the next sections. The keys that draw and edit lanes are in [Keys, by idea](keys.md), and the steps are in [How to write automation with the faders](../how-to/write-automation-with-the-faders.md).

## Automation modes

Each part has an automation mode: `part.automation`.

| Mode | While the song plays |
| --- | --- |
| `read` | Default. The lanes play. A move of a control writes nothing. |
| `touch` | A control writes while you hold or move it. When you release it, the lane controls it again, and the written part joins the lane. |
| `latch` | A control writes from its first move until the song stops. |
| `write` | Each lane of the part is written from where the song starts to play, with or without a move. |
| `off` | The lanes stay but do not play. The fader, the pan and the parameters stay where you set them. |

| Keys, command | Effect |
| --- | --- |
| `:automation touch` | Set the mode of the part. |
| `:automation read all` | Set the mode of every part. |
| `:t2,t3 automation off` | Set the mode of the parts of a [range](ex.md#ranges-of-parts). |
| `:automation`, `<Space>am` | The next mode. |
| `:lane.write`, `<Space>aw` | Write on, for the full song. Again: off. `:lane.write off`: off. |
| `<Space>al` | Select what to automate, and show its lane. The list has the volume, the pan and the mute of the part, the level and the mute of each send (`Send to Bus › level`), and the parameters and states of its devices. |

A range of `:automation` names parts, or is the selection `'<,'>`. The command refuses a typed range of time, such as `:5,8 automation off`, because a mode is for the whole song.

In the graphical window, the `A` flag on the part header shows the mode.
In the mixer, a volume that a lane drives shows the value of the lane at the playhead, with `A` after it, and `K` and the title bar show it too. The pan shows the value of its lane.

In `read` mode, a move of a fader or a pan that has a lane sets the value of the part, but the lane sets what you hear. The message says so, for example `Bass volume -3.0 dB, but its lane sets the level: :t2 automation off`. The command turns automation off for the parts that the message is about. It has no range when the cursor is on the one part, and the message gives no command when no range names those parts and no others.

## Rules

- A control is a fader, a pan, the mute of a part, the level of a send or a parameter, and a move can come from the keyboard, a frontend, a MIDI controller or the editor of a plugin. In the mixer, `+` and `-` on a send row move the level of the send.
- paw writes into the lane at the playhead, over what the lane had there, and it makes a lane if there is none.
- In the graphical window, a control is held while the pointer holds it (`paw.api.automation_hold`). Any other control rides: it counts as held while changes come, until none came for `paw.opt.touch_ride` seconds (2 by default). So `+` and `-` typed a second apart write one pass, with the steps of the keys.
- In a [subproject](subprojects.md), paw writes on the beats of the subproject that play at the playhead, through the block that plays when the pass starts. If no block plays then, the pass writes in the next block, from the moment that this block starts. If no block comes before the pass ends, paw writes nothing, and a message says so. The message also tells when the block has ended. A move after the end of the block changes nothing in the block, which keeps the last value from before its end.
- While `:lane.write` is on, each part that does not write in its own mode latches.
- When the song stops, paw writes each control that is held up to the stop, so a move that you make just before the stop, or that waits with the stop key while paw is busy, is in the lane. In `touch` mode the control is released there.
- A pass of a control ends when its ride ends in `touch` mode, or when the song stops. Then the control gets back the value that it had before the pass, and the lane holds what the pass wrote. The message says what the pass wrote: `touch pass on Bass: volume, 12.1.00 to 20.3.00, 14 points`.
- The writes of one pass of the song, from play to stop, are one undo step, with the writes of the stop and the value that the control gets back. The step is named after the pass, for example `touch pass on Bass: volume`. A command that you run during the pass is a step of its own.
- The part header in the terminal shows `T`, `L` or `W` in red while a
  part writes, and `-` when its automation is off.

## State lanes

A state lane gives a device one of a few states at each point. The device keeps the state up to the next point, and before the first point the first state holds. A state lane has no curve between two points. [About state lanes](../explanation/about-state-lanes.md) explains why some changes land on the frame of the point and some after it.

Each state has a `name` and one or more of the fields below.

| Field | Value | Where the change lands |
| --- | --- | --- |
| `params` | parameter values by key | on the frame of the point |
| `program`, `bank` | a program change (0 to 127) and its bank (0 to 16383), for this device only | on the frame of the point |
| `call` | `{ method, data }`: a request, as `paw.api.device_call` makes it. An LV2 `property.set` becomes a message on the audio thread | on the frame of the point. As the song plays, a file that the plugin loads in the background plays some milliseconds later |
| `state` | the whole saved state of the plugin, in base64 | in a rendered file, on the frame of the point. As the song plays, when the main loop sees the playhead after the point |

| Keys, command | Effect |
| --- | --- |
| `<Space>al`, then `state` | Make the state lane of a device of the part, and show its row. |
| `\s` on the lane's row, `:lane.state [name]` | Keep the device's state now (its saved state and its parameters) as a state of the lane, and give it from the cursor. The default name is the name of the device's preset, or the next free letter. |
| `c` on the lane's row | Choose the state of the point under the cursor, or of a new point there, from a list. |
| `+` `-` | Give the point under the cursor the next or the previous state. |
| `A`, `x`, `w`, `b` | Add a point with the state at the cursor, remove a point, and go to the next or the previous point, as on each lane. |

The row shows the name of each point's state, up to the next point.

### Rules

- A device has at most one state lane.
- A rendered file waits for a plugin to be ready at its start and after each saved state. It waits until no thread of the plugin's helper process runs, apart from the thread that plays its blocks, and no attachment answers `paw.busy` with `1`, at three looks in a row, about 50 ms. Each plugin is ready on its own, so two plugins that work in turns don't hold the render. It waits at most `settle` seconds (default 5, a field of the render and the word `settle=` of `:export`), then goes on with a warning that names the plugin and says to export again with a longer `settle=`. A plugin in paw's own process gives no sign, and the render does not wait for it.
- A render gives each lane's state at its start before the first frame. With plugins, it then plays half a second of silence with the song stopped, so that a plugin can finish a fade to a new model.
- While a state lane drives a device, the project keeps the device's own state and does not read the lane's state back. When the lane stops or goes, the device gets its own state and parameters again.
- An instrument can stop its notes when it gets a saved state, so put the point a little before the notes that need the new state.
- The `plugstate` extension makes states from models, presets, scenes and snapshots, and `:plugstate.at` in its [README](../../extensions/plugstate/README.md) describes it.

### Lua

| Function | Effect |
| --- | --- |
| `device:automate_state()` | The state lane of the device, made if there is none. |
| `device:state_lane()` | The state lane of the device, or nil. |
| `device:capture(name)` | The state of the device now, as a lane takes it. |
| `lane:add_state(state)` | Add a state, or replace the state with its name. Returns its index, from 0. |
| `lane:set_state(beat, name)` | A point that gives the state from `beat` on. |
| `lane:states()` | The states of the lane. |
| `paw.api.lane_add(part, { target = "state", device = id, states = {...} })` | Make a state lane. |

## Mute lanes

A mute lane mutes the part from each point with the value 1, and lets it play from each point with the value 0. Each point holds up to the next point, as a point of a state lane does, so the lane has no curve between two points. The lane of the mute of a send works the same way.

- The part fades out or in over 5 ms from the frame of the point, so a mute does not click.
- While the song plays, a mute lane that is on decides the mute of the part, and `M` has no effect until the song stops or the lane is off. The lanes of the fader and the pan work the same way.
- A send from before the fader is muted with the part.

## What a lane moves

An automation lane is a lane of the kind `curve`, and a state lane is a lane of the kind `state`. A lane keeps its points, and a wire from the lane to a parameter of a node of its part says what the points move. The project file keeps the wire in `devices.chain` (see [Project files](project-files.md#the-project-folder)), and `paw.api.lane_get` gives it as `to`.

| `target` | The wire goes to | Values |
| --- | --- | --- |
| `volume` | `gain` of the head of the part. The head has the id of the part. | -120 to 24 dB |
| `pan` | `pan` of the head | -1 to 1 |
| `mute` | `mute` of the head | 0 and 1, held to the next point |
| `param` | a parameter of a device of the part | the range of the parameter |
| `state` | the state of a device of the part | the number of a state, from 0 |
| `macro` | `value` of a macro of the chain of the part | 0 to 1 |
| `send` | `level` or `mute` of a send node of the part | -120 to 24 dB, or 0 and 1 for the mute, held to the next point |

| Function | Effect |
| --- | --- |
| `paw.api.lane_add(part, { target = "send", node = id, param = "mute" })` | Make a lane that moves the level (the default) or the mute of a send node. |
| `paw.api.lane_add(part, { target = "mute" })` | Make a lane that mutes the part. |
| `paw.api.lane_add(part, { to = { node = id, param = key } })` | Make a lane by the end of its wire. |

## Undo of a control move

A fader that you drag in the graphical window, or a knob on a controller, sets its value many times each second. paw makes the moves of one control that come less than one second apart into one undo step, so one undo removes the full sweep. Each command and each key is one step.
