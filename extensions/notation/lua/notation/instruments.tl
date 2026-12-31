--- The table of instruments: what a score knows of each one. A row has its
--- names in five languages, its family, its clefs, how it is written, its
--- range and its sound in General MIDI. The place of a row in the table is
--- its place in a score. No other file of the extension names an instrument.
---
---   instruments.read("Horn in F")     its row, and the key F; nil for a name that it does not know
---   instruments.read_all(names)       the same for the staves of a score: a name of two instruments is read by the others
---   instruments.guess("Lead Violin")  the row of the longest name in a text, or nil
---   instruments.near("Violla")        the names that are most like it: Viola, Viole, Violin
---   instruments.short("Violini I")    "Vl. I"
---   instruments.add({ id = "ocarina", family = "woodwinds", en = "Ocarina/Ocarinas/Oc.", clefs = {"treble"} })
---
--- The names of a language are one, many and short, with `/` between them.

local util = paw.util

--- A family of a score, in the order of an orchestra. A `bracket` stands
--- before two or more of its staves, and its barlines go `through` them.
local record Family
  name: string
  bracket: boolean
  through: boolean
end

--- An instrument.
local record Row
  id: string
  family: string
  --- Its names: one, many, short.
  en: string
  it: string
  de: string
  fr: string
  es: string
  --- Other names that find it, with a comma between them.
  also: string
  --- The clef of each staff. Nil: the notes decide.
  clefs: {string}
  --- How it is written, as `:staff.transpose` takes it, when its name has no
  --- key. Nil for an instrument that is written as it sounds.
  written: string
  --- How it is written in a key where the rule of `instruments.written` is
  --- wrong: `{C = "C octave"}` for a horn.
  keys: {string: string}
  --- Its lowest and highest note as they sound ("G3 A7").
  range: string
  --- Its program of General MIDI, counted from 0.
  program: integer
  --- Its note on the channel of the drums, and where it stands on a staff in
  --- a treble clef ("C5", with an `x` for that notehead).
  drum: integer
  place: string
  --- It plays the drum kit.
  kit: boolean
  --- It plays in a band: a "Bass" with it is a bass guitar.
  band: boolean
  --- It is written as it sounds, whatever key its name gives ("Tuba in Bb").
  as_sounds: boolean
  --- A note sounds until it ends. Other instruments fade.
  sustains: boolean
end

--- What a name says: the instrument, the key that it is in (`Bb`, nil for
--- none), and the language of the name, "" when it is one of `also`. With
--- `shared`, other instruments have the same name, and `others` are these.
local record Reading
  row: Row
  key: string
  language: string
  shared: boolean
  others: {Row}
  --- Every language that has the name.
  languages: {string}
end

--- What is known of a name before it is read: the instrument that its part
--- has (`row`), or that the name of a person stands before it (`person`).
local record Known
  row: Row
  person: boolean
end

--- A name of an instrument as it is written.
local record Name
  row: Row
  language: string
  text: string
  languages: {string}
end

--- The names by their folded form, those that are not short in the order of
--- the table, and the place of each row.
local record Index
  names: {string: {Name}}
  long: {string}
  written: {Name}
  place: {Row: integer}
  id: {string: Row}
end

--- Where a drum stands on the staff.
local record Place
  step: integer
  octave: integer
  head: string
end

local record M
  type Reading = Reading
  type Known = Known
  type Family = Family
  type Row = Row
  type Place = Place
  --- The families and the instruments in the order of a score.
  families: {Family}
  rows: {Row}
  --- The languages of the names.
  languages: {string}
end

M.languages = {"en", "it", "de", "fr", "es"}

M.families = {
  {name = "woodwinds", bracket = true, through = true},
  {name = "brass", bracket = true, through = true},
  {name = "percussion", bracket = true, through = true},
  {name = "keyboards", bracket = false, through = false},
  {name = "voices", bracket = true, through = false},
  {name = "strings", bracket = true, through = true},
}

