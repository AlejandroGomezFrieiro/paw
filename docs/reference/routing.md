# Routing: groups, VCAs, sends and side-chains

<!-- tags: mixing routing groups vca sends side-chain outputs -->

A part plays into the master or into a different part, it can send
its sound to other parts, and it can key a device on a different part. An
instrument with several outputs can have a part for each output. For why groups
and VCAs are ordinary parts, see
[About groups and VCAs](../explanation/about-groups-and-vcas.md).

## Groups

A group is a part that other parts belong to. The members play into the
group, so its fader, mute and devices act on all of them, and the members show
below the group, indented one step, in its color.

| Keys, command | Effect |
| --- | --- |
| `:part.group Strings`, `<Space>tg` | Make a group of the selected parts. |
| `:part.into Strings` | Put a part into a group. |
| `:part.ungroup`, `<Space>tG` | Take a part out of its group, or remove a group. |
| `za` | Fold the members of a group into it, or open them, in this window ([Folds](narrowing.md#folds)). On the return row of a subproject, show its parts under the row, or hide them (see [Subprojects](subprojects.md)). |
| `zM`, `zR` | Fold each group and fold of the window, open them all. |
| `:group.link`, `<Space>tl` | Link the faders of the members of a group. |

- A group can hold groups.
- A group is an ordinary part whose head node is a bus
  (`paw.graph.role(id)` gives `"bus"`), and paw saves, copies and undoes it
  as any other part.
- `paw.groups.make({ violins, violas, cellos }, "Strings")` makes a group.
- `paw.groups.rows()` is the list of the parts that show, which is all the parts
  except the folded parts.
- A fold is part of the window, not of the project. Each window keeps its own
  folds, and a fold is not an undo step.
- For work on one group alone, see [Scopes](narrowing.md).

### A member that its group feeds

A group can feed one of its members, for example when Bass sends to Strings and
Strings is in Bass. Strings then can't play into Bass, because the sound would
go in a circle. When Strings has an output of its own, nothing changes until
that output goes.

- When an edit leaves such a part with no output of its own, paw plays the part
  into the place where the group plays. If that place feeds the part too, paw
  takes the next one, and in the end the master. Examples of such an edit are the
  delete of the part that it played into, `:part.into`, and `:group.bus`.
- The edit always works, and your sends, side-chains and output pairs stay.
- A message names each output that paw changed:
  `Strings plays into Master now: into its group Bass it makes a loop: Bass, Strings, Bass`.
- One `u` undoes the edit together with the outputs that paw changed.
- The new output stays when you remove the send of the group later. To play the
  part into its group again, use `:part.output Bass`.

### Folders

A folder is a group with no strip of its own. Its members play straight
into the place where the folder would play, so a folder changes no
sound: it keeps parts together on the screen, and `za` folds them.

| Keys, command | Effect |
| --- | --- |
| `:group.sum Drums` | Put the selected parts, or the part at the cursor, in a new folder. With no name, paw asks for one. |
| `:group.bus` | Give the folder at the cursor, or the folder of the part at the cursor, a bus at 0 dB. It becomes a group, and its members play through the bus. |
| `M`, `s` on a folder | Mute or solo each part in the folder, and the parts of the folders in it. When all of them are muted already, `M` unmutes them, and `s` works the same way. The message names the count: `muted the 2 parts of Drums`. One `u` undoes it. |

- The arrange view shows `sum` on the row of a folder, where a group shows
  `bus`, and the switches `M` and `S`. A switch is lit when all the parts
  of the folder have it on, lit in lower case (`m`) when some of them
  have it on, and dark when none has.
- The mixer shows a folder as a header over the strips of its members: the
  name, `sum`, the switches `M` and `S`, and the bracket. It has no fader,
  meter or pan, and `j` `k` find no rows in it.
- A folder has no fader, pan, devices, sends or output of its own. `+`,
  `-`, `{` and `}` on a folder say so and name `:group.bus`. An output or
  a send into a folder is refused.
- `K` on a folder says where its members play.
- A folder holds parts and no clips, and paw refuses a clip on it. It
  cannot be frozen: freeze the parts in it, or give it a bus with
  `:group.bus` first. A render or a bounce of a folder renders the parts
  in it.
- A command over many parts, such as `:t* volume -3`, `:t* mute` or
  `:automation touch all`, changes the parts in a folder and passes over
  the folder itself.
- To take the bus from a group, type `:part.ungroup` on the group and then
  `:group.sum` on its members.
- `paw.groups.make(parts, "Drums", true)` makes a folder, and
  `paw.graph.is_folder(id)` tells a folder.
- A project file that gives a folder a fader, devices, sends or an output,
  or that routes a part into a folder, opens without them, and paw names
  each one in the messages of the open.

### Lane strips

An audio clip lane can have a strip of its own, with `:lane.strip` on its row (see [Clip lanes as rows](arrange-view.md#clip-lanes-as-rows)). The strip plays the clips and the input of the lane, and it plays into the strip of its part, so the fader of the part still sets the level of both. The mixer shows it as a column after its part, and the graph view and the text of the part graph show it as `#l1`, with a wire to the head of the part. A lane strip is not a part and not a folder. `:lane.strip off` plays the lane into the strip of its part again, and a part with lane strips does not become a VCA.

### Linked faders

`:group.link` on a group, routed or not, links the faders of its members.
When one fader moves, the others move by the same number of dB, so their
balance stays. When a fader reaches its end it stops, and the others continue.

- The fader of the group itself does not move.
- The arrange view shows `≡` after the name of a group with linked faders,
  as in `Drums ≡`.
- The link is an option of the group, kept in its `meta`
  (`paw.groups.link(group, true)`).
- One undo step undoes the full move.

## VCAs

A VCA is a fader, a mute and a solo that control other parts without
carrying their sound. Nothing is routed, so the parts play where
they played.

| Keys, command | Effect |
| --- | --- |
| `:vca.make Drums`, `<Space>tv` | Make a VCA over the selected parts (or the part at the cursor). |
| `:vca.assign Drums`, `<Space>ta` | Put the selected parts under a VCA. With no name: a list. |
| `:vca.release`, `<Space>tr` | Take the selected parts out of a VCA, or out of all VCAs. |
| `:vca.dissolve`, `<Space>tx` | Remove a VCA. |

- A move of the VCA fader moves each member by that number of dB. The own
  fader of the member does not change.
- The mute of the VCA mutes the members, and its solo solos them, while the own mute
  and solo of the members do not change.
- A part can be under several VCAs. Their gains add in dB.
- The VCA fader has automation, as the fader of a part has (`<Space>al` shows
  a lane, see [Automation](automation.md)). Its lanes add to the lanes of each member, in dB, so the level of
  a member is its fader, plus its lane, plus the fader or lane of each VCA.
- A VCA is an ordinary part whose head node is a VCA, and each member keeps
  a wire from the VCA to the gain of its own head (`paw.api.wire_add`).
  paw saves, copies and undoes it as any other part, and it has no devices
  and plays nothing.
- A project file can break these rules when a person or an older version
  of paw wrote it, for example with an output into a VCA or a VCA under a
  VCA. paw opens the project without the wire that breaks a rule, and the
  open names each wire that it left out.
- `paw.groups.rows()`, the arrange view and the graphical window put the
  VCAs after the other parts.
- In the terminal mixer, VCAs have strips after the parts, with the names
  of their parts, and the strip of a part names its VCAs. The graphical
  window does the same, and the menus of a part header and of a mixer
  strip make, assign and release VCAs.

```lua
local drums = paw.vca.make({ kick, snare, hats }, "Drums")
drums.volume = -3                 -- every member 3 dB quieter
drums:automate("volume"):set_points({ { 0, 0 }, { 16, -12 } })
paw.vca.assign(room, drums)       -- also `unassign`, `members`, `of`, `dissolve`
```

| Function | Effect |
| --- | --- |
| `paw.vca.make(parts, name)` | Make a VCA over the parts. Returns the VCA. |
| `paw.vca.assign(part, vca)`, `paw.vca.unassign(part, vca)` | Put a part under a VCA, or take it out. |
| `paw.vca.members(vca)` | The members of a VCA. |
| `paw.vca.of(part)` | The VCAs of a part. |
| `paw.vca.dissolve(vca)` | Remove a VCA. |

The sync adds the VCAs into each member. A fixed fader goes into the gain
of the member. Lanes go into one lane for the member, which is the sum of the
lines in dB, with a point where any of them has a point. The audio
thread plays that lane sample by sample, so a render sounds the same as
playback on any number of threads.

## Outputs and sends

| Keys, command | Effect |
| --- | --- |
| `:part.output Drum bus`, `<Space>to` | Play the part into a different part. `<Space>to`: a list. |
| `:send Reverb -9`, `<Space>ts` | Send the sound of the part to a different part, at -9 dB. `<Space>ts`: a list. |
| `:send Reverb pre=1` | A send before the fader. |
| `:send.remove Reverb` | Remove the send. |
| `:bus.new Hall` | Add a part named Hall below the cursor, with a bus head and no lanes, for sends to play into. |

- A send with no level is at `paw.opt.send_level` (-12 dB).
- A solo plays what the soloed part sends to. A soloed group bus also
  plays the returns that the parts inside it send to.
- A part's name needs no quotes: `:send Room Verb -10` and
  `:send "Room Verb" -10` send to the part Room Verb. Case does not count.
  A part whose name holds the words is found when it is the only one, so
  `:send room` finds Room Verb. When the words fit two parts or none, paw
  says so and changes nothing. The same rule holds for `:part.output`,
  `:chain.copy`, `:chain.link` and the address `paw://part/<name>/devices`.
  `:send.remove`, `:part.into` and the commands of VCAs use it for the
  name of a send, a group and a VCA.
- `:send Reverb -6` on a part that already sends to Reverb sets the level
  of that send, and without a level the send does not change and paw says so.
- With a selection of parts (`V` in the arrange view or in the mixer),
  `:send` acts on each part of the selection.
- The list of `<Space>ts` shows first the parts with no instrument (the
  returns).
- In Lua: `part:send(reverb, -6, { pre = true })`.
- A send before the fader takes the sound after the devices of the part,
  and before its fader and pan, so the send keeps its level when the fader
  moves. A mute of the part also silences the send.
- In the part graph, a send is a send node of its part, and a part that
  plays into a part other than its group or the master has a wire into the
  head of that part. `paw.api.wire_add({ node = a }, { node = b })` plays
  part `a` into part `b`, and `paw.api.node_set` sets the `level` and `pre`
  of a send node (see [the API](api.md)).

## Channels and converters

Each strip, bus and the master has a count of channels, from 1 to 64,
and two is the default. The sound at its ports is of the type `audio`
with that count as its property `channels`. An audio lane gives the
channels of its own property, and two when it has none.

| Way | Effect |
| --- | --- |
| `paw.api.node_set(head, { channels = 1 })` | Give a head one channel. |
| `bus #12 channels=1` | The same in the text of the part graph, in `:graph` and in `devices.chain`. A line with no `channels` has two. |
| `paw.api.lane_set(lane, "props", { channels = 1 })` | Give an audio lane one channel. |

- When the two ends of a wire have different channels, paw puts a
  converter on the wire. `mono` sums two channels to one, and `stereo`
  makes two of one. `paw.graph.project()` names it in the `convert` field
  of the wire. A part of one channel sums what plays into it to one
  channel before its devices.
- When no converter joins the two ends, paw refuses the wire and changes
  nothing. The message names the property, for example
  `Master needs audio with channels=6, and Lead gives channels=2, and paw has no converter`.
  The keys of the graph view, `:graph.connect`, `paw.graph.connect`, the
  text of the part graph and `:graph.import` give the same message.
- The check covers each wire into a group, a bus, the master of the song
  and the master of a subproject, the default output of a part too.
- A change of the channels of a head, or of the properties of a lane, is
  refused the same way when a wire of the part would have no converter.
- The converters join one and two channels only. So the parts that play
  into a master of two channels have one or two, and a node of more
  channels plays in a subproject whose master has them. Give that master
  its channels first, while the subproject has no part: a new part takes
  the channels of the part that it plays into when no converter joins its
  two channels to them.

## Side-chains

A device can listen to a different part, for example a compressor on
the bass that ducks under the kick, or a gate on a pad that opens on the
hi-hat.

| Way | Effect |
| --- | --- |
| `comp:set_sidechain(kick)`, `comp.sidechain = kick.id` | Key the device with the kick, after its fader, as a send. |
| `{ pre = true }`, `comp.sidechain_pre` | Take the key after the devices of the kick, before its fader, pan and mute. So a muted "ghost" kick still keys. |
| `comp:set_sidechain(nil)` | Remove the side-chain. |
| `:device.sidechain Kick` | Key the device of the devices view with Kick. `pre=1`: before the fader. `none`: remove. With no name: a list. |
| `gS` in the devices view | Select the key from a list. |

- A part that a solo silences still keys, after its fader, as if it were
  heard, but a mute of the part removes a key taken after the fader.
- The built-in `compressor` and `gate` key their detector from it
  (`listen` plays it).
- CLAP, VST3 and LV2 plugins get it on their first side-chain input:
  - a CLAP audio port that is not the main port
  - a VST3 auxiliary bus
  - an LV2 port marked `isSideChain`, or in a group that is the side-chain
    of a different group. `device.ports.sidechain` tells if a device has one.
  Other devices ignore it.
- Lua devices with `sidechain = true` get it in `b.key_left` and
  `b.key_right` (see [Lua devices](lua-devices.md)).
- paw processes the key part first, as a part that sends.
- paw aligns the key with the input of the device, either by delaying the key by
  the latency of the devices before it or by delaying the part of the device
  when the key is later.
- The devices view shows `key Kick` on the line of the device. In the
  graphical window, a device that can listen has a Key row on its card,
  and the row has a menu of the parts that the device can hear.

### Keys from the chain

A device can also take its key from a node of its own chain, which is called a tap. For example, a compressor in the low band of a band split can listen to the full signal before the split.

| Way | Effect |
| --- | --- |
| `:device.sidechain @in` | Key the device with the input of its chain. |
| `:device.sidechain @3` | Key the device with the output of node 3, a device or a split that the signal leaves before it reaches the device. |
| `gS` in the devices view | The list has `@in` and each node that the device can hear, before the parts. |
| `paw.chain.tap(h, device, from)` | The same in Lua: `from` is `"in"`, the id of a node, or nil for no node. |
| `key=@in`, `key=@3` | The same in the text of a part graph, on the line of the device (see [the chain language](chain-language.md#reference)). |
| `:keys` | List each device of the part, the master included, that listens to a key, and where the key comes from. |

- paw refuses a tap from the device itself, from a split that holds the device, or from a node that comes later in the signal. The message names the node.
- A device has one key. A tap takes the place of a side-chain from a part, and a side-chain from a part takes the place of a tap. Each change is one undo step.
- A tap from a branch that a `select` split does not choose gives no key, and the device hears its own input.
- paw delays a tap by the latency of the devices between the node and the device that listens, so the key meets the signal of the device. A tap of the input to a device after a plugin that adds 64 frames of latency arrives 64 frames late.
- The title of the devices view lists the taps with the parts, for example `keys @in, Kick`.

### Loops and lifetime

- paw refuses a side-chain that makes a loop, and the message gives the
  reason. A loop happens when the key is the part of the device, the master,
  or a part that the part of the device plays into, sends to or keys,
  directly or through other parts. paw also refuses outputs and sends that
  make a loop. The message names the parts of the loop, for example
  `a side-chain from Reverb into Bass makes a loop: Bass, Reverb, Bass`.
- When you remove the key part, the side-chain goes (undo brings it
  back). A copy of a part keeps it. A part restored after its key is gone
  (or where it makes a loop) loses it, with a message. Templates do not
  keep it.

## Instruments with several outputs

A drum plugin can have a pair of outputs for each drum, and Surge XT has scene outputs. In both cases `device.ports.outputs` names the pairs.

- The pairs come from the plugin: CLAP audio ports, VST3 output buses (paw
  enables all of them), LV2 output ports two at a time. A port wider than
  two channels is also taken in pairs.
- The first pair plays on the part of the device.
- A further pair plays only where it is routed, and it is silent otherwise.

| Keys, command | Effect |
| --- | --- |
| `kit:set_output(2, kick)` | Play pair 2 into the part kick. `kit.outputs` is a table of pair number to part. |
| `:device.output 2 Kick`, `O` in the devices view | The same. `none`: remove. With no arguments: a list of pairs, then of parts. |
| `out2=@"Kick"` | The same in the text of the part graph, as a field of the device line (`drums #3 out2=@"Kick"`). The number is the pair, and the part is a path in quotes after `@`. The old split `outs` is gone, and a text that uses it gets the error `E220`, which names this field. See [the chain language](chain-language.md). |
| `:device.spread` | Make a part for each pair that plays nowhere, named after it. Put these parts and the part of the device in a group (`<part> outputs`, or the group of the part). |

- `paw.routes.spread(kit)` is `:device.spread` in Lua. The part of the
  device cannot be the group itself, because its pairs feed the new parts.
- A pair leaves the device before the rest of the chain, so the fader, pan
  and mute of the part of the device do not act on it, while those of the
  part that it plays into do.
- The pair goes into that part before its devices, so paw processes that
  part after the device and aligns it with the rest, as with any other
  connection.
- paw refuses loops as for side-chains, and pairs of a device on the
  master.
- When you remove the part that a pair plays into, the route goes, and a copy
  of the part plays its pairs nowhere. Templates do not keep the routes.
- The built-in `drums` has a pair for each family of drums (Kick, Snare,
  Hats, Toms, Cymbals, Percussion). A family whose pair is routed plays
  there, and not in the pair of the kit.
- The devices view shows `outs 2/6` (routed pairs of all pairs) on the line
  of the device. In the graphical window, the card has an Outs row whose
  menu routes each pair and spreads them.
- paw does not handle main pairs wider than stereo (surround). A mono
  plugin on a stereo part plays on both sides.

For delay compensation through routes, see
[The audio engine](engine.md#delay-compensation).
