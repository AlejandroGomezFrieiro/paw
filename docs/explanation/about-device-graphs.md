# About device graphs

The devices of a part are a chain, and a chain is a tree. The chapters below tell why paw
draws the effects of a part as a tree and not as a flat list, what a rack and a
template add to the tree, and why the same tree also exists as text. For the keys,
see [The devices view](../reference/devices-view.md), and for the text, see
[The chain language](../reference/chain-language.md).

## A chain is a row, and a split makes it a tree

The first idea is the one that every mixer has: the sound of a part goes through
its devices one after the other, from the instrument or the input to the fader.
A row of cards, from `in` to `out`, shows that, and a part with a synth, an EQ and
a compressor needs nothing else.

Mixing often asks for more than a row. You may want the dry sound and a
heavily compressed copy of it at the same time, or one compressor for the lows and
another for the highs. In other programs you get this with a bus and a send, a
second part, or a plugin that hides the routing inside it. paw puts it in the
chain. A device of the chain can be a split, which sends the sound into
two or more branches and adds the branches again at its end. Each branch is a
chain of its own, so a branch can hold a split too, and the chain becomes a tree.

The kinds of split answer the questions that a mix asks:

- A layer split gives each branch the whole sound. Parallel compression and
  parallel distortion are layer splits.
- A band split gives each branch a range of frequencies, divided at the
  crossovers that you choose.
- A mid/side split and a left/right split give the branches the middle and the
  sides, or the left and the right channel.
- A key split, a velocity split and a select split choose the branch by the notes
  that play. An extension can add a kind of split, and a project with such a split
  opens without the extension and plays the first branch.

Each branch has a gain and a pan, a split has a mix, and you can solo or mute a
branch. The tree is part of the part, so copy, undo, save and the render all
treat it as they treat a device.

## Why the tree stays inside the part

A tree inside a part has one input and one output, like a single plugin, so the
rest of the song does not change. A send, a group or a bus still goes where it
went. The things that leave the part, such as a side-chain key or a further
output pair of a drum plugin, are named on the device that makes them, for example
`key=@"Kick"` or `out2=@"Snare"`, and paw checks the wire as it checks any other.

When a device needs a signal from the middle of its own chain, for example a
compressor in the low band that listens to the sound before the split, it names a
tap of the chain, such as `@in`. paw delays the tap by the latency of the devices
between the tap and the device, so the key meets the signal.

A wire carries a type of stream, such as audio of two channels, MIDI or a curve. paw
puts a converter on a wire when the two ends differ and a converter exists, and it
refuses the wire with a message when none exists. So a mono lane can feed a stereo
strip, and a lane of notes can not feed an effect.

## Racks

A rack is a group of devices with a name. It looks like a split with one branch,
and it is a unit for you: you can fold it, copy it, move it and save it. A rack can
also hold macros. A macro is a knob that moves several parameters of the devices
inside the rack, each by its own amount, so that a rack of five devices has the one
control that you need during a mix.

The reason for a rack is reuse. The chain that makes a metal guitar sound right
takes an afternoon to find, and you want it on the next song, and on the second
guitar of this song, and you want to change it once and hear the change on both. paw
has two ways to reuse a rack, and the difference is the one that people know from
copy and paste against a shortcut.

A copy is a rack with the same devices and the same values as the template. The
copy is yours, and a later change of the template does not reach it. A linked rack
keeps no devices of its own. It follows a definition, and every linked rack of that
name in the project follows the same definition, so a change of the definition
reaches all of them. A value that you change on one linked rack is an override, and
it stays on that rack when the definition changes. The devices view marks a linked
rack with `≡`.

## Templates

A template is a thing you saved under a name: a part, a group, a song, a lane or a
rack. Racks are the templates that you use most while you mix, and paw looks for
them in four places, in an order. The project comes first, then your own folder,
then the extensions, and then the racks that paw ships. A project keeps a copy of
each rack that it uses, so it opens and plays on a computer that does not have your
templates.

paw ships racks for heavy music, built only from its own devices: a guitar bus, a
drum bus, a scream vocal, a bass split and a parallel crush. Each has a block of
checks. The checks are measurements, such as the latency of the rack and its change
of level for pink noise, and `paw chain test` runs them, so a rack that goes out
of range after a change is found before you hear it.

A rack can say that one of its devices listens to a key, such as the kick. When you
add the rack, paw fills each key with the part of that name, shows its guess, and
lets you change it. A device whose key stays empty listens to nothing, and a
diagnostic says so.

## The same graph as text

Every chain, and with it the strips, buses, sends and lanes of the part, can be
written as a text in the chain language. The devices view, the graph view and the
text are three views of one graph, and none is the copy of another. The text is
useful for four reasons.

First, a text is quick to read and to compare. A change of a compressor from ratio 4
to 8 is one changed line, and you can keep the text in version control, send it to a
friend, or paste it in a message.

Second, a program can write it. An agent or a script can read the text of a part,
change it, and hand it back, and paw checks it first. The checks tell the line and
the reason for each error, and a text with an error changes nothing.

Third, the text is a way to see what the graph view hides. Each node keeps a name
and an id, so a wire written as `#3 -> #7` is exact.

Fourth, the text carries a revision, `rev`. When you open the text of a part and
change it, and meanwhile the part changed some other way, applying the text would
undo that change without a word. paw refuses it and says so. A forced apply
(`:graph.import!`) takes the text as it is.

The command `paw chain` checks, formats and tests chain files outside paw, and the
language server `chain-lsp` gives the same checks to other editors. See
[the programs](../reference/programs.md).

## What is not in the tree

Folders and lanes do not use the tree. A folder (`:group.sum`) keeps parts together
on the screen and sums nothing, so it has no devices. A lane that needs its own
fader gets a lane strip (`:lane.strip`), which is a node of the part graph and plays
into the strip of its part.

The lanes of a part are
sources, and a producer reads a lane and keeps its result in another lane, so the
graph view shows them next to the strip and not inside it. Devices change sound.
Lanes keep what you played. See
[About MIDI as the truth](about-midi-as-the-truth.md).