--- The rows, family by family in the order of a score.
local ROWS: {string: {Row}} = {
  woodwinds = {
    {
      id = "piccolo",
      en = "Piccolo/Piccolos/Picc.",
      it = "Ottavino/Ottavini/Ott.",
      de = "Piccoloflöte/Piccoloflöten/Picc.",
      fr = "Petite flûte/Petites flûtes/P. Fl.",
      es = "Flautín/Flautines/Flín.",
      also = "flauto piccolo, piccolo flute, kleine flöte, flautim",
      clefs = {"treble"},
      written = "C up octave",
      range = "D5 C8",
      program = 72,
      sustains = true,
    },
    {
      id = "flute",
      en = "Flute/Flutes/Fl.",
      it = "Flauto/Flauti/Fl.",
      de = "Flöte/Flöten/Fl.",
      fr = "Flûte/Flûtes/Fl.",
      es = "Flauta/Flautas/Fl.",
      also = "große flöte, grande flûte, traverso, querflöte",
      clefs = {"treble"},
      range = "C4 D7",
      program = 73,
      sustains = true,
    },
    {
      id = "alto-flute",
      en = "Alto flute/Alto flutes/A. Fl.",
      it = "Flauto contralto/Flauti contralti/Fl. c.",
      de = "Altflöte/Altflöten/A.-Fl.",
      fr = "Flûte alto/Flûtes alto/Fl. a.",
      es = "Flauta alto/Flautas alto/Fl. a.",
      also = "flute in g, flauto in sol, flûte en sol, flauto alto",
      clefs = {"treble"},
      written = "G",
      range = "G3 G6",
      program = 73,
      sustains = true,
    },
    {
      id = "bass-flute",
      en = "Bass flute/Bass flutes/B. Fl.",
      it = "Flauto basso/Flauti bassi/Fl. b.",
      de = "Bassflöte/Bassflöten/B.-Fl.",
      fr = "Flûte basse/Flûtes basses/Fl. b.",
      es = "Flauta baja/Flautas bajas/Fl. b.",
      clefs = {"treble"},
      written = "C octave",
      range = "C3 C6",
      program = 73,
      sustains = true,
    },
    {
      id = "recorder",
      as_sounds = true,
      en = "Recorder/Recorders/Rec.",
      it = "Flauto dolce/Flauti dolci/Fl. d.",
      de = "Blockflöte/Blockflöten/Bfl.",
      fr = "Flûte à bec/Flûtes à bec/Fl. à b.",
      es = "Flauta dulce/Flautas dulces/Fl. d.",
      clefs = {"treble"},
      range = "C4 G6",
      program = 74,
      sustains = true,
    },
    {
      id = "oboe",
      en = "Oboe/Oboes/Ob.",
      it = "Oboe/Oboi/Ob.",
      de = "Oboe/Oboen/Ob.",
      fr = "Hautbois/Hautbois/Hb.",
      es = "Oboe/Oboes/Ob.",
      also = "hautb",
      clefs = {"treble"},
      range = "Bb3 A6",
      program = 68,
      sustains = true,
    },
    {
      id = "oboe-damore",
      en = "Oboe d'amore/Oboes d'amore/Ob. d'am.",
      it = "Oboe d'amore/Oboi d'amore/Ob. d'am.",
      de = "Oboe d'amore/Oboen d'amore/Ob. d'am.",
      fr = "Hautbois d'amour/Hautbois d'amour/Hb. d'am.",
      es = "Oboe de amor/Oboes de amor/Ob. am.",
      clefs = {"treble"},
      written = "A",
      range = "G#3 C#6",
      program = 68,
      sustains = true,
    },
    {
      id = "english-horn",
      en = "English horn/English horns/E. Hn.",
      it = "Corno inglese/Corni inglesi/C. ingl.",
      de = "Englischhorn/Englischhörner/E. H.",
      fr = "Cor anglais/Cors anglais/C. A.",
      es = "Corno inglés/Cornos ingleses/C. I.",
      also = "englisch horn, c i",
      clefs = {"treble"},
      written = "F",
      range = "E3 A5",
      program = 69,
      sustains = true,
    },
    {
      id = "clarinet",
      en = "Clarinet/Clarinets/Cl.",
      it = "Clarinetto/Clarinetti/Cl.",
      de = "Klarinette/Klarinetten/Kl.",
      fr = "Clarinette/Clarinettes/Cl.",
      es = "Clarinete/Clarinetes/Cl.",
      also = "clar",
      clefs = {"treble"},
      written = "Bb",
      range = "D3 Bb6",
      program = 71,
      sustains = true,
    },
    {
      id = "piccolo-clarinet",
      en = "Piccolo clarinet/Piccolo clarinets/Picc. Cl.",
      it = "Clarinetto piccolo/Clarinetti piccoli/Cl. picc.",
      de = "Kleine Klarinette/Kleine Klarinetten/Kl. Kl.",
      fr = "Petite clarinette/Petites clarinettes/P. Cl.",
      es = "Requinto/Requintos/Req.",
      clefs = {"treble"},
      written = "Eb up",
      keys = {Ab = "Ab up"},
      range = "G3 C7",
      program = 71,
      sustains = true,
    },
    {
      id = "alto-clarinet",
      en = "Alto clarinet/Alto clarinets/A. Cl.",
      it = "Clarinetto contralto/Clarinetti contralti/Cl. c.",
      de = "Altklarinette/Altklarinetten/A.-Kl.",
      fr = "Clarinette alto/Clarinettes altos/Cl. a.",
      es = "Clarinete alto/Clarinetes altos/Cl. a.",
      clefs = {"treble"},
      written = "Eb",
      range = "G2 C6",
      program = 71,
      sustains = true,
    },
    {
      id = "basset-horn",
      en = "Basset horn/Basset horns/Bst. Hn.",
      it = "Corno di bassetto/Corni di bassetto/C. bass.",
      de = "Bassetthorn/Bassetthörner/Bsth.",
      fr = "Cor de basset/Cors de basset/C. bas.",
      es = "Corno di bassetto/Cornos di bassetto/C. bass.",
      clefs = {"treble"},
      written = "F",
      range = "F2 C6",
      program = 71,
      sustains = true,
    },
    {
      id = "bass-clarinet",
      en = "Bass clarinet/Bass clarinets/B. Cl.",
      it = "Clarinetto basso/Clarinetti bassi/Cl. b.",
      de = "Bassklarinette/Bassklarinetten/B.-Kl.",
      fr = "Clarinette basse/Clarinettes basses/Cl. b.",
      es = "Clarinete bajo/Clarinetes bajos/Cl. b.",
      also = "clarone",
      clefs = {"treble"},
      written = "Bb octave",
      range = "Bb1 Bb5",
      program = 71,
      sustains = true,
    },
    {
      id = "contrabass-clarinet",
      en = "Contrabass clarinet/Contrabass clarinets/Cb. Cl.",
      it = "Clarinetto contrabbasso/Clarinetti contrabbassi/Cl. cb.",
      de = "Kontrabassklarinette/Kontrabassklarinetten/Kb.-Kl.",
      fr = "Clarinette contrebasse/Clarinettes contrebasses/Cl. cb.",
      es = "Clarinete contrabajo/Clarinetes contrabajos/Cl. cb.",
      clefs = {"treble"},
      written = "Bb 2 octaves",
      range = "Bb0 G4",
      program = 71,
      sustains = true,
    },
    {
      id = "bassoon",
      en = "Bassoon/Bassoons/Bsn.",
      it = "Fagotto/Fagotti/Fg.",
      de = "Fagott/Fagotte/Fg.",
      fr = "Basson/Bassons/Bn.",
      es = "Fagot/Fagotes/Fg.",
      also = "fag",
      clefs = {"bass"},
      range = "Bb1 Eb5",
      program = 70,
      sustains = true,
    },
    {
      id = "contrabassoon",
      en = "Contrabassoon/Contrabassoons/Cbsn.",
      it = "Controfagotto/Controfagotti/Cfg.",
      de = "Kontrafagott/Kontrafagotte/Kfg.",
      fr = "Contrebasson/Contrebassons/Cbn.",
      es = "Contrafagot/Contrafagotes/Cfg.",
      also = "double bassoon, contrafagotto",
      clefs = {"bass"},
      written = "C octave",
      range = "Bb0 Bb3",
      program = 70,
      sustains = true,
    },
    {
      id = "soprano-sax",
      en = "Soprano saxophone/Soprano saxophones/S. Sax.",
      it = "Sassofono soprano/Sassofoni soprani/Sax. s.",
      de = "Sopransaxophon/Sopransaxophone/S.-Sax.",
      fr = "Saxophone soprano/Saxophones sopranos/Sax. s.",
      es = "Saxofón soprano/Saxofones sopranos/Sax. s.",
      also = "soprano sax, sax soprano, sopransax, sopran saxophon",
      clefs = {"treble"},
      written = "Bb",
      range = "Ab3 E6",
      program = 64,
      sustains = true,
    },
    {
      id = "alto-sax",
      en = "Alto saxophone/Alto saxophones/A. Sax.",
      it = "Sassofono contralto/Sassofoni contralti/Sax. c.",
      de = "Altsaxophon/Altsaxophone/A.-Sax.",
      fr = "Saxophone alto/Saxophones altos/Sax. a.",
      es = "Saxofón alto/Saxofones altos/Sax. a.",
      also = "alto sax, sax alto, altsax, sax contralto, alt saxophon",
      clefs = {"treble"},
      written = "Eb",
      range = "Db3 A5",
      program = 65,
      sustains = true,
    },
    {
      id = "tenor-sax",
      en = "Tenor saxophone/Tenor saxophones/T. Sax.",
      it = "Sassofono tenore/Sassofoni tenori/Sax. t.",
      de = "Tenorsaxophon/Tenorsaxophone/T.-Sax.",
      fr = "Saxophone ténor/Saxophones ténors/Sax. t.",
      es = "Saxofón tenor/Saxofones tenores/Sax. t.",
      also = "tenor sax, sax tenore, sax ténor, sax tenor, tenorsax, tenor saxophon",
      clefs = {"treble"},
      written = "Bb octave",
      range = "Ab2 E5",
      program = 66,
      sustains = true,
    },
    {
      id = "baritone-sax",
      en = "Baritone saxophone/Baritone saxophones/Bar. Sax.",
      it = "Sassofono baritono/Sassofoni baritoni/Sax. bar.",
      de = "Baritonsaxophon/Baritonsaxophone/Bar.-Sax.",
      fr = "Saxophone baryton/Saxophones barytons/Sax. bar.",
      es = "Saxofón barítono/Saxofones barítonos/Sax. bar.",
      also = "baritone sax, bari sax, sax baritono, sax baryton, baritonsax, bariton saxophon",
      clefs = {"treble"},
      written = "Eb octave",
      range = "C2 A4",
      program = 67,
      sustains = true,
    },
    {
      id = "bass-sax",
      en = "Bass saxophone/Bass saxophones/B. Sax.",
      it = "Sassofono basso/Sassofoni bassi/Sax. b.",
      de = "Basssaxophon/Basssaxophone/B.-Sax.",
      fr = "Saxophone basse/Saxophones basses/Sax. b.",
      es = "Saxofón bajo/Saxofones bajos/Sax. b.",
      also = "bass sax, sax basso, sax basse, basssax",
      clefs = {"treble"},
      written = "Bb 2 octaves",
      range = "Ab1 E4",
      program = 67,
      sustains = true,
    },
    {
      id = "saxophone",
      en = "Saxophone/Saxophones/Sax.",
      it = "Sassofono/Sassofoni/Sax.",
      de = "Saxophon/Saxophone/Sax.",
      fr = "Saxophone/Saxophones/Sax.",
      es = "Saxofón/Saxofones/Sax.",
      also = "saxes, saxofono",
      clefs = {"treble"},
      written = "Eb",
      range = "Db3 A5",
      program = 65,
      sustains = true,
    },
    {
      id = "woodwinds",
      en = "Woodwinds/Woodwinds/Ww.",
      it = "Legni/Legni/Lg.",
      de = "Holzbläser/Holzbläser/Hbl.",
      fr = "Bois/Bois/Bois",
      es = "Maderas/Maderas/Mad.",
      also = "winds, fiati, bläser, vents, vientos",
      program = 73,
      sustains = true,
    },
  },
  brass = {
    {
      id = "horn",
      en = "Horn/Horns/Hn.",
      it = "Corno/Corni/Cor.",
      de = "Horn/Hörner/Hr.",
      fr = "Cor/Cors/Cor",
      es = "Trompa/Trompas/Tpa.",
      also = "french horn, waldhorn",
      clefs = {"treble"},
      written = "F",
      keys = {C = "C octave"},
      range = "B1 F5",
      program = 60,
      sustains = true,
    },
    {
      id = "piccolo-trumpet",
      en = "Piccolo trumpet/Piccolo trumpets/Picc. Tpt.",
      it = "Tromba piccola/Trombe piccole/Tr. picc.",
      de = "Piccolotrompete/Piccolotrompeten/Picc.-Trp.",
      fr = "Petite trompette/Petites trompettes/P. Tp.",
      es = "Trompeta piccolo/Trompetas piccolo/Tpt. picc.",
      also = "trompette piccolo",
      clefs = {"treble"},
      written = "Bb up",
      keys = {D = "D up", Db = "Db up"},
      range = "E4 G6",
      program = 56,
      sustains = true,
    },
    {
      id = "trumpet",
      en = "Trumpet/Trumpets/Tpt.",
      it = "Tromba/Trombe/Tr.",
      de = "Trompete/Trompeten/Trp.",
      fr = "Trompette/Trompettes/Tp.",
      es = "Trompeta/Trompetas/Tpt.",
      clefs = {"treble"},
      written = "Bb",
      range = "E3 C6",
      program = 56,
      sustains = true,
    },
    {
      id = "bass-trumpet",
      en = "Bass trumpet/Bass trumpets/B. Tpt.",
      it = "Tromba bassa/Trombe basse/Tr. b.",
      de = "Basstrompete/Basstrompeten/B.-Trp.",
      fr = "Trompette basse/Trompettes basses/Tp. b.",
      es = "Trompeta baja/Trompetas bajas/Tpt. b.",
      clefs = {"treble"},
      written = "Bb octave",
      range = "E2 Bb4",
      program = 56,
      sustains = true,
    },
    {
      id = "soprano-cornet",
      en = "Soprano Cornet/Soprano Cornets/Sop. Cnt.",
      it = "Cornetta soprano/Cornette soprano/Ctta. sop.",
      de = "Sopran-Kornett/Sopran-Kornette/Sop.-Korn.",
      fr = "Cornet soprano/Cornets soprano/C. sop.",
      es = "Corneta soprano/Cornetas soprano/Cta. sop.",
      clefs = {"treble"},
      written = "Eb up",
      range = "A3 Eb6",
      program = 56,
      sustains = true,
    },
    {
      id = "cornet",
      en = "Cornet/Cornets/Cnt.",
      it = "Cornetta/Cornette/Ctta.",
      de = "Kornett/Kornette/Korn.",
      fr = "Cornet à pistons/Cornets à pistons/C. à p.",
      es = "Corneta/Cornetas/Cta.",
      also = "cornets, cornet",
      clefs = {"treble"},
      written = "Bb",
      keys = {F = "F", E = "E", D = "D", Db = "Db"},
      range = "E3 Bb5",
      program = 56,
      sustains = true,
    },
    {
      id = "flugelhorn",
      en = "Flugelhorn/Flugelhorns/Flg.",
      it = "Flicorno/Flicorni/Flic.",
      de = "Flügelhorn/Flügelhörner/Flgh.",
      fr = "Bugle/Bugles/Bug.",
      es = "Fliscorno/Fliscornos/Flisc.",
      clefs = {"treble"},
      written = "Bb",
      keys = {F = "F", E = "E", D = "D", Db = "Db"},
      range = "E3 Bb5",
      program = 56,
      sustains = true,
    },
    {
      id = "alto-trombone",
      as_sounds = true,
      en = "Alto trombone/Alto trombones/A. Tbn.",
      it = "Trombone contralto/Tromboni contralti/Trb. c.",
      de = "Altposaune/Altposaunen/A.-Pos.",
      fr = "Trombone alto/Trombones altos/Tbn. a.",
      es = "Trombón alto/Trombones altos/Tbn. a.",
      clefs = {"alto"},
      range = "A2 F5",
      program = 57,
      sustains = true,
    },
    {
      id = "trombone",
      as_sounds = true,
      en = "Trombone/Trombones/Tbn.",
      it = "Trombone/Tromboni/Trb.",
      de = "Posaune/Posaunen/Pos.",
      fr = "Trombone/Trombones/Tbn.",
      es = "Trombón/Trombones/Tbn.",
      also = "trbn, tenor trombone, trombone tenore",
      clefs = {"bass"},
      range = "E2 D5",
      program = 57,
      sustains = true,
    },
    {
      id = "bass-trombone",
      as_sounds = true,
      en = "Bass trombone/Bass trombones/B. Tbn.",
      it = "Trombone basso/Tromboni bassi/Trb. b.",
      de = "Bassposaune/Bassposaunen/B.-Pos.",
      fr = "Trombone basse/Trombones basses/Tbn. b.",
      es = "Trombón bajo/Trombones bajos/Tbn. b.",
      clefs = {"bass"},
      range = "Bb0 Bb4",
      program = 57,
      sustains = true,
    },
    {
      id = "euphonium",
      as_sounds = true,
      en = "Euphonium/Euphoniums/Euph.",
      it = "Eufonio/Eufoni/Euf.",
      de = "Euphonium/Euphonien/Euph.",
      fr = "Euphonium/Euphoniums/Euph.",
      es = "Bombardino/Bombardinos/Bomb.",
      also = "baritone horn, baritone, bombardino",
      clefs = {"bass"},
      range = "E2 Bb4",
      program = 58,
      sustains = true,
    },
    {
      id = "tuba",
      as_sounds = true,
      en = "Tuba/Tubas/Tba.",
      it = "Tuba/Tube/Tba.",
      de = "Tuba/Tuben/Tba.",
      fr = "Tuba/Tubas/Tba.",
      es = "Tuba/Tubas/Tba.",
      also = "basso tuba, bass tuba, cimbasso, basstuba",
      clefs = {"bass"},
      range = "D1 F4",
      program = 58,
      sustains = true,
    },
    {
      id = "brass",
      en = "Brass/Brass/Br.",
      it = "Ottoni/Ottoni/Ott.",
      de = "Blechbläser/Blechbläser/Blbl.",
      fr = "Cuivres/Cuivres/Cuiv.",
      es = "Metales/Metales/Met.",
      program = 61,
      sustains = true,
    },
  },
  percussion = {
    {
      id = "timpani",
      as_sounds = true,
      en = "Timpani/Timpani/Timp.",
      it = "Timpani/Timpani/Timp.",
      de = "Pauken/Pauken/Pk.",
      fr = "Timbales/Timbales/Timb.",
      es = "Timbales/Timbales/Timb.",
      also = "kettledrums, timpano, pauke",
      clefs = {"bass"},
      range = "D2 C4",
      program = 47,
    },
    {
      id = "percussion",
      en = "Percussion/Percussion/Perc.",
      it = "Percussioni/Percussioni/Perc.",
      de = "Schlagwerk/Schlagwerk/Schl.",
      fr = "Percussions/Percussions/Perc.",
      es = "Percusión/Percusión/Perc.",
      also = "percussione",
      kit = true,
    },
    {
      id = "drum-kit",
      band = true,
      en = "Drums/Drums/Dr.",
      it = "Batteria/Batterie/Batt.",
      de = "Schlagzeug/Schlagzeuge/Schlzg.",
      fr = "Batterie/Batteries/Batt.",
      es = "Batería/Baterías/Bat.",
      also = "drum kit, drum set, drumset, drum, kit",
      kit = true,
    },
    {
      id = "snare-drum",
      en = "Snare drum/Snare drums/S. D.",
      it = "Tamburo/Tamburi/Tro.",
      de = "Kleine Trommel/Kleine Trommeln/Kl. Tr.",
      fr = "Caisse claire/Caisses claires/C. cl.",
      es = "Caja/Cajas/Caja",
      also = "snare, side drum, rullante, tamburo militare",
      kit = true,
      drum = 38,
      place = "C5",
    },
    {
      id = "bass-drum",
      en = "Bass drum/Bass drums/B. D.",
      it = "Gran cassa/Gran casse/G. C.",
      de = "Große Trommel/Große Trommeln/Gr. Tr.",
      fr = "Grosse caisse/Grosses caisses/G. c.",
      es = "Bombo/Bombos/Bo.",
      also = "kick, kick drum, grancassa, cassa",
      kit = true,
      drum = 36,
      place = "F4",
    },
    {
      id = "cymbals",
      en = "Cymbal/Cymbals/Cym.",
      it = "Piatto/Piatti/Ptti.",
      de = "Becken/Becken/Beck.",
      fr = "Cymbale/Cymbales/Cymb.",
      es = "Plato/Platos/Pl.",
      also = "crash, crash cymbal",
      kit = true,
      drum = 49,
      place = "A5x",
    },
    {
      id = "triangle",
      en = "Triangle/Triangles/Tri.",
      it = "Triangolo/Triangoli/Trg.",
      de = "Triangel/Triangeln/Trgl.",
      fr = "Triangle/Triangles/Trg.",
      es = "Triángulo/Triángulos/Tri.",
      kit = true,
      drum = 81,
    },
    {
      id = "tambourine",
      en = "Tambourine/Tambourines/Tamb.",
      it = "Tamburello/Tamburelli/Tbll.",
      de = "Schellentrommel/Schellentrommeln/Schtr.",
      fr = "Tambour de basque/Tambours de basque/T. de b.",
      es = "Pandereta/Panderetas/Pand.",
      also = "tamburin, tamburo basco",
      kit = true,
      drum = 54,
    },
    {
      id = "tam-tam",
      en = "Tam-tam/Tam-tams/T.-t.",
      it = "Tam-tam/Tam-tam/T.-t.",
      de = "Tamtam/Tamtams/Tt.",
      fr = "Tam-tam/Tam-tams/T.-t.",
      es = "Tam-tam/Tam-tams/T.-t.",
      also = "gong, china",
      kit = true,
      drum = 52,
      place = "A5x",
    },
    {
      id = "wood-block",
      en = "Wood block/Wood blocks/W. B.",
      it = "Blocco di legno/Blocchi di legno/Bl. l.",
      de = "Holzblock/Holzblöcke/Hbl.",
      fr = "Bloc de bois/Blocs de bois/Bl. b.",
      es = "Caja china/Cajas chinas/C. ch.",
      also = "woodblock, temple block",
      kit = true,
      drum = 76,
    },
    {
      id = "glockenspiel",
      en = "Glockenspiel/Glockenspiels/Glock.",
      it = "Campanelli/Campanelli/Cnli.",
      de = "Glockenspiel/Glockenspiele/Glsp.",
      fr = "Jeu de timbres/Jeux de timbres/J. t.",
      es = "Lira/Liras/Lira",
      also = "orchestra bells",
      clefs = {"treble"},
      written = "C up 2 octaves",
      range = "G5 C8",
      program = 9,
    },
    {
      id = "xylophone",
      en = "Xylophone/Xylophones/Xyl.",
      it = "Xilofono/Xilofoni/Xil.",
      de = "Xylophon/Xylophone/Xyl.",
      fr = "Xylophone/Xylophones/Xyl.",
      es = "Xilófono/Xilófonos/Xil.",
      also = "silofono",
      clefs = {"treble"},
      written = "C up octave",
      range = "F4 C8",
      program = 13,
    },
    {
      id = "vibraphone",
      en = "Vibraphone/Vibraphones/Vib.",
      it = "Vibrafono/Vibrafoni/Vibr.",
      de = "Vibraphon/Vibraphone/Vibr.",
      fr = "Vibraphone/Vibraphones/Vib.",
      es = "Vibráfono/Vibráfonos/Vib.",
      also = "vibes",
      clefs = {"treble"},
      range = "F3 F6",
      program = 11,
    },
    {
      id = "marimba",
      en = "Marimba/Marimbas/Mar.",
      it = "Marimba/Marimbe/Mar.",
      de = "Marimba/Marimbas/Mar.",
      fr = "Marimba/Marimbas/Mar.",
      es = "Marimba/Marimbas/Mar.",
      also = "marimbaphone, marimbaphon",
      clefs = {"treble", "bass"},
      range = "C2 C7",
      program = 12,
    },
    {
      id = "tubular-bells",
      en = "Tubular bells/Tubular bells/T. B.",
      it = "Campane tubolari/Campane tubolari/Camp.",
      de = "Röhrenglocken/Röhrenglocken/Rgl.",
      fr = "Cloches tubulaires/Cloches tubulaires/Cl. tub.",
      es = "Campanas tubulares/Campanas tubulares/Camp.",
      also = "campane, glocken, cloches, campanas, chimes, bells",
      range = "C4 F5",
      program = 14,
    },
    {
      id = "side-stick",
      en = "Side stick/Side sticks/S. St.",
      also = "rim, rimshot",
      kit = true,
      drum = 37,
      place = "C5x",
    },
    {id = "clap", en = "Clap/Claps/Clap", also = "hand clap", kit = true, drum = 39, place = "C5x"},
    {
      id = "hi-hat",
      en = "Hi-hat/Hi-hats/H. H.",
      also = "hat, closed hi-hat, closed hat",
      kit = true,
      drum = 42,
      place = "G5x",
    },
    {
      id = "pedal-hi-hat",
      en = "Pedal hi-hat/Pedal hi-hats/P. H.",
      also = "pedal hat",
      kit = true,
      drum = 44,
      place = "D4x",
    },
    {
      id = "open-hi-hat", en = "Open hi-hat/Open hi-hats/O. H.", also = "open hat", kit = true, drum = 46, place = "G5x"
    },
    {id = "floor-tom", en = "Floor tom/Floor toms/F. T.", kit = true, drum = 43, place = "A4"},
    {id = "low-tom", en = "Low tom/Low toms/L. T.", kit = true, drum = 45, place = "B4"},
    {id = "tom", en = "Tom/Toms/Tom", also = "mid tom, tom-tom", kit = true, drum = 48, place = "D5"},
    {id = "high-tom", en = "High tom/High toms/H. T.", kit = true, drum = 50, place = "E5"},
    {id = "ride", en = "Ride/Rides/Ride", also = "ride cymbal", kit = true, drum = 51, place = "F5x"},
    {id = "ride-bell", en = "Ride bell/Ride bells/R. B.", kit = true, drum = 53, place = "F5x"},
    {id = "splash", en = "Splash/Splashes/Spl.", kit = true, drum = 55, place = "A5x"},
    {id = "cowbell", en = "Cowbell/Cowbells/Cow.", kit = true, drum = 56},
    {id = "vibraslap", en = "Vibraslap/Vibraslaps/Vsl.", kit = true, drum = 58},
    {id = "maracas", en = "Maracas/Maracas/Mrcs.", kit = true, drum = 70},
    {id = "guiro", en = "Guiro/Guiros/Gro.", kit = true, drum = 73},
    {id = "claves", en = "Claves/Claves/Clv.", kit = true, drum = 75},
    {id = "mute-triangle", en = "Mute triangle/Mute triangles/M. Tri.", kit = true, drum = 80},
  },
  keyboards = {
    {
      id = "harp",
      en = "Harp/Harps/Hp.",
      it = "Arpa/Arpe/Arpa",
      de = "Harfe/Harfen/Hrf.",
      fr = "Harpe/Harpes/Hp.",
      es = "Arpa/Arpas/Arp.",
      clefs = {"treble", "bass"},
      range = "B0 G#7",
      program = 46,
    },
    {
      id = "guitar",
      band = true,
      en = "Guitar/Guitars/Gtr.",
      it = "Chitarra/Chitarre/Chit.",
      de = "Gitarre/Gitarren/Git.",
      fr = "Guitare/Guitares/Guit.",
      es = "Guitarra/Guitarras/Guit.",
      also = "acoustic guitar, classical guitar, electric guitar, 12-string guitar",
      clefs = {"treble8"},
      range = "E2 E6",
      program = 24,
    },
    {
      id = "mandolin",
      band = true,
      en = "Mandolin/Mandolins/Mand.",
      it = "Mandolino/Mandolini/Mand.",
      de = "Mandoline/Mandolinen/Mand.",
      fr = "Mandoline/Mandolines/Mand.",
      es = "Mandolina/Mandolinas/Mand.",
      clefs = {"treble"},
      range = "G3 A6",
      program = 25,
    },
    {
      id = "ukulele",
      band = true,
      en = "Ukulele/Ukuleles/Uke.",
      it = "Ukulele/Ukulele/Uke.",
      de = "Ukulele/Ukulelen/Uke.",
      fr = "Ukulélé/Ukulélés/Uké.",
      es = "Ukelele/Ukeleles/Uke.",
      clefs = {"treble"},
      range = "C4 A5",
      program = 24,
    },
    {
      id = "banjo",
      band = true,
      en = "Banjo/Banjos/Bjo.",
      it = "Banjo/Banjo/Bjo.",
      de = "Banjo/Banjos/Bjo.",
      fr = "Banjo/Banjos/Bjo.",
      es = "Banjo/Banjos/Bjo.",
      clefs = {"treble8"},
      range = "C3 A5",
      program = 105,
    },
    {
      id = "bass-guitar",
      band = true,
      en = "Bass guitar/Bass guitars/B. Gtr.",
      it = "Basso elettrico/Bassi elettrici/B. el.",
      de = "E-Bass/E-Bässe/E.-B.",
      fr = "Basse électrique/Basses électriques/B. él.",
      es = "Bajo eléctrico/Bajos eléctricos/B. el.",
      also = "electric bass, synth bass, bassgitarre, bass, basses, basso, bassi, basse, bajo, bajos",
      clefs = {"bass8"},
      range = "E1 G4",
      program = 33,
    },
    {
      id = "celesta",
      en = "Celesta/Celestas/Cel.",
      it = "Celesta/Celeste/Cel.",
      de = "Celesta/Celesten/Cel.",
      fr = "Célesta/Célestas/Cél.",
      es = "Celesta/Celestas/Cel.",
      clefs = {"treble", "bass"},
      written = "C up octave",
      range = "C4 C8",
      program = 8,
    },
    {
      id = "piano",
      en = "Piano/Pianos/Pno.",
      it = "Pianoforte/Pianoforti/Pf.",
      de = "Klavier/Klaviere/Klav.",
      fr = "Piano/Pianos/Pno",
      es = "Piano/Pianos/Pno.",
      also = "grand piano",
      clefs = {"treble", "bass"},
      range = "A0 C8",
      program = 0,
    },
    {
      id = "harpsichord",
      en = "Harpsichord/Harpsichords/Hpd.",
      it = "Clavicembalo/Clavicembali/Clav.",
      de = "Cembalo/Cembali/Cemb.",
      fr = "Clavecin/Clavecins/Clav.",
      es = "Clavecín/Clavecines/Clav.",
      clefs = {"treble", "bass"},
      range = "F1 F6",
      program = 6,
    },
    {
      id = "organ",
      en = "Organ/Organs/Org.",
      it = "Organo/Organi/Org.",
      de = "Orgel/Orgeln/Org.",
      fr = "Orgue/Orgues/Org.",
      es = "Órgano/Órganos/Órg.",
      also = "hammond organ, hammond, pipe organ, harmonium",
      clefs = {"treble", "bass"},
      range = "C2 C7",
      program = 19,
      sustains = true,
    },
    {
      id = "accordion",
      en = "Accordion/Accordions/Acc.",
      it = "Fisarmonica/Fisarmoniche/Fis.",
      de = "Akkordeon/Akkordeons/Akk.",
      fr = "Accordéon/Accordéons/Acc.",
      es = "Acordeón/Acordeones/Acor.",
      clefs = {"treble", "bass"},
      range = "E1 A6",
      program = 21,
      sustains = true,
    },
    {
      id = "keyboard",
      band = true,
      en = "Keyboard/Keyboards/Kbd.",
      it = "Tastiera/Tastiere/Tast.",
      de = "Keyboard/Keyboards/Keyb.",
      fr = "Clavier/Claviers/Clav.",
      es = "Teclado/Teclados/Tecl.",
      program = 0,
    },
    {
      id = "synth",
      band = true,
      en = "Synthesizer/Synthesizers/Syn.",
      it = "Sintetizzatore/Sintetizzatori/Sint.",
      de = "Synthesizer/Synthesizer/Synth.",
      fr = "Synthétiseur/Synthétiseurs/Synth.",
      es = "Sintetizador/Sintetizadores/Sint.",
      also = "synth, synth pad, pad, lead synth, synth lead, synth strings",
      program = 80,
      sustains = true,
    },
  },
  voices = {
    {
      id = "soprano",
      en = "Soprano/Sopranos/S.",
      it = "Soprano/Soprani/S.",
      de = "Sopran/Soprane/S.",
      fr = "Soprano/Sopranos/S.",
      es = "Soprano/Sopranos/S.",
      also = "treble, trebles, sop",
      clefs = {"treble"},
      range = "B3 C6",
      program = 52,
      sustains = true,
    },
    {
      id = "mezzo-soprano",
      en = "Mezzo-soprano/Mezzo-sopranos/Mez.",
      it = "Mezzosoprano/Mezzosoprani/Msopr.",
      de = "Mezzosopran/Mezzosoprane/Mez.",
      fr = "Mezzo-soprano/Mezzo-sopranos/Mez.",
      es = "Mezzosoprano/Mezzosopranos/Mez.",
      also = "mezzo",
      clefs = {"treble"},
      range = "A3 A5",
      program = 52,
      sustains = true,
    },
    {
      id = "alto",
      en = "Alto/Altos/A.",
      it = "Contralto/Contralti/C.",
      de = "Alt/Alte/A.",
      fr = "Contralto/Contraltos/A.",
      es = "Contralto/Contraltos/A.",
      also = "alti, countertenor, controtenore",
      clefs = {"treble"},
      range = "F3 F5",
      program = 52,
      sustains = true,
    },
    {
      id = "tenor",
      en = "Tenor/Tenors/T.",
      it = "Tenore/Tenori/T.",
      de = "Tenor/Tenöre/T.",
      fr = "Ténor/Ténors/T.",
      es = "Tenor/Tenores/T.",
      clefs = {"treble8"},
      range = "B2 C5",
      program = 52,
      sustains = true,
    },
    {
      id = "baritone",
      en = "Baritone/Baritones/Bar.",
      it = "Baritono/Baritoni/Bar.",
      de = "Bariton/Baritone/Bar.",
      fr = "Baryton/Barytons/Bar.",
      es = "Barítono/Barítonos/Bar.",
      clefs = {"bass"},
      range = "F2 A4",
      program = 52,
      sustains = true,
    },
    {
      id = "bass-voice",
      en = "Bass voice/Basses/B.",
      it = "Basso cantante/Bassi/B.",
      de = "Bassstimme/Bässe/B.",
      fr = "Basse/Basses/B.",
      es = "Bajo/Bajos/B.",
      also = "bass, basso, basso profondo, basso buffo, basse chantante, bajo cantante",
      clefs = {"bass"},
      range = "E2 E4",
      program = 52,
      sustains = true,
    },
    {
      id = "voice",
      en = "Voice/Voices/V.",
      it = "Voce/Voci/V.",
      de = "Singstimme/Singstimmen/Sgst.",
      fr = "Voix/Voix/V.",
      es = "Voz/Voces/V.",
      also = "vocals, vocal, voc, canto, chant, gesang, stimme, singer, lead vocal",
      clefs = {"treble"},
      range = "G3 C6",
      program = 52,
      sustains = true,
    },
    {
      id = "choir",
      en = "Choir/Choirs/Ch.",
      it = "Coro/Cori/Coro",
      de = "Chor/Chöre/Ch.",
      fr = "Chœur/Chœurs/Ch.",
      es = "Coro/Coros/Coro",
      also = "chorus",
      clefs = {"treble", "bass"},
      range = "E2 C6",
      program = 52,
      sustains = true,
    },
  },
  strings = {
    {
      id = "violin",
      en = "Violin/Violins/Vln.",
      it = "Violino/Violini/Vl.",
      de = "Violine/Violinen/Vl.",
      fr = "Violon/Violons/Vl.",
      es = "Violín/Violines/Vln.",
      also = "vni, vno, geige, geigen, fiddle",
      clefs = {"treble"},
      range = "G3 A7",
      program = 40,
      sustains = true,
    },
    {
      id = "viola",
      en = "Viola/Violas/Vla.",
      it = "Viola/Viole/Vle.",
      de = "Bratsche/Bratschen/Br.",
      fr = "Alto/Altos/Alt.",
      es = "Viola/Violas/Vla.",
      also = "va, violen, alto viola",
      clefs = {"alto"},
      range = "C3 E6",
      program = 41,
      sustains = true,
    },
    {
      id = "cello",
      en = "Violoncello/Violoncellos/Vc.",
      it = "Violoncello/Violoncelli/Vc.",
      de = "Violoncello/Violoncelli/Vc.",
      fr = "Violoncelle/Violoncelles/Vc.",
      es = "Violonchelo/Violonchelos/Vc.",
      also = "cello, cellos, celli, vcl, vlc, violoncelo, violoncelos",
      clefs = {"bass"},
      range = "C2 A5",
      program = 42,
      sustains = true,
    },
    {
      id = "double-bass",
      en = "Double bass/Double basses/Cb.",
      it = "Contrabbasso/Contrabbassi/Cb.",
      de = "Kontrabass/Kontrabässe/Kb.",
      fr = "Contrebasse/Contrebasses/Cb.",
      es = "Contrabajo/Contrabajos/Cb.",
      also = "contrabass, contrabasses, string bass, upright bass, bass, basses, basso, bassi, violone, d b, k b, basse, bajo, bajos, bässe",
      clefs = {"bass"},
      written = "C octave",
      range = "E1 G4",
      program = 43,
      sustains = true,
    },
    {
      id = "continuo",
      en = "Continuo/Continuos/B. C.",
      it = "Basso continuo/Bassi continui/B. c.",
      de = "Generalbass/Generalbässe/B. c.",
      fr = "Basse continue/Basses continues/B. c.",
      es = "Bajo continuo/Bajos continuos/B. c.",
      also = "basso continuo, figured bass, thoroughbass",
      clefs = {"bass"},
      range = "C2 E4",
      program = 6,
    },
    {
      id = "strings",
      en = "Strings/Strings/Str.",
      it = "Archi/Archi/Ar.",
      de = "Streicher/Streicher/Str.",
      fr = "Cordes/Cordes/Crd.",
      es = "Cuerdas/Cuerdas/Crd.",
      program = 48,
      sustains = true,
    },
  },
}

