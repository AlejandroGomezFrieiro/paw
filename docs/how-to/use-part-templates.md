# How to make and use part templates

You can save a part with its devices and levels, and make the same part
again in other projects. For example, you can save a vocal part with its
EQ and compressor. [Templates](../reference/templates.md) lists each key
and command.

## Save a template

1. Put the cursor on the part.
2. Press `\Ts`, type a name, for example `Lead vocal`, and press `Enter`.
   paw saves the part with its devices, their settings, the level, the
   pan, the color and the input.

To save a group with all its parts, put the cursor on the part of the
group and press `\Ts`.

To save only the devices, as a rack, press `\Tr` and type a name.

To keep the clips of the part too, type `:template.save content=yes Song
starter`. To keep the template with the song, so it goes to another
computer with it, type `:template.save layer=project Lead vocal`.

## Use a template

1. Put the cursor on a part, because the new part goes below it.
2. Press `\Ti`, type a part of the name, for example `lead`, and press
   `Enter`. The part appears with its devices, and the cursor goes to it.

A rack goes onto the end of the devices of the cursor part. `u` takes
the new part or the rack back.

To list the templates, type `:template`. To delete one, type
`:template.delete Lead vocal`, with the whole name.

## Share one rack between parts

A linked rack follows its template, so a change of the rack reaches
each part that has it.

1. Save the rack once: put the cursor on a part with the devices, press
   `\Tr` and type a name, for example `Glue`.
2. Put the cursor on each part that needs the rack, press `\Tl`, type
   `glue` and press `Enter`. The message says how many linked racks the
   song has.
3. To change all of them, change the devices of one part and type
   `:template.update`. To take a newer version of your own template,
   save it again with `\Tr`, then press `\Tp` on a part that has it.

A value that you change on one part stays on that part when the rack
changes. To make the rack of one part its own again, press `\Tu`.

## Add a rack in the devices view

In the devices view, a rack goes after the cursor, and it keeps a name
that you can find again. [Racks](../reference/device-panel.md#racks)
lists each key.

1. Put the cursor on the device that the rack goes after.
2. Press `a`, type a part of the name of a rack, for example
   `metal guitar`, and read the preview. It says what the rack adds and
   which parts it listens to.
3. Press `Enter` for a copy, or `Ctrl-l` for a linked rack.
4. If the rack listens to other parts, a window shows the part that paw
   chose for each key. Press `Enter` to keep them, or `Ctrl-n` to choose
   another part.

To save a rack of the devices view, put the cursor in it and press
`\Rs`. To put the same rack on another part, type `:chain.copy Bass`,
or `:chain.link Bass` to link the two.

## Start a song from a template

1. In a song that you want to start from again, type
   `:template.save kind=project Band`. Add `content=yes` to keep the
   clips too.
2. Later, type `:new`, then `:template.insert kind=project Band`. The
   tempo, the time signature and the parts come back.

A template does not keep the parts that the part sends to. A song that
you made from a template keeps a copy of everything, so it still opens
when you delete the template.

In the graphical window, choose Part → From a template…, or "Save as a
template…" in the menu of a part.
