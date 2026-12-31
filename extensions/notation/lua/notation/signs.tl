--- The signs of the score, a row for each (`notation.sign_table` tells what a
--- row holds). A new sign is a new row here, and no other edit.
---
--- Written in Teal (paw/lang.tl): paw compiles it as it loads.
local signs = require("notation.sign_table")
local type values = require("notation.sign_value")

--- The accidental of a trill, for the note that is played with the written one.
local ACCIDENTAL: values.Value = {
  kind = "word",
  what = "accidental",
  choices = {
    {word = "flat", also = {"b"}, glyph = "accidentalFlat", sign = "♭", ascii = "b", lily = "\\flat"},
    {
      word = "natural", also = {"n", "nat"}, glyph = "accidentalNatural", sign = "♮", ascii = "=", lily = "\\natural"
    },
    {word = "sharp", also = {"#"}, glyph = "accidentalSharp", sign = "♯", ascii = "#", lily = "\\sharp"},
  },
}

--- How many times as long as written a note with a pause lasts.
local function hold(usual: number): values.Value
  return {kind = "number", what = "times as long", least = 1, most = 8, step = 0.25, usual = usual}
end

-- On a note: how it is attacked and held --------------------------------------------------------

signs.DETACHED = "staccato"

signs.rows(
  {
    {
      name = "staccato",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"staccato", "stacc", "."},
      says = "staccato, short",
      ladder = "short",
      key = "g'",
      page = {at = "near", glyph = "articStaccato", order = 1},
      cell = {sign = "·", ascii = "."},
      xml = {parent = "articulations", element = "staccato"},
      lily = {after = "-."},
      plays = {way = "notes", gate = 0.5, first = 2},
    },
    {
      name = "spiccato",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"spiccato", "spicc", "stroke"},
      says = "spiccato, a short stroke of the bow",
      ladder = "short",
      page = {at = "near", glyph = "articStaccatissimoStroke", order = 1},
      cell = {sign = "ˈ", ascii = "'"},
      xml = {parent = "articulations", element = "spiccato"},
      lily = {after = "-!"},
      plays = {way = "notes", gate = 0.35, first = 2},
    },
    {
      name = "portato",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"portato", "mezzo staccato"},
      says = "portato, long notes with a small gap",
      ladder = "short",
      page = {at = "near", glyph = "articTenutoStaccato", order = 1},
      cell = {sign = "∸", ascii = "-."},
      xml = {parent = "articulations", element = "detached-legato"},
      lily = {after = "-_"},
      plays = {way = "notes", gate = 0.75, first = 2},
    },
    {
      name = "staccatissimo",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"staccatissimo", "wedge"},
      says = "staccatissimo, very short",
      ladder = "short",
      page = {at = "near", glyph = "articStaccatissimo", order = 1},
      cell = {sign = "▾", ascii = "v"},
      xml = {parent = "articulations", element = "staccatissimo"},
      lily = {after = "-!"},
      plays = {way = "notes", gate = 0.25, first = 1},
    },
    {
      name = "tenuto",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"tenuto", "ten", "-"},
      says = "tenuto, held to its full length",
      key = "g_",
      page = {at = "near", glyph = "articTenuto", order = 2},
      cell = {sign = "–", ascii = "_"},
      xml = {parent = "articulations", element = "tenuto"},
      lily = {after = "--"},
      plays = {way = "notes", gate = 1, first = 3},
    },
    {
      name = "soft_accent",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"soft accent", "<>"},
      says = "soft accent, a small swell",
      ladder = "accent",
      page = {at = "near", glyph = "articSoftAccent", outside = true, order = 3},
      cell = {sign = "◇", ascii = "<>"},
      xml = {parent = "articulations", element = "soft-accent"},
      lily = {after = "\\espressivo"},
      plays = {way = "notes", push = 10},
    },
    {
      name = "accent",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"accent", ">"},
      says = "accent, louder",
      ladder = "accent",
      key = "g>",
      page = {at = "near", glyph = "articAccent", outside = true, order = 3},
      cell = {sign = ">", ascii = ">"},
      xml = {parent = "articulations", element = "accent"},
      lily = {after = "->"},
      plays = {way = "notes", push = 20},
    },
    {
      name = "marcato",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"marcato", "marc", "^"},
      says = "marcato, a strong accent",
      ladder = "accent",
      key = "g^",
      page = {at = "near", glyph = "articMarcato", outside = true, order = 4},
      cell = {sign = "^", ascii = "^"},
      xml = {parent = "articulations", element = "strong-accent"},
      lily = {after = "-^"},
      plays = {way = "notes", push = 30},
    },
    {
      name = "unstress",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"unstress", "unstressed"},
      says = "unstressed, a weak syllable",
      ladder = "stress",
      page = {at = "near", glyph = "articUnstress", outside = true, order = 5},
      cell = {sign = "˘", ascii = "u"},
      xml = {parent = "articulations", element = "unstress"},
      plays = {way = "nothing"},
    },
    {
      name = "stress",
      form = "point",
      owner = "note",
      family = "articulation",
      words = {"stress", "stressed"},
      says = "stressed, a strong syllable",
      ladder = "stress",
      page = {at = "near", glyph = "articStress", outside = true, order = 5},
      cell = {sign = "´", ascii = "/"},
      xml = {parent = "articulations", element = "stress"},
      plays = {way = "nothing"},
    },

    -- On a note: ornaments ---------------------------------------------------------------------------

    {
      name = "trill",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"tr", "trill"},
      says = "trill",
      ladder = "ornament",
      second = ACCIDENTAL,
      page = {at = "over", glyph = "ornamentTrill", order = 20},
      cell = {sign = "tr{2}", ascii = "tr{2}"},
      xml = {parent = "ornaments", element = "trill-mark", second = "accidental-mark"},
      lily = {after = "\\trill", after_second = '^\\markup { \\musicglyph "scripts.trill" \\raise #0.6 \\teeny {2} }'},
      plays = {way = "makes"},
    },
    {
      name = "mordent",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"mordent", "mord"},
      says = "mordent, the note below and back",
      ladder = "ornament",
      page = {at = "over", glyph = "ornamentMordent", order = 20},
      cell = {sign = "∿|", ascii = "~|"},
      xml = {parent = "ornaments", element = "mordent"},
      lily = {after = "\\mordent"},
      plays = {way = "makes"},
    },
    {
      name = "prall",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"prall", "inverted mordent", "short trill"},
      says = "inverted mordent, the note above and back",
      ladder = "ornament",
      page = {at = "over", glyph = "ornamentShortTrill", order = 20},
      cell = {sign = "∿", ascii = "~"},
      xml = {parent = "ornaments", element = "inverted-mordent"},
      lily = {after = "\\prall"},
      plays = {way = "makes"},
    },
    {
      name = "turn",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"turn"},
      says = "turn, the notes above and below",
      ladder = "ornament",
      page = {at = "over", glyph = "ornamentTurn", order = 20},
      cell = {sign = "∾", ascii = "S"},
      xml = {parent = "ornaments", element = "turn", near = {"delayed-turn"}},
      lily = {after = "\\turn"},
      plays = {way = "makes"},
    },
    {
      name = "turn_inverted",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"inverted turn"},
      says = "inverted turn, the notes below and above",
      ladder = "ornament",
      page = {at = "over", glyph = "ornamentTurnInverted", order = 20},
      cell = {sign = "∾|", ascii = "S|"},
      xml = {parent = "ornaments", element = "inverted-turn"},
      lily = {after = "\\reverseturn"},
      plays = {way = "makes"},
    },
    {
      name = "turn_up",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"vertical turn"},
      says = "vertical turn",
      ladder = "ornament",
      page = {at = "over", glyph = "ornamentTurnUp", order = 20},
      cell = {sign = "§", ascii = "$"},
      xml = {parent = "ornaments", element = "vertical-turn"},
      plays = {way = "makes"},
    },
    {
      name = "haydn",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"haydn"},
      says = "ornament of Haydn, between a turn and a mordent",
      ladder = "ornament",
      page = {at = "over", glyph = "ornamentHaydn", order = 20},
      cell = {sign = "∻", ascii = "-|-"},
      xml = {parent = "ornaments", element = "haydn"},
      lily = {after = "\\haydnturn"},
      plays = {way = "makes"},
    },
    {
      name = "tremolo",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"trem", "tremolo"},
      pattern = "^trem%s*([1-5])$",
      says = "tremolo, with 1 to 5 strokes",
      value = {kind = "number", what = "tremolo", least = 1, most = 5, usual = 3},
      page = {
        at = "stem",
        values = {"tremolo1", "tremolo2", "tremolo3", "tremolo4", "tremolo5"},
        order = 21,
      },
      cell = {sign = "≡{}", ascii = "/{}"},
      xml = {parent = "ornaments", element = "tremolo", attributes = 'type="single"', text = "{}", any = true},
      lily = {after = ":{}", strokes = true},
      plays = {way = "makes"},
    },

    -- On a note: a wait ------------------------------------------------------------------------------

    {
      name = "fermata_very_short",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"fermata very short"},
      says = "a very short pause",
      ladder = "fermata",
      second = hold(1.25),
      rest = true,
      page = {at = "over", glyph = "fermataVeryShortAbove", order = 40, late = true},
      cell = {sign = "∧∧", ascii = "AA"},
      xml = {parent = "notations", element = "fermata", text = "double-angled"},
      lily = {after = "\\veryshortfermata"},
      plays = {way = "tempo", by = "second", gate = 1, first = 4},
    },
    {
      name = "fermata_short",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"fermata short", "short fermata"},
      says = "a short pause",
      ladder = "fermata",
      second = hold(1.5),
      rest = true,
      page = {at = "over", glyph = "fermataShortAbove", order = 40, late = true},
      cell = {sign = "∧", ascii = "A"},
      xml = {parent = "notations", element = "fermata", text = "angled"},
      lily = {after = "\\shortfermata"},
      plays = {way = "tempo", by = "second", gate = 1, first = 4},
    },
    {
      name = "fermata",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"fermata", "pause"},
      says = "a pause, held",
      ladder = "fermata",
      second = hold(1.75),
      rest = true,
      page = {at = "over", glyph = "fermataAbove", order = 40, late = true},
      cell = {sign = "⌒", ascii = "U"},
      xml = {parent = "notations", element = "fermata", text = "", any = true},
      lily = {after = "\\fermata"},
      plays = {way = "tempo", by = "second", gate = 1, first = 4},
    },
    {
      name = "fermata_long",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"fermata long", "long fermata"},
      says = "a long pause",
      ladder = "fermata",
      second = hold(2.5),
      rest = true,
      page = {at = "over", glyph = "fermataLongAbove", order = 40, late = true},
      cell = {sign = "⊓", ascii = "M"},
      xml = {parent = "notations", element = "fermata", text = "square"},
      lily = {after = "\\longfermata"},
      plays = {way = "tempo", by = "second", gate = 1, first = 4},
    },
    {
      name = "fermata_very_long",
      form = "point",
      owner = "note",
      family = "ornament",
      words = {"fermata very long"},
      says = "a very long pause",
      ladder = "fermata",
      second = hold(3.5),
      rest = true,
      page = {at = "over", glyph = "fermataVeryLongAbove", order = 40, late = true},
      cell = {sign = "⊓⊓", ascii = "MM"},
      xml = {parent = "notations", element = "fermata", text = "double-square"},
      lily = {after = "\\verylongfermata"},
      plays = {way = "tempo", by = "second", gate = 1, first = 4},
    },
    {
      name = "breath",
      form = "point",
      owner = "note",
      family = "breath",
      words = {"breath", "breathe", ","},
      says = "a breath after the note",
      ladder = "breath",
      rest = true,
      page = {at = "gap", glyph = "breathMarkComma", late = true},
      cell = {sign = ",", ascii = ","},
      xml = {parent = "articulations", element = "breath-mark", text = "comma", any = true},
      lily = {later = "\\breathe"},
      plays = {way = "notes"},
    },
    {
      name = "caesura",
      form = "point",
      owner = "note",
      family = "breath",
      words = {"caesura", "railroad", "//"},
      says = "a caesura, a silence of all after the note",
      ladder = "breath",
      rest = true,
      page = {at = "gap", glyph = "caesura", late = true},
      cell = {sign = "//", ascii = "//"},
      xml = {parent = "articulations", element = "caesura", text = "normal", any = true},
      lily = {
        later = "\\once \\override BreathingSign.text = \\markup { \\musicglyph \"scripts.caesura.straight\" } \\breathe",
      },
      plays = {way = "tempo"},
    },

    -- On a note: bow, strings, tongue and mouth ------------------------------------------------------

    {
      name = "down_bow",
      form = "point",
      owner = "note",
      family = "bow",
      words = {"down", "down bow", "n"},
      says = "down bow",
      ladder = "bow",
      page = {at = "over", glyph = "stringsDownBow", order = 30},
      cell = {sign = "∏", ascii = "n"},
      xml = {parent = "technical", element = "down-bow"},
      lily = {after = "\\downbow"},
      plays = {way = "nothing"},
    },
    {
      name = "up_bow",
      form = "point",
      owner = "note",
      family = "bow",
      words = {"up", "up bow", "v"},
      says = "up bow",
      ladder = "bow",
      page = {at = "over", glyph = "stringsUpBow", order = 30},
      cell = {sign = "∨", ascii = "V"},
      xml = {parent = "technical", element = "up-bow"},
      lily = {after = "\\upbow"},
      plays = {way = "nothing"},
    },
    {
      name = "harmonic",
      form = "point",
      owner = "note",
      family = "string",
      words = {"harm", "harmonic", "o"},
      says = "natural harmonic",
      ladder = "touch",
      page = {at = "over", glyph = "stringsHarmonic", order = 25},
      cell = {sign = "○", ascii = "o"},
      xml = {parent = "technical", element = "harmonic", text = ""},
      lily = {after = "\\flageolet"},
      plays = {way = "articulation", articulation = "harmonic"},
    },
    {
      name = "open_string",
      form = "point",
      owner = "note",
      family = "string",
      words = {"open", "open string"},
      says = "open string",
      ladder = "touch",
      page = {at = "over", glyph = "stringsHarmonic", order = 25},
      cell = {sign = "0", ascii = "0"},
      xml = {parent = "technical", element = "open-string"},
      lily = {after = "\\open"},
      plays = {way = "nothing"},
    },
    {
      name = "thumb",
      form = "point",
      owner = "note",
      family = "string",
      words = {"thumb"},
      says = "thumb position",
      ladder = "touch",
      page = {at = "over", glyph = "stringsThumbPosition", order = 25},
      cell = {sign = "ϙ", ascii = "q"},
      xml = {parent = "technical", element = "thumb-position"},
      lily = {after = "\\thumb"},
      plays = {way = "nothing"},
    },
    {
      name = "snap",
      form = "point",
      owner = "note",
      family = "string",
      words = {"snap", "bartok"},
      says = "snap pizzicato, the string hits the board",
      page = {at = "over", glyph = "pluckedSnapPizzicatoAbove", order = 26},
      cell = {sign = "ⓧ", ascii = "@"},
      xml = {parent = "technical", element = "snap-pizzicato"},
      lily = {after = "\\snappizzicato"},
      plays = {way = "articulation", articulation = "snap pizzicato"},
    },
    {
      name = "stopped",
      form = "point",
      owner = "note",
      family = "string",
      words = {"stopped", "+", "left hand pizz"},
      says = "stopped (horn), or left hand pizzicato (strings)",
      page = {at = "over", glyph = "brassMuteClosed", order = 26},
      cell = {sign = "+", ascii = "+"},
      xml = {parent = "technical", element = "stopped"},
      lily = {after = "\\stopped"},
      plays = {way = "articulation", articulation = "stopped"},
    },
    {
      name = "finger",
      form = "point",
      owner = "note",
      family = "finger",
      words = {"finger"},
      pattern = "^f?%s*([0-5]+)$",
      says = "finger number, one for each note of a chord from the lowest: f3, f135",
      value = {kind = "number", what = "finger", least = 0, most = 5, usual = 1, digits = true},
      page = {at = "over", digits = "fingering", order = 10},
      cell = {sign = "{}", ascii = "{}"},
      xml = {parent = "technical", element = "fingering", text = "{}"},
      lily = {after = "-{}"},
      plays = {way = "nothing"},
    },
    {
      name = "string_number",
      form = "point",
      owner = "note",
      family = "finger",
      words = {"string"},
      pattern = "^s%a*%s*([1-9]+)$",
      says = "the string to play on, one for each note of a chord from the lowest: s1, s12",
      value = {kind = "number", what = "string", least = 1, most = 9, usual = 1, digits = true},
      page = {at = "over", digits = "guitarString", order = 11},
      cell = {sign = "({})", ascii = "({})"},
      xml = {parent = "technical", element = "string", text = "{}"},
      lily = {after = "\\{}"},
      plays = {way = "nothing"},
    },
    {
      name = "double_tongue",
      form = "point",
      owner = "note",
      family = "wind",
      words = {"double tongue", "tk"},
      says = "double tongue",
      ladder = "tongue",
      page = {at = "over", glyph = "doubleTongueAbove", order = 27},
      cell = {sign = "‥", ascii = ".."},
      xml = {parent = "technical", element = "double-tongue"},
      plays = {way = "articulation", articulation = "double tongue"},
    },
    {
      name = "triple_tongue",
      form = "point",
      owner = "note",
      family = "wind",
      words = {"triple tongue", "ttk"},
      says = "triple tongue",
      ladder = "tongue",
      page = {at = "over", glyph = "tripleTongueAbove", order = 27},
      cell = {sign = "…", ascii = "..."},
      xml = {parent = "technical", element = "triple-tongue"},
      plays = {way = "articulation", articulation = "triple tongue"},
    },
    {
      name = "fall",
      form = "point",
      owner = "note",
      family = "wind",
      words = {"fall", "falloff"},
      says = "fall, the pitch drops at the end",
      ladder = "leave",
      page = {at = "after", glyph = "brassFallLipShort", late = true},
      cell = {sign = "↘", ascii = "\\"},
      xml = {parent = "articulations", element = "falloff"},
      lily = {after = "\\bendAfter #-4 "},
      plays = {way = "articulation", articulation = "fall"},
    },
    {
      name = "doit",
      form = "point",
      owner = "note",
      family = "wind",
      words = {"doit"},
      says = "doit, the pitch rises at the end",
      ladder = "leave",
      page = {at = "after", glyph = "brassDoitShort", late = true},
      cell = {sign = "↗", ascii = "/"},
      xml = {parent = "articulations", element = "doit"},
      lily = {after = "\\bendAfter #4 "},
      plays = {way = "articulation", articulation = "doit"},
    },
    {
      name = "scoop",
      form = "point",
      owner = "note",
      family = "wind",
      words = {"scoop"},
      says = "scoop, up into the note",
      ladder = "arrive",
      page = {at = "before", glyph = "brassScoop"},
      cell = {sign = "↗", ascii = "/"},
      xml = {parent = "articulations", element = "scoop"},
      plays = {way = "articulation", articulation = "scoop"},
    },
    {
      name = "plop",
      form = "point",
      owner = "note",
      family = "wind",
      words = {"plop"},
      says = "plop, down into the note",
      ladder = "arrive",
      page = {at = "before", glyph = "brassPlop"},
      cell = {sign = "↘", ascii = "\\"},
      xml = {parent = "articulations", element = "plop"},
      plays = {way = "articulation", articulation = "plop"},
    },

    -- On a note: an arpeggio and heads ---------------------------------------------------------------

    {
      name = "arpeggio_down",
      form = "point",
      owner = "note",
      family = "arpeggio",
      words = {"arp down"},
      says = "arpeggio from the highest note down",
      ladder = "arpeggio",
      keep = {field = "arpeggio", value = "down"},
      page = {at = "roll", arrow = -1},
      cell = {sign = "┆", ascii = "S", stop = "v"},
      xml = {parent = "notations", element = "arpeggiate", attributes = 'direction="down"'},
      lily = {before = "\\arpeggioArrowDown ", after = "\\arpeggio"},
      plays = {way = "makes"},
    },
    {
      name = "arpeggio",
      form = "point",
      owner = "note",
      family = "arpeggio",
      words = {"arp", "arpeggio"},
      says = "arpeggio, from the lowest note up",
      ladder = "arpeggio",
      keep = {field = "arpeggio", value = "plain"},
      page = {at = "roll"},
      cell = {sign = "┆", ascii = "S"},
      xml = {parent = "notations", element = "arpeggiate"},
      lily = {before = "\\arpeggioNormal ", after = "\\arpeggio"},
      plays = {way = "makes"},
    },
    {
      name = "arpeggio_up",
      form = "point",
      owner = "note",
      family = "arpeggio",
      words = {"arp up"},
      says = "arpeggio from the lowest note up, with an arrow",
      ladder = "arpeggio",
      keep = {field = "arpeggio", value = "up"},
      page = {at = "roll", arrow = 1},
      cell = {sign = "┆", ascii = "S", stop = "^"},
      xml = {parent = "notations", element = "arpeggiate", attributes = 'direction="up"'},
      lily = {before = "\\arpeggioArrowUp ", after = "\\arpeggio"},
      plays = {way = "makes"},
    },
    {
      name = "arpeggio_bracket",
      form = "point",
      owner = "note",
      family = "arpeggio",
      words = {"arp bracket", "not arpeggiated"},
      says = "bracket, the notes at once and not one by one",
      ladder = "arpeggio",
      keep = {field = "arpeggio", value = "bracket"},
      page = {at = "roll", bracket = true},
      cell = {sign = "[", ascii = "["},
      xml = {
        parent = "notations",
        element = "non-arpeggiate",
        low = 'type="bottom"',
        high = 'type="top"',
      },
      lily = {before = "\\arpeggioBracket ", after = "\\arpeggio"},
      plays = {way = "nothing"},
    },
    {
      name = "head_x",
      form = "point",
      owner = "note",
      family = "head",
      words = {"x", "x head"},
      says = "x head, a sound with no clear pitch",
      ladder = "head",
      page = {at = "head", heads = {"noteheadXBlack", "noteheadXHalf", "noteheadXWhole"}},
      cell = {sign = "><", hollow = ")(", ascii = "xx", ascii_hollow = ")(", space = {"╲╱", "╱╲"}},
      xml = {parent = "note", element = "notehead", text = "x"},
      lily = {before = "\\once \\override NoteHead.style = #'cross "},
      plays = {way = "nothing"},
    },
    {
      name = "head_diamond",
      form = "point",
      owner = "note",
      family = "head",
      words = {"diamond", "diamond head"},
      says = "diamond head, where a finger touches for a harmonic",
      ladder = "head",
      page = {at = "head", heads = {"noteheadDiamondBlack", "noteheadDiamondHalf", "noteheadDiamondWhole"}},
      cell = {sign = "◆", hollow = "◇", ascii = "<#", ascii_hollow = "<>", space = {"╱╲", "╲╱"}},
      xml = {parent = "note", element = "notehead", text = "diamond"},
      lily = {before = "\\once \\override NoteHead.style = #'harmonic "},
      plays = {way = "nothing"},
    },
    {
      name = "head_slash",
      form = "point",
      owner = "note",
      family = "head",
      words = {"slash", "slash head"},
      says = "slash head, a rhythm with free notes",
      ladder = "head",
      page = {
        at = "head",
        heads = {"noteheadSlashHorizontalEnds", "noteheadSlashWhiteHalf", "noteheadSlashWhiteWhole"},
      },
      cell = {sign = "╱╱", ascii = "//", space = {" ╱", "╱ "}},
      xml = {parent = "note", element = "notehead", text = "slash"},
      lily = {before = "\\once \\override NoteHead.style = #'slash "},
      plays = {way = "nothing"},
    },
    {
      name = "head_triangle",
      form = "point",
      owner = "note",
      family = "head",
      words = {"triangle", "triangle head"},
      says = "triangle head, the highest note there is",
      ladder = "head",
      page = {
        at = "head",
        heads = {"noteheadTriangleUpBlack", "noteheadTriangleUpHalf", "noteheadTriangleUpWhole"},
      },
      cell = {sign = "▲", hollow = "△", ascii = "/\\", space = {"╱╲", "▔▔"}},
      xml = {parent = "note", element = "notehead", text = "triangle"},
      lily = {before = "\\once \\override NoteHead.style = #'triangle "},
      plays = {way = "nothing"},
    },
    {
      name = "head_circle_x",
      form = "point",
      owner = "note",
      family = "head",
      words = {"circle x", "circled x"},
      says = "x in a circle",
      ladder = "head",
      page = {at = "head", heads = {"noteheadCircleX", "noteheadCircleXHalf", "noteheadCircleXWhole"}},
      cell = {sign = "⊗", ascii = "%", space = {"╭x", "╰╯"}},
      xml = {parent = "note", element = "notehead", text = "circle-x"},
      lily = {before = "\\once \\override NoteHead.style = #'xcircle "},
      plays = {way = "nothing"},
    },
  }
)

