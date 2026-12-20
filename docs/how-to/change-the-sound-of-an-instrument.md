# How to change the sound of an instrument

<!-- tags: change-sound -->

You can change the sound of an instrument or an effect on a part in
three ways. You can change its parameters in paw, choose a preset, or use
the editor of the plugin. Each key is listed in
[The devices view](../reference/devices-view.md).

## Change a parameter

1. Put the cursor on the part, and press `<Space>dd`. The devices view shows
   each device of the part, with its parameters under it.
2. Press `j` and `k` to go to a parameter, for example `cutoff`.
3. Change the value:
   - Press `+` or `-` to change it by one percent of its range. A count
     changes it more, for example `10+`.
   - To type a value, press `c`, type the value, and press `Enter`. A
     number with no unit is in the unit that the row shows, and the prompt
     names it. You can also type the unit, for example `800 Hz`, `0.8k` or
     `250 ms`. When a number is past the range in the unit of the row, paw
     reads it in the parameter's own unit and says so, so `800` on a row
     in kHz sets 800 Hz.
4. To give the parameter its default value again, press `x`.

To find a parameter of a plugin with many parameters, press `f` and type
a part of its name.

## Choose a preset

1. In the devices view, put the cursor on the row of the device.
2. Press `c`, and the list of presets opens, with your presets first and
   then the presets of the device.
3. Type a part of the name and press `Enter`. To hear a preset before you
   choose it, press `Ctrl-Space`.

To try the presets one after the other, press `]p` and `[p`. The name of
the preset shows next to the name of the device.

## Keep your sound as a preset

1. In the devices view, put the cursor on the device.
2. Press `<Space>dw`, type a name and press `Enter`.

The preset is then first in the list of presets of that device, in all
projects.

## Use the editor of the plugin

1. Press `ge` on the part, or on the device in the panel, and the editor
   of the plugin opens in a window of its own.
2. Change the sound in the editor. paw reads back each change, and the
   panel shows the new value.
3. Press `ge` again to close the editor.

In the graphical window, each device is a card with its parameters. Drag a
parameter, or click the name of the preset between `◀` and `▶`.

## See also

- [Devices](../reference/devices.md): the built-in devices, presets, wet and dry.
- [Plugins](../reference/plugins.md#editors): editors that do not show.
- [How to map a MIDI controller](map-a-midi-controller.md): turn a parameter with a knob.
