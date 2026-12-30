# How to recover lost work

You can get back work after a crash, a power loss, or a damaged project
file. The rules are in [Project files](../reference/project-files.md).

1. Start paw in a terminal. If a session ended badly, a message names the
   project and the time of its newest safety copy, and a list of the
   copies opens. To look at them later, press `Esc` and type `:recover`. paw then lists the
   safety copies, the `.bak` files, and the takes that no clip uses.
2. Select an entry. paw opens it with the name of its project, but it does
   not save it.
3. Look at the project, and if it is correct, type `:w`.

paw keeps the safety copy until you save. If paw stops again before you
save, start paw again and select the same copy. If the newest copy is
damaged, paw opens the copy before it and tells you so.

If a plugin caused the crash, select the entry and press `Ctrl-o`, which opens it with the plugins offline.
Then set the plugins online one at a time (see
[How to open a project without its plugins](open-a-project-without-its-plugins.md)).

If the project file is damaged, paw shows a message when you open it.
Type `:recover`, and the newest safety copy and the `.bak` file of the
project are first in the list.

If only some parts are damaged, the message names them. Press `Enter` to open the
rest of the project. The last line of the arrange view names the parts that are
left out. A save keeps their files and what the other parts send to them, so you
can put them right later (see
[A part that cannot be read](../reference/project-files.md#a-part-that-cannot-be-read)).

If paw stopped while you recorded, the take is back on its part when you
open the safety copy. You can lose the notes that you played in the last 60
seconds, and about the last two seconds of audio. To lose fewer notes the
next time, type `:set autosave 10` before you record. If `paw.opt.autosave` is
0, paw keeps no copy of the notes.

If a take is not on its part after a crash, type `:recover` and select
the take. paw puts it on the part whose name gives the name of the file,
which is usually the part that recorded it. The take goes at the start of
the song, or at the start of the subproject for a part in a subproject, so
move the clip to where you played it. If you renamed or removed the part
after the take, a different part can give the same file name, and then the
take goes there. If no part gives it, paw puts the take on a new part. The
message names the part (see [Files](../reference/recording.md#files)).

In the graphical window, select File → Recover unsaved work….

paw makes safety copies only when `paw.opt.autosave` is more than 0.