--- The letters with an accent, small and capital, by what stands for them.
local ACCENTS: {string: string} = {
  a = "àáâãäåÀÁÂÃÄÅ",
  c = "çÇ",
  e = "èéêëÈÉÊË",
  i = "ìíîïÌÍÎÏ",
  n = "ñÑ",
  o = "òóôõöÒÓÔÕÖ",
  oe = "œŒ",
  ss = "ß",
  u = "ùúûüÙÚÛÜ",
  b = "♭",
  ["#"] = "♯",
  [" "] = "’‘–",
  [""] = "°ºª",
}
local LETTER = "[%z\1-\127\194-\244][\128-\191]*"
local plain: {string: string} = {}
for to, letters in pairs(ACCENTS) do
  for letter in letters:gmatch(LETTER) do
    plain[letter] = to
  end
end

--- A name in small letters with no accent, its words with one space
--- between them.
local function fold(text: string): string
  local out = text:gsub("[\194-\244][\128-\191]*", plain):lower():gsub("[%s%.,;:'\"_/()-]+", " ")
  return (out:gsub("^ ", ""):gsub(" $", ""))
end

--- One, many and short.
local function forms(names: string): string, string, string
  return names:match("^([^/]*)/([^/]*)/(.*)$")
end

local function names_of(row: Row, language: string): string
  return (row as {string: string})[language]
