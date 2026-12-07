# About derived lanes and rendering

A part holds lanes, and most lanes hold what you played, recorded or
typed. paw calls them source lanes and treats them as the truth of the
project. A derived lane holds what a producer made from other lanes, for
example chord voicings made from a melody or a sung line made from notes
and lyrics. Below is why paw keeps derived results the way it
does, and why it never makes them again on its own.

## A derived take keeps a recipe and its result

When a producer runs, paw keeps both what it made and how it made it.
The result is a derived take of a clip, and the take keeps its
provenance: the producer and its version, the values that it got, the
clips that it read, a hash of what those clips held then, and a seed.
The project plays the result that it kept, so a song opens and plays the
same on a computer that doesn't have the producer, or on a newer version
of paw. The recipe is there so that paw can tell you when the result is
out of date and run the producer again when you ask.

A store wire in the part graph, such as `#p1 => "Voicing"`, says which
lane keeps the result of a producer. The part graph is the same text
that paw saves in the `devices.chain` file of the part, so the wiring of
a derived lane is in the project, next to the routing of the part, and
you can read and edit it as text.

## Nothing runs by itself

A producer can be slow, it can depend on a program outside paw, and it
can give a different result with a different seed. If paw ran producers
whenever a source changed, an edit of one note could start minutes of
work, change notes that you were listening to, and fill the undo history
with steps that you didn't make. paw does the opposite. When a source
changes, the derived lane only shows that it's stale, with `!` in its
head and a line in `K`, and it goes on playing what it kept. You decide
when to run `:lane.derive`.

A run adds a new derived take and keeps the old one. You can compare
the two with `)t` and `(t`, and one `u` takes the run away, as with any
other action.

## Render turns a result into something you own

A derived take can't be edited, because an edit would no longer match
its recipe, and the next run would throw the edit away without a word.
When you want to change what a producer made, `:lane.render` makes a
source take from it. The source take is yours to edit, and it keeps a
record of the producer that it came from, so you can still see where the
notes started. `:lane.detach` goes one step further: it removes the
store wire, so the producer never feeds the lane again, and the lane
becomes an ordinary source lane.

The same word is used for a render of the song to a sound file, because
both turn something that paw computes into data that stays. `paw.render`
with a path writes a file, and with a clip, a lane or a node of the part
graph it makes source takes in the project. [Takes](../reference/takes.md#derived-lanes)
gives each form, and
[How to derive a lane and render it](../how-to/derive-a-lane-and-render-it.md)
gives the steps.