-- Lines of a staff -------------------------------------------------------------------------------

--- An octave line: `octaves` higher than the notes are written.
local function octave_line(name: string, octaves: integer, words: {string}, says: string, glyph: string, lily: string)
  local up = octaves > 0
  local size = math.abs(octaves) == 1 and "8" or "15"
  signs.put(
    name,
    {
      form = "span",
      owner = "staff",
      family = "octave",
      words = words,
      says = says,
      ladder = "octave",
      mark = "line",
      octaves = octaves,
      page = {at = "line", glyph = glyph, stroke = "dashed", hook = true, side = up and "above" or "below"},
      cell = {
        sign = words[1],
        ascii = words[1],
        fill = "╌",
        stop = up and "┐" or "┘",
        ascii_fill = "-",
        ascii_stop = up and "." or "'",
      },
      xml = {
        parent = "direction",
        element = "octave-shift",
        attributes = string.format('type="%s" size="%s"', up and "down" or "up", size),
        stop = string.format('type="stop" size="%s"', size),
      },
      lily = {before = "\\ottava #" .. lily .. " ", stop_later = "\\ottava #0"},
      plays = {way = "nothing"},
    }
  )
end

octave_line(
  "quindicesima_bassa", -2, {"15mb", "-15"}, "sounds two octaves lower than written", "quindicesimaBassaMb", "-2"
)
octave_line("ottava_bassa", -1, {"8vb", "-8"}, "sounds an octave lower than written", "ottavaBassaVb", "-1")
octave_line("ottava", 1, {"8va", "8"}, "sounds an octave higher than written", "ottavaAlta", "1")
octave_line("quindicesima", 2, {"15ma", "15"}, "sounds two octaves higher than written", "quindicesimaAlta", "2")

