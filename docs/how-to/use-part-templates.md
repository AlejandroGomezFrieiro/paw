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
`:template.delete Lead vocal`.

A template does not keep the parts that the part sends to. A song that
you made from a template keeps a copy of everything, so it still opens
when you delete the template.

In the graphical window, choose Part → From a template…, or "Save as a
template…" in the menu of a part.
