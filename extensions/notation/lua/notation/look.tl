--- The options of the look of a printed score: its sizes, its distances and
--- its letters, one row each. `notation.style` gives each row a value for
--- the score and for each part, the engraver and the pages read the
--- values, and `:score.style` shows the rows as text. The thickness of
--- lines comes from the music font.

--- What a value counts: `mm` on paper, `spaces` (staff spaces: a staff is
--- four high), `times` (a part of the full size), or `word`, one of the
--- `choices`.
local enum Unit
  "mm"
  "spaces"
  "times"
  "word"
end

local type Value = number | string

--- One option. `about` says what it is, and `value` is paw's own.
local record Option
  --- Its name in the text of a style: `staff-size`.
  key: string
  --- Its name in the values that the engraver reads: `staff_size`.
  name: string
  group: string
  value: Value
  unit: Unit
  about: string
  --- What `+` adds.
  step: number
  least: number
  most: number
  --- The words that it takes, besides a number when its unit counts.
  choices: {string}
  --- It is of one sheet of paper: a part does not take it from the score.
  sheet: boolean
  --- It changes how the notes of a bar are drawn, and not only their places
  --- or what is around them.
  ink: boolean
end

local record M
  type Option = Option
  type Unit = Unit
  type Value = Value
  options: {Option}
  --- The names of the groups, in the order of the options.
  groups: {string}
  --- The option of a key, or nil.
  find: function(key: string): Option
end

local STEPS: {Unit: number} = {mm = 0.5, spaces = 0.1, times = 0.05}
local MOST: {Unit: number} = {mm = 100, spaces = 40, times = 10}

--- The letters that a text can have.
local LETTERS: {string} = {"roman", "italic", "bold", "bold-italic"}

local function letters(key: string, value: string, about: string): Option
  return {key = key, value = value, unit = "word", about = about, choices = LETTERS}
end

--- The options of one heading of the text.
local record Group
  title: string
  options: {Option}
end