signs.rows(
  {
    {
      name = "pedal",
      form = "span",
      owner = "staff",
      family = "pedal",
      words = {"ped", "pedal"},
      says = "sustain pedal, down to the end of the line",
      mark = "line",
      page = {
        at = "line",
        over_bar = true,
        order = 35,
        glyph = "keyboardPedalPed",
        stop = "keyboardPedalUp",
        stroke = "none",
        side = "below",
      },
      cell = {sign = "Ped.", ascii = "Ped.", fill = "_", stop = "*", ascii_fill = "_", ascii_stop = "*"},
      xml = {
        parent = "direction",
        element = "pedal",
        attributes = 'type="start" line="no" sign="yes"',
        any = true,
        stop = 'type="stop" line="no" sign="yes"',
      },
      lily = {
        before = "\\set Staff.pedalSustainStyle = #'text ",
        after = "\\sustainOn",
        stop_after = "\\sustainOff",
      },
      plays = {way = "controller", controller = 64},
    },
    {
      name = "pedal_line",
      form = "span",
      owner = "staff",
      family = "pedal",
      words = {"ped line", "pedal line"},
      says = "sustain pedal, drawn as a bracket",
      mark = "line",
      page = {
        at = "line",
        glyph = "keyboardPedalPed",
        stroke = "solid",
        hook = true,
        over_bar = true,
        order = 35,
        side = "below",
      },
      cell = {sign = "Ped.", ascii = "Ped.", fill = "─", stop = "┘", ascii_fill = "-", ascii_stop = "'"},
      xml = {
        parent = "direction",
        element = "pedal",
        attributes = 'type="start" line="yes" sign="yes"',
        stop = 'type="stop" line="yes" sign="yes"',
      },
      lily = {
        before = "\\set Staff.pedalSustainStyle = #'mixed ",
        after = "\\sustainOn",
        stop_after = "\\sustainOff",
      },
      plays = {way = "controller", controller = 64},
    },
    {
      name = "pedal_bracket",
      form = "span",
      owner = "staff",
      family = "pedal",
      words = {"ped bracket", "pedal bracket"},
      says = "sustain pedal, drawn as a bracket with no word",
      mark = "line",
      page = {at = "line", stroke = "solid", hook = true, over_bar = true, order = 35, side = "below"},
      cell = {sign = "└", ascii = "|", fill = "─", stop = "┘", ascii_fill = "_", ascii_stop = "|"},
      xml = {
        parent = "direction",
        element = "pedal",
        attributes = 'type="start" line="yes" sign="no"',
        stop = 'type="stop" line="yes" sign="no"',
      },
      lily = {
        before = "\\set Staff.pedalSustainStyle = #'bracket ",
        after = "\\sustainOn",
        stop_after = "\\sustainOff",
      },
      plays = {way = "controller", controller = 64},
    },
    {
      name = "trill_line",
      form = "span",
      owner = "staff",
      family = "ornament",
      words = {"tr~", "trill line"},
      says = "trill, with a wave to the end of the line",
      mark = "line",
      page = {at = "line", glyph = "ornamentTrill", stroke = "wiggle", side = "above"},
      second = ACCIDENTAL,
      cell = {sign = "tr{2}", ascii = "tr{2}", fill = "~", stop = "~", ascii_fill = "~", ascii_stop = "~"},
      xml = {
        parent = "ornaments",
        element = "wavy-line",
        attributes = 'type="start"',
        stop = 'type="stop"',
        with = "trill-mark",
        second = "accidental-mark",
      },
      lily = {
        after = "\\startTrillSpan",
        after_second = "^\\markup { \\teeny {2} } \\startTrillSpan",
        stop_after = "\\stopTrillSpan",
      },
      plays = {way = "makes"},
    },
    {
      name = "glissando",
      form = "span",
      owner = "staff",
      family = "glissando",
      words = {"gliss", "glissando"},
      says = "glissando, a wave from note to note",
      ladder = "glissando",
      mark = "line",
      page = {at = "slope", text = "gliss.", stroke = "wiggle"},
      cell = {sign = "", ascii = "", fill = "~", ascii_fill = "~"},
      xml = {
        parent = "notations",
        element = "glissando",
        attributes = 'type="start" line-type="wavy"',
        stop = 'type="stop" line-type="wavy"',
        text = "gliss.",
      },
      lily = {before = "\\once \\override Glissando.style = #'zigzag ", after = "\\glissando"},
      plays = {way = "makes"},
    },
    {
      name = "portamento",
      form = "span",
      owner = "staff",
      family = "glissando",
      words = {"slide", "port", "portamento"},
      says = "slide, a straight line from note to note",
      ladder = "glissando",
      mark = "line",
      page = {at = "slope", stroke = "solid"},
      cell = {sign = "", ascii = "", fill = "╱", ascii_fill = "/"},
      xml = {
        parent = "notations",
        element = "slide",
        attributes = 'type="start" line-type="solid"',
        stop = 'type="stop" line-type="solid"',
      },
      lily = {after = "\\glissando"},
      plays = {way = "makes"},
    },
    {
      name = "dim",
      form = "span",
      owner = "staff",
      family = "hairpin",
      words = {">", "dim", "diminuendo", "decresc"},
      says = "diminuendo to the next dynamic",
      ladder = "hairpin",
      mark = "hairpin",
      page = {at = "dynamic", side = "below"},
      cell = {sign = "", ascii = "", fill = "─", stop = ">", ascii_fill = "-", ascii_stop = ">"},
      xml = {parent = "direction", element = "wedge", attributes = 'type="diminuendo"', stop = 'type="stop"'},
      lily = {after = "\\>", stop_after = "\\!"},
      plays = {way = "curve"},
    },
    {
      name = "cresc",
      form = "span",
      owner = "staff",
      family = "hairpin",
      words = {"<", "cresc", "crescendo"},
      says = "crescendo to the next dynamic",
      ladder = "hairpin",
      mark = "hairpin",
      page = {at = "dynamic", side = "below"},
      cell = {sign = "<", ascii = "<", fill = "─", stop = "─", ascii_fill = "-", ascii_stop = "-"},
      xml = {parent = "direction", element = "wedge", attributes = 'type="crescendo"', stop = 'type="stop"'},
      lily = {after = "\\<", stop_after = "\\!"},
      plays = {way = "curve"},
    },
    {
      name = "slur",
      form = "span",
      owner = "staff",
      family = "slur",
      words = {"slur", "("},
      says = "slur, the notes joined in one breath or bow",
      mark = "slur",
      page = {at = "slur"},
      cell = {sign = "╭", ascii = "/", fill = "─", stop = "╮", ascii_fill = "~", ascii_stop = "\\"},
      xml = {parent = "notations", element = "slur", attributes = 'type="start"', stop = 'type="stop"'},
      lily = {after = "(", stop_after = ")"},
      plays = {way = "nothing"},
    },
  }
)