end

local function make_index(): Index
  local made: Index = {names = {}, long = {}, written = {}, place = {}, id = {}}
  local function put(row: Row, language: string, text: string, brief: boolean)
    local key = fold(text)
    local list = made.names[key]
    if not list then
      list = {}
      made.names[key] = list
      if #key > 2 and not brief then
        made.long[#made.long + 1] = key
      end
    end
    for _, name in ipairs(list) do
      if name.row == row then
        name.languages[#name.languages + 1] = language
        return
      end
    end
    local name: Name = {row = row, language = language, text = text, languages = {language}}
    list[#list + 1] = name
    if not brief then
      made.written[#made.written + 1] = name
    end
  end
  for i, row in ipairs(M.rows) do
    made.place[row], made.id[row.id] = i, row
    for _, language in ipairs(M.languages) do
      local names = names_of(row, language)
      if names then
        local one, many, short = forms(names)
        put(row, language, one, false)
        put(row, language, many, false)
        put(row, language, short, true)
      end
    end
    for text in (row.also or ""):gmatch("[^,]+") do
      put(row, "", (text:match("^%s*(.-)%s*$")), not text:find(LETTER:rep(3)))
    end
  end
  return made
end

local kept: Index
local function index(): Index
  kept = kept or make_index()
  return kept
end

M.rows = {}
for _, family in ipairs(M.families) do
  for _, row in ipairs(ROWS[family.name]) do
    row.family = family.name
    M.rows[#M.rows + 1] = row
  end
end

--- Put an instrument in the table, after the others of its family. A row
--- with the id of one that is there takes its place.
function M.add(row: Row)
  local place = 0
  for _, family in ipairs(M.families) do
    if family.name == row.family then
      place = #M.rows + 1
    end
  end
  if not row.id or place == 0 or not (row.en and forms(row.en)) then
    error("an instrument has an `id`, a `family` of `instruments.families` and its names, `en = \"Lute/Lutes/Lt.\"`", 2)
  end
  local last = false
  for i, other in ipairs(M.rows) do
    if other.id == row.id then
      M.rows[i], kept = row, nil
      return
    end
    if other.family == row.family then
      place, last = i + 1, true
    elseif not last then
      place = #M.rows + 1
    end
  end
  table.insert(M.rows, place, row)
  kept = nil
end

--- The instrument of an id, or nil.
function M.get(id: string): Row
  return id and index().id[id]
end

--- The name of one of an instrument in a language, English when it has none.
function M.name(row: Row, language?: string): string
  local one = forms(language and names_of(row, language) or row.en)
  return one
end

--- The name of an instrument as a word of a sentence: a German one keeps its
--- capital.
function M.word(row: Row, language?: string): string
  local name = M.name(row, language)
  return language == "de" and name or (name:gsub("^%u", string.lower))
end

--- Whether two names differ only in capitals, accents and points.
function M.same(a: string, b: string): boolean
  return fold(a) == fold(b)
end

--- The place of an instrument in a score, and that of its family.
function M.place(row: Row): integer, integer
  for i, family in ipairs(M.families) do
    if family.name == row.family then
      return index().place[row], i
    end
  end
  return index().place[row], #M.families + 1
end

local NOTES: {string: integer} = {C = 0, D = 2, E = 4, F = 5, G = 7, A = 9, B = 11}

--- The lowest and the highest note of an instrument, or nil.
function M.range_of(row: Row): integer, integer
  local ends: {integer} = {}
  for letter, sign, octave in (row.range or ""):gmatch("(%u)([#b]?)(%d)") do
    local pitch = NOTES[letter] + (math.tointeger(tonumber(octave)) + 1) * 12
    ends[#ends + 1] = pitch + (sign == "#" and 1 or sign == "b" and -1 or 0)
  end
  return ends[1], ends[2]
end

--- The keys as the languages write them, folded. A `b` is the German name
--- of B flat, the key of clarinets and trumpets: B natural is `h`.
local KEYS: {string: string} = {
  h = "B", es = "Eb", as = "Ab", des = "Db", ges = "Gb", fis = "F#", cis = "C#", gis = "G#", dis = "D#", ut = "C"
}
local SYLLABLES: {string: string} = {
  ["do"] = "C",
  re = "D",
  mi = "E",
  fa = "F",
  sol = "G",
  la = "A",
  si = "B",
  c = "C",
  d = "D",
  e = "E",
  f = "F",
  g = "G",
  a = "A",
  b = "B",
}
for name, letter in pairs(SYLLABLES) do
  KEYS[name] = name == "b" and "Bb" or letter
  KEYS[name .. "b"] = letter .. "b"
  KEYS[name .. "#"] = letter .. "#"
end
local SIGNS: {string: string} = {
  flat = "b", bemolle = "b", bemol = "b", b = "b", sharp = "#", diesis = "#", diese = "#", sostenido = "#", ["#"] = "#"
}

--- The key at word `i`, and the place after it. Nil for none.
local function key_at(words: {string}, i: integer): string, integer
  local letter, sign = SYLLABLES[words[i] or ""], SIGNS[words[i + 1] or ""]
  if letter and sign then
    return letter .. sign, i + 2
  end
  return KEYS[words[i] or ""], i + 1
end

local BEFORE_KEY: {string: boolean} = {["in"] = true, en = true, em = true}
--- The words after the key of a horn that say in which octave it sounds.
local OCTAVES: {string: string} = {
  basso = "octave",
  bas = "octave",
  tief = "octave",
  low = "octave",
  grave = "octave",
  octave = "octave",
  alto = "high",
  haut = "high",
  hoch = "high",
  high = "high",
}

--- The words of a name that tell players apart and not instruments, and the
--- number that some of them say.
local PLAYERS: {string: boolean} = {}
for word in (
  "i ii iii iv v vi vii viii and und et y & + solo soli sola tutti first second primo secondo primi secondi "
  .. "prima seconda erste zweite div divisi divise divisés divises geteilt unis pupitre"
):gmatch("%S+") do
  PLAYERS[word] = true
end
local NUMBERS: {string: string} = {
  primo = "1",
  primi = "I",
  prima = "1",
  first = "1",
  erste = "1",
  secondo = "2",
  secondi = "II",
  seconda = "2",
  second = "2",
  zweite = "2",
}
--- The words between the numbers of two players.
local JOINS: {string: boolean} = {e = true, ["and"] = true, und = true, et = true, y = true, ["&"] = true, ["+"] = true}

local function is_player(word: string): boolean
  return PLAYERS[word]
    or word:match("^%d+%a?%a?%a?$") ~= nil
    or word:match("^%d+[%+&]%d+$") ~= nil
    or word:match("^a%d$") ~= nil
end

local function words_of(text: string): {string}
  local out: {string} = {}
  for word in text:gmatch("%S+") do
    out[#out + 1] = word
  end
  return out
end

--- The words of a folded name without those of its key and its players,
--- and the key that `in` stands before.
local function core_of(folded: string): {string}, string
  local words = words_of(folded)
  local out: {string} = {}
  local key: string
  local i = 1
  while i <= #words do
    local found, after: string, integer = nil, i + 1
    if BEFORE_KEY[words[i]] then
      found, after = key_at(words, i + 1)
    end
    if found then
      if OCTAVES[words[after]] then
        found, after = found .. " " .. OCTAVES[words[after]], after + 1
      end
      key = key or found
      local again = true
      while again do
        local next_key = JOINS[words[after]] and after + 1 or after
        again = key_at(words, next_key) ~= nil and (next_key > after or not is_player(words[after]))
        after = again and select(2, key_at(words, next_key)) as integer or after
      end
      i = after
    else
      local between = words[i] == "e" and words[i - 1] and is_player(words[i - 1])
      local desk = words[i] == "a" and words[i - 1] and (words[i + 1] or ""):find("^%d$")
      if not (is_player(words[i]) or between or desk) then
        out[#out + 1] = words[i]
      end
      i = i + 1
    end
  end
  return out, key
end

--- The instruments that have a folded name, and the key that it gives.
local function named(folded: string): {Name}, string
  local all = index().names
  if all[folded] then
    return all[folded]
  end
  local words, key = core_of(folded)
  local list = all[table.concat(words, " ")]
  if list or key then
    return list, key
  end
  local first, from = key_at(words, 1)
  list = first and all[table.concat(words, " ", from)]
  if list then
    return list, first
  end
  for length = 2, 1, -1 do
    local last, after = key_at(words, math.max(#words - length + 1, 1))
    list = last and after == #words + 1 and all[table.concat(words, " ", 1, #words - length)] or nil
    if list then
      return list, last
    end
  end
end

--- Whether an instrument can be in a key: a violin in F is no name.
local function has_key(row: Row, key: string): boolean
  if not key or row.as_sounds then
    return true
  elseif key:find(" ") then
    return row.id == "horn"
  end
  return row.written ~= nil or key == "C"
end

--- The names of the table that stand in a text as words, folded, the
--- longest first, without the ones inside a longer one: `most` of them.
local function held_in(text: string, most: integer): {string}
  local left = " " .. fold(text):gsub("%d+", " ") .. " "
  local out: {string} = {}
  repeat
    local best: string
    for _, key in ipairs(index().long) do
      local longer = not best or #key > #best
      if longer and (left:find(" " .. key .. " ", 1, true) or left:find(" " .. key .. "s ", 1, true)) then
        best = key
      end
    end
    if best then
      out[#out + 1] = best
      local from = left:find(" " .. best, 1, true)
      left = left:sub(1, from) .. ". " .. left:sub(from + #best + 1):gsub("^s ", " ")
    end
  until not best or #out == most
  return out
end

--- Each instrument that a name can mean, in the order of the table. With
--- `loose`, the longest name in the text counts when the whole is none.
local function readings(text: string, loose?: boolean): {Reading}
  local list, key = named(fold(text))
  if not list and loose then
    local best = held_in(text, 1)[1]
    list, key = best and index().names[best], nil
  end
  local out: {Reading} = {}
  local rows: {Row} = {}
  for _, name in ipairs(list or {}) do
    if has_key(name.row, key) then
      out[#out + 1] = {row = name.row, key = key, language = name.language, others = {}, languages = name.languages}
      rows[#rows + 1] = name.row
    end
  end
  for _, reading in ipairs(out) do
    reading.shared = #out > 1
    for _, row in ipairs(rows) do
      if row ~= reading.row then
        reading.others[#reading.others + 1] = row
      end
    end
  end
  return out
end

--- Whether a name can be that of an instrument.
function M.can_mean(text: string, row: Row): boolean
  for _, reading in ipairs(readings(text)) do
    if reading.row == row then
      return true
    end
  end
  return false
end

--- The instrument of a name that several have, when nothing beside it says
--- which one is meant.
local USUAL: {string: boolean} = {["double-bass"] = true, baritone = true, alto = true}
local VOICES = "voices"

--- The reading of a family, else the usual one.
local function usual(list: {Reading}, family?: string): Reading
  for _, reading in ipairs(list) do
    if reading.row.family == family then
      return reading
    end
  end
  for _, reading in ipairs(list) do
    if USUAL[reading.row.id] then
      return reading
    end
  end
  return list[1]
end

--- What a name says, or nil when the table does not have it. `beside` is
--- the family that a name of two instruments is read in.
function M.read(text: string, beside?: string): Reading
  return usual(readings(text), beside)
end

--- The instrument of the longest name that stands in a text as words, for a
--- part that the user named freely ("Lead Violin 2"), or nil.
function M.guess(text: string, beside?: string): Reading
  return usual(readings(text, true), beside)
end

--- Who an instrument plays with, for the names that several have: the
--- singers of a choir, a band, or its family.
local function company(row: Row): string
  return row.band and "band" or row.id == "voice" and "a voice" or row.family
end

--- The language that most of the names are in, English for none.
function M.language(read: {integer: Reading}): string
  local count: {string: integer} = {}
  for _, reading in pairs(read) do
    for _, language in ipairs(reading.languages) do
      count[language] = (count[language] or 0) + 1
    end
  end
  local best = "en"
  for _, language in ipairs(M.languages) do
    if (count[language] or 0) > (count[best] or 0) then
      best = language
    end
  end
  return best
end

--- The family of an instrument in words: "keyboards and plucked instruments".
function M.family(row: Row): string
  return row.family == "keyboards" and "keyboards and plucked instruments" or row.family
end

--- What stands in a score with a name of several instruments.
local record Company
  band: boolean
  --- Only singers and those who play for them, as a piano.
  song: boolean
  language: string
end

local function company_of(out: {integer: Reading}, count: integer): Company
  local all: Company = {band = false, song = true}
  local seen = false
  for i = 1, count do
    local reading = out[i]
    if reading then
      local with = company(reading.row)
      all.band = all.band or with == "band"
      all.song = all.song and (reading.row.family == VOICES or with == "keyboards")
      seen = true
    end
  end
  all.language = M.language(out)
  all.song = all.song and seen
  return all
end

--- The reading of a name of several instruments, by the ones beside it: the
--- bass after a tenor sings, the one after a cello is a string bass, and the
--- one of a band is a guitar.
local function by_company(list: {Reading}, before: Reading, after: Reading, all: Company): Reading
  local function of(with: string): Reading
    for _, reading in ipairs(list) do
      if company(reading.row) == with then
        return reading
      end
    end
  end
  local near = before and of(company(before.row)) or after and of(company(after.row))
  if near then
    return near
  end
  local band, voice = of("band"), of(VOICES)
  if band and all.band then
    return band
  elseif voice and all.song then
    return voice
  end
  local string = of("strings")
  for _, language in ipairs(string and string.languages or {}) do
    if language == all.language then
      return string
    end
  end
  return usual(list)
end

--- What each name of a list says. A name that several instruments have is
--- read by the ones beside it and by the whole list. What is `known` of a
--- name comes first: the instrument that its part has, and a singer for a
--- word after the name of a person. With `loose`, a name is guessed.
function M.read_all(names: {string}, known?: {integer: Known}, loose?: boolean): {integer: Reading}
  local out: {integer: Reading} = {}
  local open: {integer: {Reading}} = {}
  for i, name in ipairs(names) do
    local list = readings(name, loose)
    local about = known and known[i] or {}
    for _, reading in ipairs(list) do
      if reading.row == about.row or not about.row and about.person and reading.row.family == VOICES then
        out[i] = out[i] or reading
      end
    end
    if not out[i] and #list > 1 then
      open[i] = list
    elseif not out[i] then
      out[i] = list[1]
    end
  end
  local all = company_of(out, #names)
  for i = 1, #names do
    if open[i] then
      out[i] = by_company(open[i], out[i - 1], out[i + 1], all)
    end
  end
  return out
end

--- How many letters differ between two names, or `most` when more do.
local function distance(a: string, b: string, most: integer): integer
  if math.abs(#a - #b) >= most then
    return most
  end
  local row: {integer} = {}
  for j = 0, #b do
    row[j] = j
  end
  for i = 1, #a do
    local corner = row[0]
    row[0] = i
    for j = 1, #b do
      local cost = corner + (a:byte(i) == b:byte(j) and 0 or 1)
      corner = row[j]
      row[j] = math.min(cost, corner + 1, row[j - 1] + 1)
    end
  end
  return math.min(row[#b], most)
end

--- A name that is like a text, and how many letters differ.
local record Near
  far: integer
  place: integer
  name: Name
end

--- The names of the table that are most like a text, one for an instrument,
--- the nearest first.
function M.near(text: string): {string}
  local want = table.concat((core_of(fold(text))), " ")
  local found: {Near} = {}
  local most = math.max(1, #want // 3)
  for i, name in ipairs(index().written) do
    local key = fold(name.text)
    local starts = #want > 1 and key:sub(1, #want) == want
    local far = starts and 1 or distance(want, key, most + 1)
    if far <= most then
      found[#found + 1] = {far = far, place = i, name = name}
    end
  end
  table.sort(
    found, function(a: Near, b: Near): boolean return a.far < b.far or a.far == b.far and a.place < b.place end
  )
  local out: {string} = {}
  local seen: {Row: boolean} = {}
  local texts: {string: boolean} = {}
  local function offer(name: Name)
    local folded = fold(name.text)
    if #out < 3 and not seen[name.row] and not texts[folded] then
      seen[name.row], texts[folded] = true, true
      out[#out + 1] = name.text
    end
  end
  for _, held in ipairs(held_in(text, 3)) do
    offer(index().names[held][1])
  end
  for _, near in ipairs(found) do
    offer(near.name)
  end
  return out
end

--- Every name that is not a short one: those of `language`, then those of
--- the other languages, then those of `also`, each in the order of a score.
--- With `shortest`, a shorter name comes before a longer one of its group:
--- what a few letters most likely mean ("Corn": Corno, Corno inglese).
function M.words(language: string, shortest: boolean): {string}
  local groups: {{string}} = {{}, {}, {}}
  local seen: {string: boolean} = {}
  for _, name in ipairs(index().written) do
    local group = groups[name.language == language and 1 or name.language == "" and 3 or 2]
    if not seen[name.text] then
      group[#group + 1], seen[name.text] = name.text, true
    end
  end
  local out: {string} = {}
  for _, group in ipairs(groups) do
    if shortest then
      local place: {string: integer} = {}
      for i, name in ipairs(group) do
        place[name] = place[name] or i
      end
      table.sort(group, function(a: string, b: string): boolean return #a < #b or #a == #b and place[a] < place[b] end)
    end
    table.move(group, 1, #group, #out + 1, out)
  end
  return out
end

--- The number of a player that a word of a name says, or nil.
local function number_of(word: string): string
  local bare = word:gsub("^%(", ""):gsub("[%.,%)]+$", "")
  local digits = bare:match("^(%d+)%l*$") or bare:gsub("[°ºª\194]", ""):match("^(%d+)$")
  if digits or bare:find("^[IV]+$") then
    return digits or bare
  end
  local first, second = bare:match("^(%d+)[%.%-/&+](%d+)$")
  if not first then
    first, second = bare:match("^([IV]+)[%./&+%-]([IV]+)$")
  end
  return first and first .. "." .. second or NUMBERS[bare:lower()]
end

--- A name taken apart at the number of its player: "Corno 1 in Fa" is
--- "Corno", "1" and "in Fa". The number is nil for none. The count of the
--- players before a name ("2 Flauti") is a part of the name.
function M.player(text: string): string, string, string
  if index().names[fold(text)] then
    return text, nil, ""
  end
  local words = words_of(text)
  for i = words[1] and words[1]:find("^%d+$") and 2 or 1, #words do
    local number = words[i - 1] ~= "a" and number_of(words[i])
    if number and #words > 1 then
      local last = i
      while words[last + 1] do
        local at = JOINS[words[last + 1]:lower()] and last + 2 or last + 1
        local more = words[at] and number_of(words[at])
        if not more then
          break
        end
        number, last = number .. "." .. more, at
      end
      return table.concat(words, " ", 1, i - 1), number, table.concat(words, " ", last + 1)
    end
  end
  return text, nil, ""
end

--- A name without the number of its player: "Corno in Fa".
function M.without_player(text: string): string, string
  local before, number, after = M.player(text)
  return (before .. " " .. after):match("^%s*(.-)%s*$"), number
end

--- The reading of a name for the instrument that its part has.
local function reading_for(text: string, row: Row): Reading
  local list = readings(text, true)
  for _, reading in ipairs(list) do
    if reading.row == row then
      return reading
    end
  end
  return usual(list)
end

--- The parts of a short name.
local record Short
  count: string
  word: string
  key: string
  number: string
  --- The key stands in it: another staff has the same name in another key.
  keyed: boolean
  --- The word that `word` shortens, when the name says no instrument.
  whole: string
end

local function short_of(text: string, row?: Row): Short
  local out: Short = {count = text:match("^%s*(%d+)%s")}
  out.number = select(2, M.player(text)) as string
  local read = reading_for(text, row)
  if read then
    local _, _, brief = forms(names_of(read.row, read.language) or read.row.en)
    out.word, out.key = brief, read.key
    return out
  end
  out.whole = text:match("^%s*(%S+)") or ""
  if #out.whole <= 4 then
    return {word = text}
  end
  out.word = out.whole:match("^" .. LETTER:rep(3)) .. "."
  return out
end

local function short_text(short: Short): string
  return (short.count and short.count .. " " or "")
    .. short.word
    .. (short.keyed and short.key and " in " .. short.key:match("^%S+") or "")
    .. (short.number and " " .. short.number or "")
end

--- A short name: that of the instrument in the language of the name, with
--- the number of the players. An unknown name gives its first letters. `row`
--- is the instrument, where the name can mean several.
function M.short(text: string, row?: Row): string
  return short_text(short_of(text, row))
end

--- The short names of the staves of a score, no two of them the same. Two
--- that are get the key of the instrument, more letters of a name, or a
--- number. No name is one of `taken`.
function M.shorts(names: {string}, rows: {integer: Row}, taken: {string: boolean}): {string}
  local shorts: {Short} = {}
  local out: {string} = {}
  for i, name in ipairs(names) do
    shorts[i] = short_of(name, rows[i])
    out[i] = short_text(shorts[i])
  end
  local function each_same(change: function(short: Short): string)
    local count: {string: integer} = {}
    for _, text in ipairs(out) do
      count[text] = (count[text] or 0) + 1
    end
    for i, text in ipairs(out) do
      if count[text] > 1 or taken[text] then
        out[i] = change(shorts[i])
      end
    end
  end
  local keys: {string: {string: boolean}} = {}
  for i, text in ipairs(out) do
    keys[text] = keys[text] or {}
    keys[text][shorts[i].key or ""] = true
  end
  for i, text in ipairs(out) do
    local first = next(keys[text])
    shorts[i].keyed = next(keys[text], first) ~= nil
  end
  each_same(function(short: Short): string return short_text(short) end)
  for letters = 4, 8 do
    each_same(
      function(short: Short): string
        local longer = short.whole
          and short.whole:match("^" .. LETTER:rep(letters) .. "(.+)$")
          and short.whole:match("^" .. LETTER:rep(letters))
        short.word = longer and longer .. "." or short.whole or short.word
        return short_text(short)
      end
    )
  end
  local count: {string: integer} = {}
  local used = util.merge(taken, {})
  for _, text in ipairs(out) do
    count[text] = (count[text] or 0) + 1
    used[text] = true
  end
  for i, text in ipairs(out) do
    if count[text] > 1 or taken[text] then
      local n = 0
      repeat
        n = n + 1
        out[i] = text .. (not text:find("%d$") and " " .. n or n <= 26 and string.char(96 + n) or "." .. n)
      until not used[out[i]]
      used[out[i]] = true
    end
  end
  return out
end

--- The semitones of a key below C ("Bb": 2), from 0 to 11.
local function below_c(key: string): integer
  local letter, sign = key:match("^(%u)([#b]?)")
  return (-(NOTES[letter] + (sign == "#" and 1 or sign == "b" and -1 or 0))) % 12
end

--- How an instrument in a key is written, as `:staff.transpose` takes it.
--- Nil when it is written as it sounds. A key says no octave. It is the
--- smallest interval that is not more than a fifth from the usual one of the
--- instrument: a bass trumpet, in B flat a ninth above its sound, is in E
--- flat a sixth above it.
function M.written(row: Row, key: string): string
  if not row.written or not key then
    return row.written
  elseif key:find(" ") then
    return (key:gsub(" high$", ""))
  elseif row.keys and row.keys[key] then
    return row.keys[key]
  end
  local above = row.written:find(" up", 1, true) ~= nil
  local octaves = row.written:find("octave", 1, true) and 1 or 0
  octaves = math.tointeger(tonumber(row.written:match("(%d) octaves"))) or octaves
  local lower = below_c(row.written)
  local usual_one = lower + 12 * (above and -octaves - (lower > 0 and 1 or 0) or octaves)
  local fall = below_c(key)
  local best = 1000
  for octave = -4, 4 do
    local semis = fall + 12 * octave
    if math.abs(semis - usual_one) <= 7 and math.abs(semis) < math.abs(best) then
      best = semis
    end
  end
  local count = best >= 0 and best // 12 or -best // 12
  return key
    .. (best < 0 and " up" or "")
    .. (count == 0 and "" or count == 1 and " octave" or " " .. count .. " octaves")
end

--- The program of General MIDI of a name, counted from 0. A part that
--- `sings` is a voice: "Basso" is the name of a singer and of a string bass.
function M.program(text: string, sings?: boolean): integer
  local read = M.guess(text, sings and VOICES or nil)
  return read and read.row.program or sings and index().id.voice.program or nil
end

--- Whether a name is that of a singer.
function M.is_voice(text: string): boolean
  local read = M.guess(text)
  return read ~= nil and read.row.family == VOICES
end

--- The MIDI note of a drum by its name, or nil.
function M.drum(text: string): integer
  local read = text and M.guess(text)
  return read and read.row.drum
end

--- Where the drums stand that have no row of their own.
local PLACES: {integer: string} = {[35] = "F4", [40] = "C5", [41] = "G4", [47] = "C5", [57] = "A5x", [59] = "F5x"}
--- The drum that is meant by a place where several stand.
local FIRST: {integer: boolean} = {[36] = true, [37] = true, [38] = true, [42] = true, [49] = true, [51] = true}
local STEPS: {string: integer} = {C = 0, D = 1, E = 2, F = 3, G = 4, A = 5, B = 6}

local drums: {integer: Place} = {}
local standing: {string: integer} = {}

local function put_drum(pitch: integer, place: string)
  local letter, octave, head = place:match("^(%u)(%d)(x?)$")
  drums[pitch] = {step = STEPS[letter], octave = math.tointeger(tonumber(octave)), head = head ~= "" and head or nil}
  local key = STEPS[letter] .. ":" .. octave .. ":" .. head
  if not standing[key] or FIRST[pitch] then
    standing[key] = pitch
  end
end
for pitch, place in pairs(PLACES) do
  put_drum(pitch, place)
end
for _, row in ipairs(M.rows) do
  if row.place then
    put_drum(row.drum, row.place)
  end
end

--- Where a drum stands on the staff. One with no place stands on the lowest
--- line.
function M.drum_place(pitch: integer): Place
  return drums[pitch] or {step = 2, octave = 4}
end

--- The drum that stands at a place with a notehead ("x" or nil), or nil.
function M.drum_at(step: integer, octave: integer, head: string): integer
  return standing[step .. ":" .. octave .. ":" .. (head or "")]
end

return M
