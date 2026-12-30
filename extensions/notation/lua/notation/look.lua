--- The look of a printed score: its sizes and its distances, one row each,
--- with the name that a musician gives it, its value, its unit and what it
--- is. The engraver and the pages read `values`; the thickness of lines
--- comes from the music font. A unit is `mm` on paper, `spaces` (staff
--- spaces: a staff is four high), or `times` (a part of the full size).
local M = {}

M.rows = {
  { "staff_size", 7, "mm", "The height of a staff" },
  { "smallest_staff_size", 3.5, "mm", "The smallest staff that a tall system is made to fit with" },
  { "staff_size_step", 0.5, "mm", "The steps that a staff is made smaller in" },
  { "page_margin", 13, "mm", "The margin on each side of a page" },
  { "page_header", 10, "spaces", "The room for the title on the first page" },
  { "page_fill", 0.55, "times", "How full a page is before its systems are spread over it" },
  { "staff_spread", 4, "spaces", "The most room that a page adds between two staves to fill itself" },
  { "system_spread", 3, "times", "How much more of it goes between two systems" },
  { "title_size", 2.6, "spaces", "The title" },
  { "composer_size", 1.4, "spaces", "The composer" },
  { "part_name_size", 1.5, "spaces", "The instrument at the head of a part" },
  { "page_number_size", 1.3, "spaces", "The page numbers" },

  { "staff_distance", 3.5, "spaces", "The least room between two staves" },
  { "staff_clearance", 1.0, "spaces", "The least room between what is written on two staves" },
  { "system_top", 2.5, "spaces", "The least room over the first staff of a system" },
  { "system_top_clearance", 0.6, "spaces", "The least room over what is written on the first staff" },
  { "system_foot", 2, "spaces", "The least room under the last staff of a system" },
  { "system_foot_clearance", 1, "spaces", "The least room under what is written on the last staff" },
  { "bar_start", 1.5, "spaces", "From a barline to the first note" },
  { "bar_end", 0.9, "spaces", "From the last note's room to the barline" },
  { "sign_distance", 0.6, "spaces", "Between a clef, a key signature and a time signature" },
  { "key_sign_distance", 0.12, "spaces", "Between the sharps or flats of a key signature" },
  { "repeat_distance", 0.9, "spaces", "From the dots of a repeat to the note after them" },
  { "voice_distance", 0.15, "spaces", "Between the heads of two voices that cannot share a place" },

  { "stem_length", 3.5, "spaces", "The stem of a note with no beam and at most one flag" },
  { "dynamic_size", 1.6, "spaces", "A dynamic that is written as a word" },
  { "subito_size", 1.2, "spaces", "The word subito after a dynamic" },
  { "dot_distance", 0.35, "spaces", "From the head of a note to its dot" },
  { "finger_size", 1.25, "spaces", "The numbers of the fingers" },
  { "bar_number_size", 1.1, "spaces", "The bar numbers" },
  { "instrument_name_size", 1.2, "spaces", "The names at the left of a system" },
  { "tempo_size", 1.4, "spaces", "The words of a tempo mark" },
  { "tempo_note_size", 0.6, "times", "The note of a metronome mark" },
  { "expression_size", 1.3, "spaces", "Words of expression" },
  { "technique_size", 1.3, "spaces", "Playing techniques" },
  { "chord_size", 1.5, "spaces", "Chord symbols" },
  { "rehearsal_size", 1.4, "spaces", "Rehearsal marks" },
  { "ending_size", 1.2, "spaces", "The number of an ending" },
  { "ending_height", 2, "spaces", "The hooks of an ending" },
  { "cue_size", 0.7, "times", "Cue notes" },
  { "grace_size", 0.66, "times", "Grace notes" },
  { "clef_change_size", 0.75, "times", "A clef inside a line" },

  { "lyric_size", 1.3, "spaces", "Lyrics" },
  { "lyric_distance", 0.5, "spaces", "The least room between two syllables" },
  { "hyphen_width", 0.6, "spaces", "The hyphen between two syllables" },
  { "hyphen_distance", 9, "spaces", "Between the hyphens of a long gap" },
  { "extender_thickness", 0.1, "spaces", "The line after a syllable that holds over notes" },
  { "extender_shortest", 0.8, "spaces", "The shortest line after a syllable" },
}

M.values = {}
for _, row in ipairs(M.rows) do
  M.values[row[1]] = row[2]
end

return M