-- Dynamics ---------------------------------------------------------------------------------------

--- A dynamic: what it does to the notes from here on, or to those at its beat.
--- With `script`, LilyPond has no word for it.
local function dynamic(name: string, says: string, glyph: string, plays: signs.Plays, script?: boolean)
  signs.put(
    name,
    {
      form = "point",
      owner = "staff",
      family = "dynamic",
      words = {name},
      says = says,
      ladder = plays.level and "dynamic" or "sudden dynamic",
      mark = "dynamic",
      page = {at = "dynamic", glyph = glyph, side = "below"},
      cell = {sign = name, ascii = name},
      xml = {parent = "dynamics", element = name},
      lily = {after = script and '-#(make-dynamic-script "' .. name .. '")' or "\\" .. name},
      plays = plays,
    }
  )
end

dynamic("pppppp", "as soft as can be", "dynamicPPPPPP", {way = "notes", level = 6}, true)
dynamic("ppppp", "nearly nothing", "dynamicPPPPP", {way = "notes", level = 10})
dynamic("pppp", "extremely soft", "dynamicPPPP", {way = "notes", level = 16})
dynamic("ppp", "very very soft", "dynamicPPP", {way = "notes", level = 25})
dynamic("pp", "very soft", "dynamicPP", {way = "notes", level = 38})
dynamic("p", "soft", "dynamicPiano", {way = "notes", level = 52})
dynamic("mp", "moderately soft", "dynamicMP", {way = "notes", level = 66})
dynamic("mf", "moderately loud", "dynamicMF", {way = "notes", level = 80})
dynamic("f", "loud", "dynamicForte", {way = "notes", level = 96})
dynamic("ff", "very loud", "dynamicFF", {way = "notes", level = 112})
dynamic("fff", "very very loud", "dynamicFFF", {way = "notes", level = 124})
dynamic("ffff", "extremely loud", "dynamicFFFF", {way = "notes", level = 127})
dynamic("fffff", "louder still", "dynamicFFFFF", {way = "notes", level = 127})
dynamic("ffffff", "as loud as can be", "dynamicFFFFFF", {way = "notes", level = 127}, true)
dynamic("rf", "reinforced", "dynamicRinforzando1", {way = "notes", add = 18}, true)
dynamic("rfz", "reinforced", "dynamicRinforzando2", {way = "notes", add = 18})
dynamic("fz", "forced", "dynamicForzando", {way = "notes", add = 24})
dynamic("sf", "a sudden accent", "dynamicSforzando1", {way = "notes", add = 24})
dynamic("sfz", "a sudden accent", "dynamicSforzato", {way = "notes", add = 30})
dynamic("sffz", "a strong sudden accent", "dynamicSforzatoFF", {way = "notes", add = 36}, true)
dynamic("fp", "loud, then at once soft", "dynamicFortePiano", {way = "curve", moment = 96, after = "p"})
dynamic("pf", "soft, then at once loud", "dynamicPF", {way = "curve", moment = 52, after = "f"}, true)
dynamic("sfp", "accent, then at once soft", "dynamicSforzandoPiano", {way = "curve", add = 30, after = "p"})
dynamic(
  "sfpp", "accent, then at once very soft", "dynamicSforzandoPianissimo", {way = "curve", add = 30, after = "pp"}, true
)
dynamic("sfzp", "accent, then at once soft", "dynamicSforzatoPiano", {way = "curve", add = 30, after = "p"}, true)
signs.rows(
  {
    {
      name = "niente",
      form = "point",
      owner = "staff",
      family = "dynamic",
      words = {"niente", "n"},
      says = "nothing, silence",
      mark = "dynamic",
      page = {at = "dynamic", glyph = "dynamicNiente", side = "below"},
      cell = {sign = "niente", ascii = "niente"},
      xml = {parent = "dynamics", element = "n", also = {"niente"}},
      lily = {after = '_\\markup { \\italic "niente" }'},
      plays = {way = "notes", level = 8, silence = true},
    },
  }
)

