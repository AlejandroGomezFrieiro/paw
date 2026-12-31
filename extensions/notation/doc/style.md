# notation: the style of a score

<!-- tags: notation-style -->

The style of a score is a list of options: the paper, the height of a staff,
the distances and the letters. You edit it as text, or change one option with
a command. The style changes the engraved pages, in the page view and in an
export, and never the notes.

## The style as text

<!-- tags: score.style -->

| Command | Key | Opens |
| --- | --- | --- |
| `:score.style` | | the style of the score, and the texts of its first page |
| `:staff.style` | `\Py` | the style of the part shown, or of the part of the open clip; in the score, `\Py` opens the style of the score |
| `:staff.style all` | | the style of every printed part |

Each line is an option, its value and what it is. A line whose value is yours
also says what the value would be without yours:

```text
# Page
paper                   = a4          # The paper
staff-size              = 6 mm        # else auto. The height of a staff. ...
smallest-staff-size     = 3.5 mm      # Under this size, paw says that the staves are too small to read
```

The text is a normal text buffer, so every key and Ex command of a
[text buffer](../../../docs/reference/lists-edited-as-text.md) works in it.
It also has these keys:

| Key | Effect |
| --- | --- |
| `+` `-`, `Ctrl-a` `Ctrl-x` | the next, previous value: a step of the number, or the next word. A count takes that many steps, and a visual selection changes each option in it |
| `K` | the option under the cursor: what it is, the values that it takes, where its value comes from, and its command |
| `Tab` in insert mode | completes the name of an option, or its value after `=` |
| `:w` | applies the text as one undo step |
| `u`, `Ctrl-r` | undo, redo: first the changes of the text, then the changes of the project |

While the text has no change that waits for `:w`, `+` and `-` change the
song at once, so you see the page change at each press. On a long score the
old pages stay for a moment while paw lays the new ones, and no key waits for
them. When
the text has a change that waits, `+` and `-` change only the text.

The options change the printed page, and the page that a terminal with
pictures or the window draws. A staff in cells looks the same with each of
them. So the message of a change says what it did to the pages, as soon as they
are laid: `the score: staff-size 6 mm · 1 page, 4 to 5 bars a line`. When a
staff cannot be as high as you ask, the message says `does not fit` and the
height that it has.

From `auto`, `+` and `-` start from the height that the
staff has. From a height that did not fit, `-` starts there too, and `+` adds
to the height that you asked for. In a long score whose pages are not laid yet,
the first change of `auto` starts from 7 mm. The message of `u` gives the value
after the undo: `undid Style: the score: staff-size 6.5 mm; now staff-size 6
mm`.

A line that paw can't read stops `:w`. The cursor goes to the line, the
message says what the option takes, and nothing changes. When you delete the
line of an option, the option goes back to the value that it would have without
yours. A `#` starts a comment, except in the texts of the first page, where the
whole line is the text.

## One option at a time

`:score.style` and `:staff.style` take options as `:set` does. A line of
several options changes all of them as one undo step, or none when one of them
is wrong.

| Command | Effect |
| --- | --- |
| `:score.style staff-size=6 paper=a3` | sets options |
| `:score.style staff-size+=0.5` | adds to a number (`-=` takes away) |
| `:score.style staff-size&` | takes your value away |
| `:score.style all&` | takes every value of yours away |
| `:score.style staff-size` | shows a value |

`:staff.style staff-size=8` does the same for the part shown, and
`:staff.style all staff-size=8` for every printed part.

## Where a value comes from

An option has the value of the nearest place that gives it one:

1. The part itself (`:staff.style`), for a printed part.
2. Every printed part (`:staff.style all`), for a printed part.
3. The song (`:score.style`).
4. Your style for every song, which the option `notation_style` names.
5. The value of paw.

The paper, the height of a staff and the smallest height are of one sheet of
paper, so a printed part does not take them from the score. A score on A3
paper with small staves has parts on A4 paper with staves of 7 mm.

## Options

`:score.style` lists every option with its value. The options of the page are
these:

| Option | Default | What it is |
| --- | --- | --- |
| `paper` | `a4` | `a4`, `letter` or `a3` |
| `staff-size` | `auto` | the height of a staff in millimeters; `auto` is the largest one, up to 7 mm, that the tallest system fits the page with |
| `smallest-staff-size` | 3.5 mm | under this size, paw says that the staves are too small to read |
| `page-margin` | 13 mm | the margin on each side |
| `page-header` | 10 spaces | the room for the title on the first page |
| `page-fill` | 0.55 | how full a page is before its systems are spread over it |
| `staff-spread`, `system-spread` | 4 spaces, 3 times | the most room that a full page adds between two staves, and how much more of it goes between two systems |
| `staff-distance`, `family-distance` | 3.5 and 1.5 spaces | the least room between two staves, and what two families of instruments have more |
| `tight-staff-distance` | 2 spaces | the least room between two staves of a system that is too tall for the page |
| `note-spacing` | 3.5 spaces | the room of a quarter note, before its line is stretched to the width of the page |
| `note-spacing-ratio` | 1.45 | how much more room a note takes that is twice as long |
| `text-face` | `serif` | `serif`, or `sans` for the face of the screen |

The other options are the distances between bars, notes, signs and syllables,
and the size and the letters of each kind of text. A size in spaces counts the
spaces of a staff, so it gets smaller with the staff. An option that ends in
`-letters` takes `roman`, `italic`, `bold` or `bold-italic`.

The serif face is Edwin, by MuseScore Limited, under the SIL Open Font
License. A character that it does not have comes from the sans face, the mono
face or the kana of Noto Sans CJK JP, in this order. A character that none of
them has, such as a Chinese character, a Korean syllable, an Arabic letter or an
emoji, is an empty box on the page. The message of the export, and of the page
when it draws the text, names the characters. The terminal draws the staff in cells with its own font, so it shows
italic and bold letters but not the face. The title of the page view names the
paper, the height of the staff and the face.

## The texts of the first page

| Command | Place on the page |
| --- | --- |
| `:score.title Sonata` | the title, in the middle (without it, the name of the project) |
| `:score.subtitle in A minor` | under the title |
| `:score.dedication To a friend` | over the title |
| `:score.composer Clara Schumann` | at the right |
| `:score.arranger arr. N. N.` | at the right, under the composer |
| `:score.lyricist Heinrich Heine` | at the left |
| `:score.copyright 2026 the publisher` | at the foot of the first page |

Without words, a command shows the text, and `off` takes it away. The first
lines of `:score.style` are the same texts.

A text that is too long for one line takes two. A text that is too long for
two lines gets smaller first, to 0.7 of its size, and then takes more lines.

The texts come from a MusicXML file that you open and go to one that you write.
They also go to the header of a LilyPond file. MuseScore 4 reads the arranger
and the dedication of a file into the lines of the composer and the
subtitle.

## Styles in files

| Command | Effect |
| --- | --- |
| `:score.style.save opera` | saves the style of the score and its parts in your folder of templates |
| `:score.style.save opera project` | saves it in the folder of the project |
| `:score.style.save! opera` | the same, in place of a style of that name |
| `:score.style.load opera` | gives the song a saved style in place of its own, as one undo step |

A style is a [template](../../../docs/reference/templates.md) of the kind
`notation.style`, so the file is in `templates/notation.style/`, and an
extension can bring styles of its own. The file holds only the values that
differ from the values of paw. Lines under `[parts]` are of every printed part,
and lines under `[part "Oboe"]` are of the part with that name:

```text
staff-size = 5 mm
paper = a3

[parts]
staff-size = 7.5 mm

[part "Oboe"]
staff-size = 8 mm
```

When several parts have one name, a number after the name says which one, in
the order of the song: `[part "Violin" 2]` is the second part with the name
Violin. Without a number, the lines are for each part of that name that has no
lines of its own. Write `\"` for a quote in a name and `\\` for a backslash.

To use a style in every song, name it in your configuration:

```lua
paw.opt.notation_style = "opera"
```

A value of the song wins over your style.
