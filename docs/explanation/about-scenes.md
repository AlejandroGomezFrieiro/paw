# About scenes: one view, two frontends
<!-- tags: one-view-two-frontends -->

paw has two frontends, the terminal and the graphical window, and it keeps
one copy of each view for both. Many programs with two interfaces have two
copies of each view, and after some time the two copies do not agree. The
page explains how paw shares one copy, and why.

## The kernel holds everything

The window keeps no project state. The kernel holds the project, and it
also holds what each view shows and what each gesture means. The window
shows what the kernel sends, and it returns each key and each gesture to
the kernel.

A gesture therefore has one meaning in all frontends. For example, a drag
of a clip in the window calls `paw.frontend.act.drag_clips` in the kernel.
The kernel snaps the beats to the grid and makes the undo step, and the
suite tests the function in Lua. A new frontend gets the same behavior when
it sends the same calls. The window, a terminal and a script can also
control the same project at the same time, each from its own seat.

The cost is a turn of the kernel for each gesture, also over a network, and
for a fader or a note that cost is small. A frontend that decided by itself
would be faster, but it would also be a second program to keep correct.

## The kernel sends changes without being asked

The kernel sends a frontend what changed, when it changes, so the window
does not ask for the state many times a second. An idle project sends
nothing, and an idle window draws nothing. A change sends only the part
that changed.

While the song plays, the values that move come as small live messages,
and the window moves its widgets with them. The values that move are the
playhead, the clock, the meters and the parameters that lanes move. The
window does it without a pass of its layout, because it keeps the shapes of
the last pass and paints again only the parts that move.

A view can also move in other ways as the song plays. For example, notation
follows the playhead from system to system, and the session view fills the
slots that play. Such a view gives a key of what its drawing shows, without
the live values (`view:scene_key()`), and while the key does not change,
the kernel sends no new scene of the view. Notation gives the system of the
playhead, and it puts its playhead in the scene as a role that the live
values move. The session view gives the cells that the slots fill.

The full description is in
[The control protocol](../reference/protocol.md).

The terminal works in the same way. While the song plays, only the
playhead, the meters and the status line change. The kernel keeps the last
frame of each terminal, and what was under each of those parts. For a new
frame, it draws only those parts again on the last frame, with the current
values, and then it sends only the cells that changed.