-- Playing techniques -----------------------------------------------------------------------------

--- A technique: its words over the staff, which hold until the next one.
local function technique(name: string, text: string, says: string, plays: signs.Plays, more?: {string})
  local words = {text}
  for _, word in ipairs(more or {}) do
    words[#words + 1] = word
  end
  signs.put(
    name,
    {
      form = "point",
      owner = "staff",
      family = "technique",
      words = words,
      says = says,
      mark = "technique",
      text = text,
      page = {at = "words", text = text, side = "above"},
      cell = {sign = text, ascii = text:gsub("é", "e")},
      xml = {parent = "words", element = "words", text = text},
      lily = {after = '^\\markup { \\italic "' .. text .. '" }'},
      plays = plays,
    }
  )
end

local function sets(articulation: string): signs.Plays
  return {way = "articulation", articulation = articulation}
end
local WRITTEN: signs.Plays = {way = "nothing"}

technique("pizzicato", "pizz.", "plucked", sets("pizzicato"), {"pizzicato"})
technique("arco", "arco", "with the bow again", sets("arco"))
technique("with_mute", "con sord.", "with the mute", sets("mute"), {"con sordino"})
technique("without_mute", "senza sord.", "the mute off", sets("no mute"), {"senza sordino"})
technique("bowed_tremolo", "trem.", "tremolo, fast strokes of the bow", sets("tremolo"))
technique("harmonics", "harm.", "harmonics from here on", sets("harmonic"), {"harmonics"})
technique("col_legno", "col legno", "with the wood of the bow", sets("col legno"))
technique("at_the_bridge", "sul pont.", "near the bridge, a glassy sound", sets("sul ponticello"), {"sul ponticello"})
technique("on_the_board", "sul tasto", "over the fingerboard, a soft sound", sets("sul tasto"))
technique("ordinary", "ord.", "the usual way of playing again", sets("ordinary"), {"ordinario"})
technique("ring", "l.v.", "let it ring", WRITTEN, {"laissez vibrer"})
technique("palm_mute", "palm mute", "the palm damps the strings", sets("palm mute"), {"p.m."})
technique("let_ring", "let ring", "the notes ring on", WRITTEN)
technique("muted", "mute", "muted", sets("mute"))
technique("not_muted", "open", "not muted", sets("open"))
technique("joined", "legato", "the notes joined", sets("legato"))
technique("no_vibrato", "non vib.", "without vibrato", sets("no vibrato"), {"senza vib."})
technique("vibrato", "vib.", "with vibrato", sets("vibrato"), {"vibrato"})
technique("flute_like", "flaut.", "a light bow over the board, like a flute", sets("flautando"), {"flautando"})
technique("separate_bows", "détaché", "a bow for each note", sets("detache"), {"detache"})
technique("flutter", "flz.", "flutter tongue", sets("flutter tongue"), {"flutter", "frull."})
technique("divided", "div.", "the players divide the notes", WRITTEN, {"divisi"})
technique("in_unison", "unis.", "the players play the same notes again", WRITTEN, {"unisono"})
technique("one_string", "una corda", "the soft pedal down", sets("una corda"), {"u.c."})
technique("three_strings", "tre corde", "the soft pedal up", sets("tre corde"), {"t.c."})

return signs
