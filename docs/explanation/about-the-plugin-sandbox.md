# About the plugin sandbox

paw runs each plugin, and each device written in Lua, in a helper process
of its own. A plugin is code from another vendor that runs inside the audio
program, and in most hosts a plugin that crashes stops the whole program,
and a plugin that hangs stops the sound. The page explains why paw uses
helper processes and what they cost. For the behavior and the flags, see
[Plugins](../reference/plugins.md#processes).

## One process for each plugin

The helper is the `paw` program, started again as a plugin host, so when a
plugin crashes, only its helper stops. paw tells you which plugin stopped
and why, and the part continues. An effect lets the sound through, and an
instrument is silent. `:device.restart` starts the plugin again from the
last state of it that the project has, so the project does not lose work
because of a bad plugin.

## Why the memory of a plugin starts as zeros

Some plugins read a value that they never set. They then use what an
earlier piece of work left in the memory, so the same project plays in one
run and crashes the plugin in the next. Surge XT 1.3.4 does so in the first
block after it loads some of its patches. On Linux, paw fills the memory
that a plugin asks for in the usual way (`malloc`, or `new` in C++) with
zeros before the plugin gets it, so a value that the plugin forgot to set
there is zero in each run. A plugin can also forget a value in other memory,
for example its working memory for one calculation, and paw can't help with
such a value.

The rule covers CLAP, VST3 and LV2 plugins, also with
`--plugins-in-process`. A plugin that contains a memory allocator of its own
keeps it, and paw doesn't fill the memory of that allocator.

## Audio through shared memory

The audio thread and the helper share memory for the audio, and they use a
futex to signal a block. The audio thread waits for the helper for no
longer than about one block, so a slow plugin costs its own part one block
of sound, but the other parts do not drop out. A plugin that gives no
block for two seconds has hung, and paw stops it as if it crashed.

When the plugin is too late to take a block, the events of the block stay
on the side of paw. paw gives them to the plugin at the first frame of the
next block that it takes, so a note that starts while the plugin is late
sounds a little late. A note-off is never lost, because a lost note-off
leaves a note that does not stop.

paw keeps up to 1024 events, and if more come, paw keeps the note-offs
first. It counts the events that it drops with the dropped MIDI events of
the engine.

The cost of the sandbox is the transfer, because each block goes to another
process and back. `--plugins-in-process` removes the transfer and also
removes the protection. The default keeps the protection, because a crash
costs more than the transfer.

## Why Lua devices also run apart

LuaJIT allocates memory while it runs, and the audio thread must never
allocate, because an allocation can wait for a lock. A Lua device therefore
runs in a helper process with a LuaJIT state of its own, like a plugin does.
The engine gives the helper each block through shared memory and waits
inside the block, so a Lua device adds no latency. Lua devices run apart
also with `--plugins-in-process`, because the reason is the allocation and
not the protection.

## Why plugins load in the background

Some plugins take seconds to load, and if paw waited for each plugin, a
large project would open slowly and you could do nothing in the meantime.
The device instead shows at once as `loading`, and helpers make the
plugins, four at a time. The project is available at once, and each plugin
plays when it is ready. A render waits for all devices, because a render
must contain all of the sound.

The plugins load in the order that the song needs them. Effects come
first, because they load fast and each instrument plays through them. Then
come the instruments of the part that you work on, and then the
instruments in the order that the song plays them from the playhead. The
part at the cursor and the start of the song are ready first, and a part
that plays in five minutes can wait. paw loads all of them, and not only
the ones that play, because a render and a solo need them all, and a
plugin that loads at its first note plays that note late.

## How paw knows that a load is stuck

A plugin can stop responding while it loads, for example a Windows plugin that waits
for a network folder that is gone. paw used to give each load 45 seconds,
and on a busy computer a slow load of a large sampler took longer and
stopped, so a fixed time was too short there and too long for a plugin
that was stuck. paw now watches the work of the helper and of the programs that it
starts: their processor time and their disk reads. A plugin that is stuck does neither, and a
plugin that loads on a busy computer does both. So paw stops a load
after 45 seconds with no work, and lets a load that works go on, up to
10 minutes in all. paw doesn't ask the helper for a sign of life, because
the helper answers from a thread of its own while the plugin is stuck.

The same limits hold when a script makes a plugin and waits for it. The
Wine server of a Windows plugin runs apart from the helper, so its work
does not count.

When a plugin fails, paw says why: it hung, its helper crashed, the
plugin refused, or its file is gone. Only a plugin that hung or crashed
is offline the next time that the project opens, because both can cost
the next open a long wait. A plugin that refuses answers at once and says
why, and the cause is often a file or a license that you can fix outside
paw, so the next open tries it again.

## Why paw remembers failures

A plugin that crashes during a scan, or during the load of a project, would
crash again at each start. paw therefore records the file of the plugin,
and the next start does not use it until the file changes or you ask for
it. For a project, paw records the failure next to the state of the
project and not in the project file, because the failure belongs to the
computer and not to the project.