When no cell changed, the kernel sends nothing, so the cost of a frame is
the cost of the parts that move and not the cost of the whole view. A key
or an edit draws the whole screen at once, as before, but a window without
the keyboard whose view says that nothing it shows changed keeps its cells
(see [A stamp for each window](../reference/lua-views.md#a-stamp-for-each-window)).
So a key in the piano roll doesn't draw the arrange view above it again. A scroll or a zoom of the arrange view is cheap in the same way: the kernel keeps what Lua said about the rows and the ruler, and draws them again at the new place with no call into Lua. Lua draws the view again when the view shows something that the kernel can't place alone, such as a closed fold of time or a row of the ruler that reads the time in sight. `paw.opt.fps` is the
highest number of frames a second, not a fixed rate.

## What a scene is

A view is written once, in Lua, as the terminal draws it, which means as
text in cells. The kernel records what the view draws as a scene, which is
a tree of named nodes in cell units. The kernel keeps the scene for each
window of each frontend, and after the first scene, it sends only the
nodes that changed.

The terminal turns the scene into its cells. The window draws the same
scene with its own fonts, at its own resolution, with crisp text and vector
pictures. A test (`tests/scene_parity.lua`) makes sure that, for each view,
the scene turned into cells is the same as what the terminal shows.

An extension's view therefore works in both frontends with no code for the
window. A view that paints in pixels, e.g., the notation or the vocal
editor, sends its drawing in the scene as a picture. The window draws the
picture, and a terminal that shows images draws the same pixels with the
same rasterizer.

## Roles give the window more than cells

Cells alone make a window that looks like a terminal, so a view can mark a
rectangle with a role, e.g., a fader, a meter, a switch or a note. The mark
has the data of the element, e.g., a fader's position or a note's pitch and
velocity, and the cells that show it in a terminal. A frontend that knows
the role paints it as a widget, e.g., a fader cap at any point along its
travel. A frontend that does not know the role draws its cells. The
terminal always draws the cells, so the terminal comes first and loses
nothing.

A mark can also be a hit region, which says what a press, a drag or the
wheel on it means. The view tells the meaning once, and the two frontends
find the region under the pointer in the same scene. The terminal sends
whole cells and the window sends fractions of a cell, so a fader in the
window moves smoothly, but the gesture is the same Lua function.

A plane places its marks in a domain of its own, e.g., beats along and
pitches up for the piano roll. A note is at its beat and pitch, and the
terminal rounds it to cells, while the window paints it where it is,
between cells.

## The kernel also owns the layout

The tabs and windows of the screen also belong to the kernel, with one
layout for each seat. The terminal draws them in cells. The graphical
window draws the same tree in pixels, with a pane for each window, and the
kernel sends a scene for each pane. A split made with `Ctrl-w v` therefore
shows in both frontends. A drag of a border, a click on a tab and the close
button of a pane go to `paw.panes`, which calls the layout code that
`Ctrl-w` calls.

An earlier window had its own fixed panels, where the arrange view was
always the main panel and the other views opened around it. Now no view is
the home of the screen, so a tab can show only the notation, or two piano
rolls. For the same reason, a view keeps a state for each window, because
two windows of one view are two scenes with two cursors.

The transport bar along the top of the window is not a scene. It is the
window's own drawing, with its buttons, the tempo and the load. Its clock
changes many times a second while the song plays, so a scene of the bar
would come again each time and the window would paint it whole. Instead,
the window reads the clock from the state that the kernel pushes
(`frontend.watch`) and paints only the bar. The terminal shows the same
values in its status line.

## Views described as data

Lua builds each frame of a view today, and the kernel turns those cells and
nodes into a scene. paw is moving to a design where Lua describes a view
once and the kernel draws it, so that a key that only moves the cursor runs
no Lua. A description names the source of the rows, the columns, the
layers over the rows and the parts of the status line, as plain data with
no function in it. `paw.view.define` gives a description to the kernel,
`paw.view.extend` adds the columns of an extension, and
`paw.view.set_marks` gives the marks that a module puts on a view, such as
the sign of a diagnostic on a clip. The kernel checks each value and keeps
the last one, with a revision that goes up with each change. The kernel
also keeps which extension gave each value, so when you unload an
extension, its columns and its marks go with it.

The arrange view has its description in
`runtime/lua/paw/views/arrange_description.tl`. It also gives the glyphs
and the colors that the rows are drawn with, and whether the glyphs are
ASCII and how tall a waveform draws a sound. The kernel can draw the head
of a part's row and its timeline from it and from the project, cell for
cell as the Lua code draws them, and a test compares the two. The Lua code
draws a head that an extension or your configuration defines, once with
the cursor on its row and once without, on a frame of the whole screen. The kernel keeps both drawings and puts the right one on the row,
so a move of the cursor shows the head with no call of Lua.

The timeline is the ground with the loop and the lines of the bars, the MIDI
and audio clips with their names, notes and waveforms, the curve of the
volume on the part of the cursor, and the edges of the scope. The name of
a clip also shows its stretch, its shift in pitch and its modifiers, and
the head of a frozen part shows `F`, and the head of a part that a
frozen group holds shows `f`. The kernel also draws the row of a group, with a line over
the time where its parts have clips and, when the group is folded, a line
for each of its parts, and the row that stands for a closed fold of
parts. It draws a subproject in place too: the return row with its
blocks, the rows of the parts inside the subproject under it, and the
line that closes them.

On a take lane, the kernel draws the waveform of each take of sound, also
of a take that does not play. When the terminal shows pixels, the kernel
leaves the body of each waveform blank, and the Lua code draws the
waveform in pixels under it. With pixels, a move of the cursor then draws
the whole frame. The kernel keeps what it drew until an edit, a scroll or a
zoom changes what the row shows. The screen still comes from the Lua code
for now.

The mixer has its description in
`runtime/lua/paw/views/mixer_description.tl`, with a column of strips and a
column of meters and the glyphs that both draw with. From it the kernel
draws each strip of a part, a bus, a group and the master, cell for cell
as `runtime/lua/paw/views/mixer_strip.tl` draws it, and a test compares
the two. The kernel also moves the meters and the peaks while the song
plays, and it runs `j`, `k`, `h` and `l` with no call of Lua. For their
frame it draws again the title bar and only the strips that changed, and
keeps the cells of the others. A strip that the kernel can't draw yet, for example the
strip of a VCA, a folder or a lane, or a strip with a layer of an
extension over it, still comes from the Lua code, and so does the whole
mixer then.

The piano roll has its description in
`runtime/lua/paw/views/pianoroll_description.tl`: a row for each pitch,
the keys of a keyboard at the left, and the notes along time. The kernel
draws the keys, the grid with its folds of pitch, the notes of the clips
that the roll edits, the notes of other parts behind them, and the lanes
under them: velocity, a controller, the pitch wheel, the pressure and the
program. It also draws what the modifier stack of a clip plays where it
differs from the notes, the cross on a note that the stack drops, the
arrow of a pitch bend that belongs to one note, and the line of the legend.
It draws the notes of another take behind the notes, a clip that plays a
derived take with the lines that say what made it, and the short name of
the articulation of a note. The names of the articulations are kept in the
kernel, and `paw.attr.describe` reads them from there.

Where the terminal shows pixels, the curve of a controller is a
picture under the cells, and the Lua code keeps that picture. The cursor
goes over the notes, and the playhead goes under them, as the Lua code
draws it. A key that only moves the cursor then draws the title, the
ruler and the cells that the kernel keeps again, not the whole roll.
The Lua code draws the title, the ruler and the bands over it, such as the
band of a comp, and a lane of a kind that the kernel does not know, such
as the takes lane or a lane of an extension. With such a lane, a move of
the cursor draws the whole frame. When the roll shows more than that, for
example a clip whose stack moves its pitches, the Lua code draws the whole
roll.

A kind of lane can instead describe its lane as data: what it shows along
its time, and what it shows of the cursor. The kernel then draws the lane,
and a move of the cursor asks the Lua code only for what the lane shows of
the cursor. The phoneme row of a sung clip, its note line and the lane of a
parameter work this way, and the line of the pitch that a singer sang goes
to the kernel with the notes, so a move in a sung clip stays a small frame.

The types of these values are in the crate `paw-scene`, beside the
types of the scene, because a description, the marks of a layer and a
surface that a view draws itself all end up as a scene. `paw-scene` also
builds for WebAssembly, so an extension written for WebAssembly can make
the same values as a Lua extension.

A node of a surface can name a highlight group in place of colors, as the
graph view does for its cards and wires. The kernel finds the colors of
the group each time it draws the surface, so a change of the theme or of
the terminal colors shows at once, and the view does not make its surface
again. A scene that goes to a frontend has the colors in each node, so a
frontend never needs the highlight groups of the kernel.

## What is not yet a scene

Most views come from scenes, e.g., the arrange view, the mixer, the piano
roll, the devices view and the drum grid. The arrange view's timeline is a
plane of beats along and the view's lines down. It uses lines and not
parts, because a take lane and an automation lane have heights of their
own, and because a drag of a clip goes across all of them in one domain.
[Limits](../reference/limits.md) has the current list.

## Why the window looks as it does

The surfaces of the window are neutral, and a color always tells a state.
Blue is the selection, red is record, and the part's own color is only on
what belongs to the part. When each color has one meaning, you find the
state of a project fast. The colors are in [The graphical
window](../reference/window.md#colors-and-fonts).

The fonts are built into the program, so the window looks the same on all
machines. The window draws only when something changes, so it costs
nothing at rest, also on a machine without a graphics card.
