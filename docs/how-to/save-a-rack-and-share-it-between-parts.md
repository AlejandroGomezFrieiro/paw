# How to save a rack and share it between parts

The steps below show how to turn some devices into a rack, save it, and put it
on other parts, so that a change reaches all of them. It assumes that a part has
the devices and that you know the keys of
[The devices view](../reference/devices-view.md). For parts and songs as
templates, see [How to make and use part templates](use-part-templates.md).

1. Put the cursor on the part and press `<Space>dd`, then `Ctrl-w k`.
2. Put the cursor on the first device that goes in the rack, press `v`, press
   `l` to include the next device, and type `gsr`. paw asks for the name of the
   rack on the command line. Press `Ctrl-u`, type `Glue` and press `Enter`.
3. Press `\Rs` and `Enter` to save the rack as a template with the name that it
   has.
4. To put the rack on another part, type `:chain.link Bass` for a linked rack,
   or `:chain.copy Keys` for a copy. The rack goes to the end of the devices of
   that part, and the first command also makes the rack here a linked rack.
5. To change all the linked racks, type `:e devices://Bass` to show the part
   Bass, press `l` to go to the rack and `zR` to open it, then `l` to go to a
   device. Press `Enter` to go to the inspector, press `jj` to go to the
   threshold of the compressor, type `c`, press `Ctrl-u`, type `-30` and press
   `Enter`. Press `Ctrl-w k` to go back and type
   `:template.update`.

The other linked racks, here the one on the first part, follow the new value.
The copy on Keys does not follow, because a copy has its own devices. A value
that you change on one linked rack without `:template.update` stays on that
rack, and the rack keeps following the rest.

To make a linked rack a copy, press `\Ru` on it. To take your newer template
again, press `\Rp`. To add a rack of the template to a part in another
project, put the cursor where the rack goes, press `\Ri` and choose the name.

`u` takes back each of these steps. [Templates](../reference/templates.md) says
where the files are, and [Racks](../reference/devices-view.md#racks) lists each
key.