local rows: {Group} = {
  {
    title = "Page",
    options = {
      {
        key = "paper", value = "a4", unit = "word", about = "The paper", choices = {"a4", "letter", "a3"}, sheet = true
      },
      {
        key = "staff-size",
        value = "auto",
        unit = "mm",
        about = "The height of a staff. `auto` is the largest one, up to 7 mm, that the tallest system fits the page with",
        least = 2,
        most = 20,
        choices = {"auto"},
        sheet = true,
      },
      {
        key = "smallest-staff-size",
        value = 3.5,
        unit = "mm",
        about = "Under this size, paw says that the staves are too small to read",
        least = 2,
        most = 20,
        sheet = true,
      },
      {key = "page-margin", value = 13, unit = "mm", about = "The margin on each side of a page", most = 60},
      {key = "page-header", value = 10, unit = "spaces", about = "The room for the title on the first page"},
      {
        key = "page-fill",
        value = 0.55,
        unit = "times",
        about = "How full a page is before its systems are spread over it",
        most = 1,
      },
      {
        key = "staff-spread",
        value = 4,
        unit = "spaces",
        about = "The most room that a page adds between two staves to fill itself",
      },
      {
        key = "system-spread",
        value = 3,
        unit = "times",
        about = "How much more of that room goes between two systems",
        least = 1,
      },
    },
  },
  {
    title = "Staves and systems",
    options = {
      {key = "staff-distance", value = 3.5, unit = "spaces", about = "The least room between two staves"},
      {
        key = "staff-clearance",
        value = 1.0,
        unit = "spaces",
        about = "The least room between what is written on two staves",
      },
      {
        key = "family-distance",
        value = 1.5,
        unit = "spaces",
        about = "More room between two families of instruments, such as the brass and the strings",
      },
      {
        key = "tight-staff-distance",
        value = 2.0,
        unit = "spaces",
        about = "As `staff-distance`, for a system that is too tall for the page: the staves move together before they get smaller",
      },
      {
        key = "tight-staff-clearance",
        value = 0.4,
        unit = "spaces",
        about = "As `staff-clearance`, for a system that is too tall for the page",
      },
      {key = "system-top", value = 2.5, unit = "spaces", about = "The least room over the first staff of a system"},
      {
        key = "system-top-clearance",
        value = 0.6,
        unit = "spaces",
        about = "The least room over what is written on the first staff",
      },
      {key = "system-foot", value = 2, unit = "spaces", about = "The least room under the last staff of a system"},
      {
        key = "system-foot-clearance",
        value = 1,
        unit = "spaces",
        about = "The least room under what is written on the last staff",
      },
    },
  },
  {
    title = "Bars and notes",
    options = {
      {
        key = "note-spacing",
        value = 3.5,
        unit = "spaces",
        about = "The room of a quarter note, before its line is stretched to the width of the page",
        least = 1,
      },
      {
        key = "note-spacing-ratio",
        value = 1.45,
        unit = "times",
        about = "How much more room a note takes that is twice as long",
        least = 1,
        most = 2,
      },
      {
        key = "note-clearance",
        value = 0.35,
        unit = "spaces",
        about = "The least room between a note and the signs of the next one",
      },
      {key = "bar-start", value = 1.5, unit = "spaces", about = "From a barline to the first note"},
      {key = "bar-end", value = 0.9, unit = "spaces", about = "From the last note's room to the barline"},
      {
        key = "sign-distance",
        value = 0.6,
        unit = "spaces",
        about = "Between a clef, a key signature and a time signature",
      },
      {
        key = "key-sign-distance",
        value = 0.12,
        unit = "spaces",
        about = "Between the sharps or flats of a key signature",
        step = 0.02,
      },
      {
        key = "repeat-distance",
        value = 0.9,
        unit = "spaces",
        about = "From the dots of a repeat to the note after them",
      },
      {
        key = "voice-distance",
        value = 0.15,
        unit = "spaces",
        about = "Between the heads of two voices that cannot share a place",
        step = 0.05,
        ink = true,
      },
      {
        key = "stem-length",
        value = 3.5,
        unit = "spaces",
        about = "The stem of a note with no beam and at most one flag",
        least = 1,
        ink = true,
      },
      {
        key = "dot-distance",
        value = 0.35,
        unit = "spaces",
        about = "From the head of a note to its dot",
        step = 0.05,
        ink = true,
      },
      {key = "cue-size", value = 0.7, unit = "times", about = "Cue notes", least = 0.3, most = 1, ink = true},
      {key = "grace-size", value = 0.66, unit = "times", about = "Grace notes", least = 0.3, most = 1, ink = true},
      {key = "clef-change-size", value = 0.75, unit = "times", about = "A clef inside a line", least = 0.3, most = 1},
      {key = "ending-height", value = 2, unit = "spaces", about = "The hooks of an ending"},
    },
  },
  {
    title = "Letters",
    options = {
      {
        key = "text-face",
        value = "serif",
        unit = "word",
        about = "The face of the text: serif as in a printed score, or the sans face of the screen",
        choices = {"serif", "sans"},
      },
      {key = "title-size", value = 4, unit = "spaces", about = "The title"},
      letters("title-letters", "bold", "The title"),
      {key = "subtitle-size", value = 2.4, unit = "spaces", about = "The subtitle"},
      letters("subtitle-letters", "roman", "The subtitle"),
      {
        key = "composer-size",
        value = 2,
        unit = "spaces",
        about = "The composer, the author of the words, the arranger and the dedication",
      },
      letters("composer-letters", "roman", "The composer, the author of the words and the arranger"),
      {key = "copyright-size", value = 1.5, unit = "spaces", about = "The copyright at the foot of the first page"},
      {key = "part-name-size", value = 2.2, unit = "spaces", about = "The instrument at the head of a part"},
      letters("part-name-letters", "bold", "The instrument at the head of a part"),
      {key = "page-number-size", value = 1.8, unit = "spaces", about = "The page numbers"},
      {key = "bar-number-size", value = 1.5, unit = "spaces", about = "The bar numbers"},
      letters("bar-number-letters", "italic", "The bar numbers"),
      {key = "instrument-name-size", value = 1.9, unit = "spaces", about = "The names at the left of a system"},
      letters("instrument-name-letters", "roman", "The names at the left of a system"),
      {key = "tempo-size", value = 2.2, unit = "spaces", about = "The words of a tempo mark"},
      letters("tempo-letters", "bold", "The words of a tempo mark"),
      {key = "tempo-note-size", value = 0.6, unit = "times", about = "The note of a metronome mark"},
      {key = "expression-size", value = 1.9, unit = "spaces", about = "Expression and stage directions"},
      letters("expression-letters", "italic", "Expression and stage directions"),
      {key = "technique-size", value = 1.9, unit = "spaces", about = "Playing techniques"},
      letters("technique-letters", "roman", "Playing techniques"),
      {key = "glissando-size", value = 1.7, unit = "spaces", about = "The word along a glissando"},
      letters("glissando-letters", "italic", "The word along a glissando"),
      {key = "dynamic-size", value = 1.9, unit = "spaces", about = "A dynamic that is written as a word"},
      {key = "subito-size", value = 1.7, unit = "spaces", about = "The word subito after a dynamic"},
      {key = "finger-size", value = 1.4, unit = "spaces", about = "The numbers of the fingers"},
      {key = "chord-size", value = 2.1, unit = "spaces", about = "Chord symbols"},
      letters("chord-letters", "roman", "Chord symbols"),
      {key = "chord-distance", value = 0.8, unit = "spaces", about = "The least room between two chord symbols"},
      {key = "rehearsal-size", value = 2.2, unit = "spaces", about = "Rehearsal marks"},
      letters("rehearsal-letters", "bold", "Rehearsal marks"),
      {key = "ending-size", value = 1.7, unit = "spaces", about = "The number of an ending"},
    },
  },
  {
    title = "Lyrics",
    options = {
      {key = "lyric-size", value = 1.9, unit = "spaces", about = "Lyrics"},
      letters("lyric-letters", "roman", "Lyrics"),
      {key = "lyric-distance", value = 0.8, unit = "spaces", about = "The least room between two syllables"},
      {key = "hyphen-width", value = 0.6, unit = "spaces", about = "The hyphen between two syllables"},
      {key = "hyphen-distance", value = 9, unit = "spaces", about = "Between the hyphens of a long gap", least = 1},
      {
        key = "extender-thickness",
        value = 0.1,
        unit = "spaces",
        about = "The line after a syllable that holds over notes",
        step = 0.02,
      },
      {key = "extender-shortest", value = 0.8, unit = "spaces", about = "The shortest line after a syllable"},
    },
  },
}

M.options, M.groups = {}, {}
local by_key: {string: Option} = {}
for _, group in ipairs(rows) do
  M.groups[#M.groups + 1] = group.title
  for _, option in ipairs(group.options) do
    option.group = group.title
    option.name = option.key:gsub("-", "_")
    if option.unit ~= "word" then
      option.step = option.step or STEPS[option.unit]
      option.least = option.least or 0
      option.most = option.most or MOST[option.unit]
    end
    M.options[#M.options + 1] = option
    by_key[option.key] = option
  end
end

function M.find(key: string): Option
  return by_key[key]
end

return M
