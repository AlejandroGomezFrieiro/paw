# How to route a part by its text

You can change where a part plays, its sends and the VCA over it by
editing its part graph as text. The text is in the
[chain language](../reference/chain-language.md), and it's the same text
that paw saves in the `devices.chain` file of the part.

1. Type `:e paw://parts`, put the cursor on the part, and press `Enter`.
   You can also type `:e paw://part/Bass/devices` with the name of the
   part. When two parts have the same name, use `Enter` in the list of
   parts, and the name of the buffer has the id of the part after the
   name.
2. Read the text. The first lines are the file of the part: its strip
   with its devices, its sends, and the wires that end in it. Then come
   the wires that leave the part, and the last line is the part that it
   plays into, for example `#1 -> @"Master"`.

   ```chain
   chain 2 "Bass" rev=a41c07f3
   strip #1
     eq #5
   send #s1 level=-9dB
   #1 -> #s1
   #s1 -> @"Reverb"
   #1 -> @"Master"
   ```

3. Change the text with the keys of Vim. To play the part into the bus
   Drums, change `@"Master"` to `@"Drums"`. To make the send louder,
   change `level=-9dB` to `level=-6dB`.
4. Type `:w`. A float shows the plan, with one line for each change, for
   example `send To Reverb -9 dB to -6 dB` and
   `output Master to Drums`. A device that you move in the text has a line
   such as `moved compressor #13 before eq #5`.
5. Press `y` to apply the whole text as one undo step, or `n` to change
   nothing.
6. If you want to go back, press `u` in any other window.

A path such as `@"Reverb"` names another part. The
[chain language](../reference/chain-language.md#how-paw-reads-a-path)
lists each kind of path. When you rename a part, paw writes the new name
in the text.

If the text has an error, `:w` changes nothing. The message gives the
line, for example
`paw://part/Bass/devices:7: no part or lane "Drumz"; nothing changed`,
and the quickfix list has each error. Type `:copen` to see the list, and
press `Enter` on an error to go to its line. A wire that makes a loop is
an error too.

A wire from a lane into the strip, such as `"Notes" -> #1`,
and a wire from the strip into a send must stay. To make a lane silent,
mute it or move its clips to another part in the arrange view. To remove
a send, delete the line of the send and its wires.

A device line keeps the part that the device listens to, and whether
the device is off: `compressor #13 key=@"Kick" bypass=on`. Change `key`
to make the device listen to another part, or delete it to make the
device listen to no part.

The first line has a `rev` of the part graph that the text was printed
from. If the part graph changes while you edit the buffer, for example
by an undo or by a change in another view, `:w` changes nothing and says
that the buffer changed in the project since it was read. Type `:e!` to
read the part graph again and make your edit again, or type `:w!` to apply
your text over the change.

A device with more than one output pair, such as the drum kit, keeps
where each further pair plays: `drums #14 out2=@"Kick" out3=@"Snare"`.
Change the part after `out2` to play that pair elsewhere, or delete the
field to play the pair on the device's own part again.

Type `:e!` to throw your changes away and read the part graph again. Type
`-` to go back up to the parts.

## Route a part from the command line

You can do the same edit without the interface, for example in a script
or from another program. paw opens the project, applies the text and
saves the project.

Close the project in paw first. `paw chain apply` doesn't know about a
paw that has the project open, so a save in either one can write over
the change of the other.

1. Print the part graph of the part to a file:

   ```sh
   paw chain print song Bass > bass.chain
   ```

2. Edit `bass.chain` in any editor, as in the steps above.
3. Check the text against the project. paw prints each error with its
   line and its code, for example
   `bass.chain:7:1: error E210: no part or lane "Drumz"`:

   ```sh
   paw chain check bass.chain --project song --part Bass
   ```

4. See what would change, then apply the text. paw saves the project,
   and the `devices.chain` file of the part has the new text:

   ```sh
   paw chain apply song Bass bass.chain --dry-run
   paw chain apply song Bass bass.chain
   ```

If the text has an error, `paw chain apply` changes nothing on disk. If
the part changed after you printed the text, `paw chain apply` also
changes nothing, and tells you to print the text again. To apply the old
text anyway, add `--force`. A text that you write by hand, with no `rev`
in its first line, is not checked. If
the text has a `checks` block, `paw chain test bass.chain --project song
--part Bass` renders a test signal through the devices of the strip and
says whether each check passes. The
[programs and their options](../reference/programs.md) give each option.
