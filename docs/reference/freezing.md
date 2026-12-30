# Frozen parts

<!-- tags: freezing frozen freeze -->

A frozen part plays a rendered file instead of its clips and devices. The devices rest, so a heavy instrument costs nothing while it is frozen. A block of a subproject can be frozen too. The file is a clip on a lane of the part named `Freeze`, so the freeze is a render with replace: the part keeps its clips and devices, and the clip of the file plays in place of them. The modules are `paw.freeze` and `paw.freeze_block`, and the steps are in [How to freeze a heavy part](../how-to/freeze-a-heavy-part.md).

## Commands

| Command | Effect |
| --- | --- |
| `:freeze` | Freeze the part at the cursor, or a group with all its parts. |
| `:freeze Strings` | Freeze a part or a group by name. |
| `:t2,t4freeze` | Freeze a range of parts. |
| `:freeze tail=4` | Render 4 seconds after the end (default: 2). |
| `:unfreeze` | Play the clips and devices again. On a part inside a frozen group, unfreeze the group. On a part whose freeze still renders, stop that render. |
| `<Space>tf`, `<Space>tF` | `:freeze` and `:unfreeze` of the part at the cursor, or of the selected parts in visual mode. |

## Rules

- `:freeze` renders in the background and returns at once. The part plays live while the file renders, and you can keep working. When the file is ready, the part plays it. `:freeze` says `freezing Keys: it plays live until the file is ready`, and the swap says `frozen: Keys`. `:bakes` lists a render that runs.
- The swap is one undo step, named `freeze Keys`. `u` plays the part live again, and `:unfreeze` does the same as a new step.
- The freeze is taken before the fader. The fader, pan, mute and sends stay live, so you can continue to mix a frozen part. To render the fader too, use `:bounce` (see [Bounce](export.md#bounce)).
- The parts inside a frozen group are held, which means they are silent with their devices at rest, because the file of the group holds their sound. A send from one of them to a part outside the group is not heard while the group is frozen.
- The arrange view marks the header of a frozen part `F`, and each held part `f`.
- The clip of the file is on a lane of the part named `Freeze`, or `Freeze 2` when the part has a lane named `Freeze` already. paw finds the lane by its clip, not by its name. The take of the clip records how it was made: the producer `freeze`, the devices that it holds, the instrument, and the key of what the file was made from. The project saves it like any clip. Mute the lane, and the part plays live again without an undo.
- `K` on a frozen part says if the file is up to date, or stale with the reason, for example `frozen, stale: Drums changed since: devices`. On a part inside a frozen group, it says `held in Strings, which is frozen` and the same state.
- The reason names each piece that changed since the freeze. The pieces are `clips`, `devices`, `automation`, `mix` (the fader, pan, mute and output of a part inside a frozen group) and `tempo`. The fader, pan and mute of the frozen part itself are not a part, because they stay live. The lane strips of a frozen part are in `mix`, because a lane strip plays before the freeze.
- An undo that puts a part back as it was makes the file up to date again. The key holds the parameters and the saved state of each plugin and the version of the plugin, so a change inside the window of a plugin, or an update of the plugin, makes the file stale. It also holds the edits of each audio clip.
- The file goes to the `media` folder of the project, and the project names it relative to itself, in the same way as recordings. paw also keeps a copy in its bake cache under the key, so a freeze of the same content again, after an undo for example, is ready at once.
- Nothing renders a freeze again by itself. A project that opens plays the files that it has, also stale ones, and starts no render.
- A freeze does not change the clips, notes and devices. If you edit them on a frozen part so that the file is stale, paw asks one time if it must unfreeze the part: `Keys is frozen: unfreeze it to hear this edit? y unfreezes, n keeps it`. One key answers. Another key closes the question and does its own work, and the message says that `:unfreeze Keys` unfreezes it later. paw keeps the edit in each case, and you hear it when the part is not frozen. A change that leaves the file up to date, such as a new name of a clip, asks nothing. Only your own edit asks: a key, the mouse, and a note that step input enters from a key of your MIDI controller. When paw, an extension, a plugin or another program through the socket changes the part, for example a plugin that gives back a new state, paw asks nothing and gives one message, such as `Str Pad is frozen: a change of its plugin plays after :unfreeze Str Pad`.
- A copy of the clips of a frozen part (`yit`, then `P` on another part) holds the clips only. The clip of the file stays on the frozen part, so the other part does not get the freeze or its lane.
- A render of the song plays the frozen file, and it sounds as before the freeze. The suite compares them sample by sample.
- A change of tempo does not render the file again, so `K` says the file is stale. `:freeze` on a stale part renders it again. On a part that is up to date, it says so and renders nothing.
- The vocal freeze of `extensions/utau` is a different function, because it waits for the voice synthesis.

## Frozen parts inside a subproject

`:freeze` works on a part inside a subproject, with the window in the subproject and the cursor on the part. The rules above apply, with these additions.

- The file starts with the song and holds the part at each place where a block plays it. Each place has the tempo, the meter and the offset of its block, and the part of the subproject that the block plays. The sound that rings on after a block is in the file too.
- The file plays only while the blocks play the part where they did when the file was made. If you move, cut, mute, add or remove such a block, or if you change the tempo there, the freeze rests and the part plays live. paw says so one time, for example `Bass plays live: its place in the song changed since its freeze (blocks). :freeze renders it again`. An undo that puts the blocks back makes the file play again.
- `K` on a part whose freeze rests says `live:` and the reason. The piece `blocks` in the reason means the blocks that play the part. `:unfreeze` removes a freeze that rests, also when no block plays the part.
- When several freezes begin to rest at one time, paw names at most three parts, each with its subproject, and the count of the others.
- A file from an older paw has no places, and it can be silent. The part plays live, and paw says so when the project opens. `:freeze` renders the file again. The same is true for a frozen part of a project that you add as a subproject.
- A block that is frozen holds the sound of the parts in it. A frozen part does not play its file there.
- The clip of the file is at the first place of the part, with the sound that plays there.
- The file has the sound of the time when it was made. A send that you add later from another part to a frozen part is not heard, and `K` still says `frozen, up to date`, because the sends of other parts are not in the key. The same is true for a send from a part inside a frozen group to a part outside it. `:unfreeze` plays the part live with the send.
- A change of only the meter, or a change of tempo at the end of a block, does not make a freeze rest. `K` says that the file is stale, and the file plays. An echo that follows the tempo, or a device that follows the bars, keeps its old sound until you type `:freeze`.
- paw refuses a freeze that would lose sound, says why, and the part plays live. The table gives the cases. For the block of the subproject, use a block that plays all of it. If the subproject has a stem row for each part, type `:nest.outputs master` on its row in the song first, because a frozen stem block does not have the side-chains and sends between the parts. The command removes the stem rows with their faders and devices, so the mix of the rows goes away. `u` brings them back.

| Case | What to do |
| --- | --- |
| No block plays the part. | Put a block of the subproject in the song, or unmute one. |
| Each block that plays the part is frozen. | Unfreeze a block first. |
| Another part sends to the part, or to a part inside the group. | Freeze the block of the subproject. |
| A part inside the group sends to a part outside it. | Freeze the block of the subproject. |
| The part, or a part inside the group, plays a block that is not frozen. | Freeze the block of the subproject, or first freeze the block that the part plays. |
| A device of the part listens to another part as its side-chain. | Freeze the block of the subproject. |
| A device plays a further output from the part into another part, or from another part into it. | Freeze the block of the subproject. |
| The part has no devices and plays through the devices of a stem row. | Freeze the row. |

## Frozen blocks of subprojects

`:freeze` and `:unfreeze` with the cursor on a block of a subproject freeze the block, and not the part. See [Subprojects](subprojects.md#freeze-a-block) for the commands.

- The file holds what the block plays into its return row: the parts of the subproject and its master, with their devices and faders, and the subprojects inside it. The devices, fader, lanes and sends of the return row stay live.
- The return row plays the file in place of the block. While no block of the subproject plays it live, its parts are held, so its devices rest.
- A block inside another subproject can be frozen too. The file is rendered where a block of the song places it, in the time of that place. With the window inside the subproject, the place is the one of the blocks that the window went in through. Otherwise it is the first block of each subproject on the way. The other places of the subproject play the same file.
- While a frozen block makes its subproject rest, the subprojects inside it rest too, unless a live block plays them somewhere else. When you unfreeze the block, they play again.
- A stem block with devices or a fader of its own on its part freezes to a file of its own, so each stem row has one file. A stem block whose part has no devices, no lanes, and its fader and pan at the middle plays its notes through the devices of its row, so the sound is made on the row and not in the subproject. `:freeze` refuses such a block with a message that names the row, for example `freeze Pad instead`. Freeze the row as a part.
- The file goes to the `media` folder of the project, and its name comes from the key of what it was made from. Two blocks that play the same part of a subproject at places with the same tempo have the same key, so they share one file.
- The clip of the file is on the lane `Freeze` of the row, at the place of the block, and as long as the file with its tail. Its take records the block that it replaces and the blocks that the file was rendered through, from the song down to the block. The freeze is one undo step, and the project saves it.
- The key has the same pieces as the key of a frozen part. The `clips` piece also holds where the block starts in the subproject and how long it is. The `tempo` piece holds the tempo and meter from the start of the block to the end of its tail, and the own tempo of each subproject on its path that has one.
- `K` on a frozen block says `frozen, up to date`, or `frozen, stale` with the parts that changed. The status line names each subproject with a stale frozen block, for example `stale: Ballad`. `:freeze` on a stale block renders it again.
- An edit inside the subproject does not ask to unfreeze the block. You hear the edit after `:unfreeze`, or after `:freeze` renders the block again.

## Lua

| Function | Result |
| --- | --- |
| `paw.freeze.freeze(part, { tail = 2 })` | Freeze a part or a group in the background. With `wait = true`, wait for the file and give it, for a script. |
| `paw.freeze.unfreeze(part)` | Unfreeze it. |
| `paw.freeze.cancel(part)` | Stop the render of a freeze of the part. True when one ran. |
| `paw.freeze.state(part)` | `"frozen"`, `"held"` or nil. |
| `paw.freeze.describe(part)` | What `K` says of the freeze: `"frozen, up to date"`, `"frozen, stale: Drums changed since: devices"`, the reason why a freeze rests, or nil for a part that plays live. |
| `paw.freeze.resting(part)` | True when the part is in a subproject and plays live because its blocks changed since the freeze. |
| the `freeze` option of a render | `paw.render(path, { freeze = id })` renders what a freeze of `id` renders. |
| `paw.freeze.freeze_block(clip, { tail = 2, through = { block } })` | Freeze the block with the clip id `clip`, or render a stale one again. For a block inside a subproject, `through` gives the blocks that place it in the song. `wait` is as for a part. |
| `paw.freeze.unfreeze_block(clip)` | Unfreeze it. |
| `paw.freeze_block.frozen(clip)` | True while the block plays a file. |
| `paw.api.freeze_state(part, block)` | `{ file, path, key, now, changed, resting }` of the freeze of a part or a block: the file, the key that it was made from, the key of now, the pieces that differ, and if the freeze rests. |
| `paw.freeze_block.describe(clip)` | What `K` says of the freeze: `"frozen, up to date"`, `"frozen, stale: Ballad changed since: clips"`, or nil. |
| the `block` option of a render | `paw.render(path, { block = clip })` renders what a freeze of the block renders. With `through = { block }`, a block inside a subproject is rendered through those blocks. |

The core parts are `crates/paw-model/src/model/freeze.rs`, the key in `crates/paw-model/src/model/freeze/key.rs`, and the bake in `crates/paw-core/src/session/freezing.rs`. The producer `freeze` is of tier bake (see `paw.producers`).
