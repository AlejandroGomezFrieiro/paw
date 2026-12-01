# The chain language

The chain language is a text form of the graph of one part. A text names the nodes of the part, such as its strips, buses, sends and producers, and the wires that join them to each other and to lanes. A strip holds its inserts, which are a chain of devices with splits, branches and modulators. A person or a program can read and write the text, and the crate `chain-syntax` parses, prints, formats and checks it.

The language names no host, so any program that hosts devices can use it. Each host gives its kinds of stream, device, split, modulator and producer in a [schema](chain-schema.md), and the check reads that schema. A host can also give a context for one text: the lanes of the part, and the lanes and nodes of other parts.

The reference describes version 2 of the language. A reader of version 2 also reads a text of version 1, which is the inserts of one strip, with the header `chain 1`.

paw writes its schema with `paw chain schema` (see [the programs and their options](programs.md)).

The examples below use the kinds of a small example host. Its devices are `synth`, `arp`, `eq`, `compressor`, `saturation`, `gate`, `delay` and `limiter`, its splits are `rack`, `layer` and `band`, and its modulators are `macro` and `lfo`. Its producers are `render`, `midi-keys`, `singer`, `pitch`, `avatar`, `mono` and `stereo`, and its inputs are `audio-in` and `midi-in`. A test of the crate checks that each example parses with no error, passes the check against the schema of the example host, and is already in the format that the formatter writes.

## A whole part

```chain
chain 2 "Violin I" rev=a41c07
-- the notes play the synth, and the room mic has its own strip
strip #1 "Violin I" gain=-3dB
  synth #2 voices=4
  eq #3 hp=120Hz
  compressor #4 ratio=3 key=@"Drums/Kick"
strip #5 "Room"
bus #6 "Section"
send #7 "To hall" level=-12dB
producer midi-keys #9 smooth=20ms
producer pitch #11
"Notes" -> #1
"Room" -> #5
"Volume" -> #1.gain
#1 -> #6
#5 -> #6
#1 -> #7
#7 -> @"Strings/Bus"
#6 -> @"Strings/Bus"
"Notes" -> #9.notes
#9 => "Keys"
"Room" -> #11
#11 => @"Strings/Violin I/Notes"
checks
  latency <= 6ms
```

## A whole chain of inserts

A strip, a bus and the master hold a chain of inserts. The examples of the inserts below use version 1, where the whole text is the chain of one strip, so that they stay short.

```chain
chain 1 "Gtr bus"
-- the bus of the four guitars
eq #2 hp=90Hz lp=9kHz
band #8 "Tame" xover=150Hz,2.5kHz
  | Low #81
    compressor #5 ratio=4 threshold=-20dB key=@in
  | High #82 gain=-1dB
    saturation #6 drive=12dB curve=tube -- a little grit
layer #9 "Crush"
  | Dry
  | Crush gain=-12dB
    compressor #10 ratio=20 attack=0.1ms key=@2
rack #20 "Glue"
  saturation #21 drive=2dB curve=tape
  mods
    macro #31 "glue" value=40% -> #21.drive +6dB
mods
  lfo #30 sync=1/4 -> #81.gain -3dB, #9.mix +10%
checks
  latency <= 6ms
```

## Lines and indents

A text is a list of lines. Each line holds one item: the header, a node line, a wire, a node, a branch, a `mods` or `checks` line, a modulator or a check. A line can end with a comment, and a line can hold only a comment or nothing.

The indent of a line says what it belongs to. Each step of indent is two spaces, and a tab in an indent is an error. A line goes one step under the line that holds it:

| Line | What goes one step under it |
| --- | --- |
| A `strip`, `bus` or `master` line | Its inserts: nodes in series, and one `mods` line |
| A `send`, `vca`, `producer` or `io` line, or a wire | Nothing |
| A node of a split kind | Branches (`|` lines), or nodes when the split has one branch, and one `mods` line |
| A branch | The nodes of the branch, in series |
| `mods` | Modulators |
| `checks` | Checks |
| A device, a modulator or a check | Nothing |

In version 2, the top level holds the node lines, the wires and one `checks` line. In version 1, the top level holds the nodes of one chain in series, one `mods` line and one `checks` line. A split holds either branches or nodes, not both. A split with nodes and no `|` line has one branch, and a `rack` is such a split.

## Streams, ports and wires

A wire carries a stream of one kind, such as audio, MIDI or a curve. The schema of the host names the kinds of stream and their properties, such as the number of channels of audio. Each kind of node has inputs and outputs, which are called ports, and each port carries one kind of stream. A port can ask for values of the properties of its stream, for example a singer that needs MIDI with lyrics.

A wire has one of two arrows:

- `->` is a live wire. The host computes its signal as it plays.
- `=>` is a store wire. A lane keeps its result, so it always ends at a lane.

A wire with no port after the id of a node joins the main ports. Each kind has at most one main input and one main output of each stream, and the check picks the pair whose streams meet. A wire can name a port, such as `#9.notes`, or a parameter at its end, such as `#1.gain`. A stream that the schema marks as one that controls, such as a curve, can move a parameter.

The check compares the type at each end of a wire. When the two ends differ, the wire is still right when the schema has a converter from one type to the other, because the host puts the converter on the wire. Otherwise the check gives the error `E213`, and the message names the property or the stream that is missing.

Each kind runs in a tier: `live` as the host plays, `kernel` in the host as its source changes, or `bake` in a job whose result a lane keeps. An insert runs live. A producer of tier `kernel` or `bake` reaches the live graph only through a lane, so its live wires go only to other producers that do not run live.

Inside a strip, the inserts take the streams that come into the strip, and each insert passes on each stream that it does not take. So MIDI passes an equalizer and reaches the synth after it. An insert whose main input no stream before it gives is an error.

The check needs the context of the text to know the type of a lane or of an outside end. With no context, or with a lane that the context does not have, the check gives the warning `W302` and does not check the type.

## Grammar

The grammar is in EBNF. The rules describe one line at a time, and the table above gives the indents.

```ebnf
chain       = header , { line } ;
header      = "chain" , version , [ name ] , { field } ;
line        = indent , ( graph-node | wire | node | branch | mods | modulator | checks | check ) , [ comment ] ;
graph-node  = role , [ kind ] , [ id ] , [ name ] , { field } ;
role        = "strip" | "bus" | "master" | "send" | "vca" | "producer" | "io" ;
wire        = end , arrow , end ;
arrow       = "->" | "=>" ;
end         = id , [ "." , port ] | lane | outside ;
port        = key ;
lane        = quoted ;
outside     = "@" , quoted ;
node        = kind , [ id ] , [ name ] , [ linked ] , { field } , [ keeps ] ;
linked      = "link" , definition ;
definition  = word | quoted ;
keeps       = "keeps" , key , { "," , key } ;
branch      = "|" , [ branch-name ] , [ id ] , { field } , [ keeps ] ;
mods        = "mods" ;
modulator   = kind , [ id ] , [ name ] , { field } , [ keeps ] , [ "->" , link , { "," , link } ] ;
link        = target , value ;
checks      = "checks" ;
check       = value , { value } , compare , value , [ "+-" , value ] ;
field       = key , "=" , value , { "," , value } ;
kind        = word | quoted ;
key         = word | quoted ;
name        = quoted ;
branch-name = word | quoted ;
id          = "#" , id-char , { id-char } ;
target      = id , "." , key ;
value       = number | note | word | quoted | reference ;
number      = [ "+" | "-" ] , digit , { digit } , [ "." , digit , { digit } ] , [ unit ] ;
unit        = "dB" | "Hz" | "kHz" | "ms" | "s" | "%" | "st" ;
note        = digit , { digit } , "/" , digit , { digit } , [ "." | "t" ] ;
reference   = "@" , id-char , { id-char } | outside ;
compare     = "<" | "<=" | "=" | ">=" | ">" ;
word        = letter , { letter | digit | "_" | "." | ":" | "/" | "+" | "-" } ;
quoted      = '"' , { character | escape } , '"' ;
comment     = "--" , { character } ;
```

`version` is the number 2, or 1 for a text of version 1. A `graph-node` and a `wire` go only at the top level of version 2.

`id-char` is a letter, a digit, `_` or `-`. `letter` is any letter of any script, or `_`. `indent` is two spaces for each step. `escape` is one of `\"`, `\\`, `\n`, `\t` and `\u{hex}`, where `hex` is the number of a Unicode character in hexadecimal. Spaces separate the tokens of a line, and a line ends at its newline.

## Rules and examples

### `chain`

A text is its header and then its lines. In version 2, the top level is the graph of one part. In version 1, the top level is one chain in series, from its input to its output.

```chain
chain 2
strip #1
  eq #2 hp=80Hz
  compressor #3 threshold=-24dB
"Room" -> #1
```

A reader of version 2 reads the text below as the same strip with no id. The host gives it the strip of the part.

```chain
chain 1
eq #2 hp=80Hz
compressor #3 threshold=-24dB
```

### `graph-node`

A node line names a node of the part's graph. It starts with its role, and then a producer or an input or output names its kind. Then come its id, its name and its fields, as on a node of the inserts. The schema gives the parameters of each role and of each kind.

```chain
chain 2
strip #1 "Lead" gain=-6dB pan=-0.2
bus #2 "Drums"
producer midi-keys #3 smooth=20ms
io audio-in #4 "Mic" channel=2
```

### `role`

| Role | The node | Its kind |
| --- | --- | --- |
| `strip` | Sums its inputs, with a fader, a pan and its inserts | None |
| `bus` | A strip that sums other nodes | None |
| `master` | The strip at the end of the part | None |
| `send` | A level from one node to another | None |
| `vca` | A control of the gains of other nodes | None |
| `producer` | Makes a stream from streams, in its tier | A producer of the schema |
| `io` | An input or an output of the host | An input or output of the schema |

A strip, a bus and the master hold their inserts one step under them.

```chain
chain 2
master #1 gain=-1dB
  limiter #2 ceiling=-1dB
send #3 "To hall" level=-12dB pre=on
vca #4 "Strings"
```

### `wire`

A wire joins two ends with an arrow, one wire on each line. One end at least is a node of the text.

```chain
chain 2
strip #1
bus #2
"Room" -> #1
#1 -> #2
```

### `arrow`

`->` is a live wire, whose signal the host computes as it plays. `=>` is a store wire, whose result a lane keeps. A store wire ends at a lane, and a wire that ends at a lane of the part is always a store wire.

```chain
chain 2
producer render #1
strip #2
#2 -> #1
#1 => "Print"
```

### `end`

An end is a node of the text, with a port or a parameter after a `.`, a lane of the part, or an outside end. The end where a wire arrives can also be an insert of a strip, with one of its parameters or inputs after the `.`: a lane moves a parameter of a device so (`"Cutoff" -> #5.cutoff`).

```chain
chain 2
producer midi-keys #1
strip #2
vca #3
"Notes" -> #1.notes
#1 => "Keys"
#3 -> #2.gain
#2 -> @"Strings/Bus"
```

### `port`

A port names an input or an output of the kind of a node, as the schema gives them. A wire with no port joins the main ports.

```chain
chain 2
producer avatar #1
"Keys" -> #1.keys
"Chords" -> #1.notes
#1.video => "Avatar"
```

### `lane`

A lane of the part is its name in quotes. The context of the text gives the stream of each lane.

```chain
chain 2
strip #1
"Notes" -> #1
"Volume" -> #1.gain
```

### `outside`

An outside end is a lane or a node of another part, by a path in quotes after `@`. The language does not read the path. The host gives it a meaning in the context of the text. An outside end can also be the value of a field of the type `source`.

```chain
chain 2
strip #1
  compressor #2 key=@"Drums/Kick"
#1 -> @"Strings/Bus"
```

#### How paw reads a path

paw reads the path of an outside end as the name of a part, and the
parts are the parts of the song, or of the subproject that holds the
text. A local id after `#` names a node of that part.

| Path | What it names |
| --- | --- |
| `@"Drums"` | the head of the part Drums: its strip, bus or VCA |
| `@"Master"` | the master |
| `@"Drums/Kick"` | the part Kick in the folder Drums |
| `@"Bass#s1"` | the first send of Bass |
| `@"Bass#midi"` | the MIDI output of Bass |
| `@"Duo#l1"` | the first strip of a clip lane of Duo (`:lane.strip`) |
| `@"Bass#12"` | the node 12 of Bass, for example a device |
| `@"Bass#12.gain"` | the port `gain` of the node 12 of Bass. A port follows a local id only. |
| `@"Kick#3"` | when two parts are called Kick, the one whose head is the node 3 |

A path that names no part, two parts, or a part and a lane of its
folder is an error when you write the text in paw. paw writes the
paths again at each save, so a rename shows in each text that names the
part. A file of a part whose path names no part on open keeps the
wire, and the wire plays nothing (see
[Project files](project-files.md)).

When you edit a part graph in paw (`:e paw://part/Bass/devices`), paw
gives the language server the lanes of the part and the outside ends of
the other parts as the context of the text, so a known path gives no
`W302`.
```

### `header`

A part graph (version 2) that paw prints has a `rev` field in its header: the first eight digits of a hash of the text without the `rev`. The text holds the part graph of the part and nothing that changes while the song plays, so the `rev` changes only when someone edits the part graph, and it is the same after the project is closed and opened again. An apply of a text of version 2 with a `rev` that is not the part graph now is refused and changes nothing, unless it is forced. A text with no `rev`, such as one that you write by hand, applies as a text without the check.

The first line that is not a comment is the header. It gives the version of the language, `1`, and it can give a name and fields. The check does not read the name and the fields of the header: the host gives them a meaning.

```chain
chain 1 "Lead vocal" rev="8f3a1c"
eq #1
```

### `line`

Each line after the header is one item, at its indent. A comment can end any line, and a line can hold only a comment. An empty line separates groups of lines, and it means nothing.

```chain
chain 1
-- the cleanup
eq #1 hp=80Hz -- below the voice

compressor #2
```

### `node`

A node is a device or a split. It starts with its kind, then its id, its name and its fields. A linked split has `link` and the name of its definition before its fields, and a line in a linked split can end with `keeps`. The schema of the host says which kinds are splits.

```chain
chain 1
compressor #4 "Glue" threshold=-30dB attack=30ms
```

A node with no id is new. A host gives it an id when it applies the text. A field that a line does not name keeps the default of its parameter.

```chain
chain 1
compressor
```

### `linked`

A split can be an instance of a definition, which the host keeps, such as a rack that several parts share. `link` and the name of the definition come after the name of the split. The lines under the split are the instance as it is now. When the definition changes, the host makes each of its instances again from it. A linked split goes only in a text of version 2, and it can't hold another linked split. `link` and `keeps` are words with no `=` after them, so a parameter called `link` or `keeps` is still a field.

```chain
chain 2
strip #1 "Bass"
  rack #2 "Glue" link "Glue" mix=80% keeps mix
    saturation #3 drive=4dB curve=tape keeps drive
    compressor #4 ratio=3
```

In paw, the definition is the rack template of that name in the project, `templates/rack/Glue.chain`, and the project keeps its rack even when the template file is gone. paw writes `link` on each linked rack of a part graph. If you delete `link` and its name, the apply removes the link of the rack, and the rack keeps its devices. A text can keep a link but it can't make one, so a `link` on a rack that isn't linked to that definition is an error. To add a linked rack, use `:rack.link` (see [Racks](devices-view.md#racks)).

### `definition`

The name of a definition is a word or a quoted text, so `link Glue` and `link "Glue"` are the same. The printer always quotes the name. The text doesn't say which layer of the host holds the definition. A tool finds it as the host finds it, in the nearest layer first.

```chain
chain 2
strip #1
  rack #2 link "Bus glue"
    compressor #3
```

### `keeps`

`keeps` comes at the end of the fields of a line in a linked split, before the links of a modulator. It names the values of the line that the instance keeps when its definition changes. Each key is a key that the line can have: a parameter of a device, a field of a split or of a branch, or a parameter of a modulator. Commas separate the keys. `keeps` outside a linked split is error E219.

```chain
chain 2
strip #1
  layer #2 link "Wide" mix=60% keeps mix
    | Left #3 pan=-1 keeps pan
      delay #4 feedback=45% keeps feedback
    | Right #5 pan=1
    mods
      macro #6 "width" value=30% keeps value -> #3.gain -3dB
```

In paw, a split keeps the values of its kind together, such as the crossovers of a band split, so `keeps` with one of them keeps them all. A value that differs from the definition stays at the next change of the definition, even when `keeps` doesn't name it. Use `:rack.reset` to give an instance each value of its definition again.

### `branch`

A branch starts with `|` and goes one step under its split. It can have a name, an id and fields, and its nodes go one step under it. A branch with no nodes passes the signal on as it is.

```chain
chain 1
layer #1 "Parallel"
  | Dry
  | Crush #12 gain=-9dB
    compressor #2 ratio=20
    saturation #3 drive=18dB
```

### `mods`

`mods` holds the modulators of the split above it, or of the strip above it. In version 1, a `mods` line at the top level holds the modulators of the whole chain. A link of a modulator reaches only the nodes and branches inside its container.

```chain
chain 1
rack #1 "Glue"
  compressor #2
  mods
    macro #3 value=50% -> #2.threshold -12dB
```

### `modulator`

A modulator is a source of change: a macro, an LFO, or another kind of the host. It has a kind, an id, a name and fields, as a node has, and then its links after `->`.

```chain
chain 1
saturation #1
mods
  lfo #2 "wobble" rate=0.5Hz shape=triangle -> #1.drive +3dB
```

### `link`

A link names a parameter of a node and the depth of the change. The depth has a `+` or `-` sign. It is a number in the unit of the parameter (`dB` for a gain, `Hz` for a frequency), a number in `%` of the range of the parameter, or a bare number that is the share of the range (`0.25` is `+25%`). A unit that the parameter does not take is error E204, and so is a unit on a parameter that has no range. The print writes a depth in the unit of the parameter when it has a range, and in `%` when it has none. Commas separate the links of one modulator.

```chain
chain 1
compressor #1
saturation #2
mods
  macro #3 "push" -> #1.threshold -6dB, #2.drive +20%
```

### `checks`

`checks` holds claims about the sound of the chain, which a host can measure. It goes at the top level, after the chain. paw measures them with `paw chain test` (see [the programs and their options](programs.md#the-checks-that-paw-measures)). In a text of version 2, paw measures the inserts of the strip, bus or master of the part.

```chain
chain 1
limiter #1 ceiling=-1dB
checks
  peak <= -1dB
```

### `check`

A check names what it measures, then a comparison and a value, and then the tolerance after `+-`. The language reads checks, and the host measures them.

```chain
chain 1
eq #1
checks
  latency <= 6ms
  gain pink -20dB = 0dB +- 1dB
```

### `field`

A field is a key, `=` and a value. Commas between values make a list. The key and the value have no spaces around the `=`.

```chain
chain 1
band #1 xover=120Hz,2kHz
  | Low
  | Mid
  | High
```

### `kind`

A kind is a word, or a quoted text when it has a character that a word cannot have. Kinds come from the host. A host can name the kinds of a plugin format with a prefix, such as `clap:`, and its schema can let such a kind be missing: the check then gives a warning, and the fields stay as they are written.

```chain
chain 1
"clap:com.example.big comp" #1
clap:com.example.sat #2 drive=9dB
```

### `key`

A key is a word, or a quoted text. A plugin often names its parameters with spaces.

```chain
chain 1
clap:com.example.amp #1 "Input gain"=6dB b1.freq=120Hz
```

### `name`

The name of a node or a modulator is a quoted text, so that it never reads as a kind.

```chain
chain 1
saturation #1 "Fizz \"top\""
```

### `branch-name`

The name of a branch is a word, or a quoted text.

```chain
chain 1
layer #1
  | Close
  | "Far room"
```

### `id`

An id names an item, so that a link or a reference can reach it. Two items cannot have one id, and the id `in` is kept for `@in`.

```chain
chain 1
eq #pre-1
compressor #2b
```

### `target`

A target is the id of a node or a branch, a `.` and the key of a parameter. Targets are the start of each link.

```chain
chain 1
layer #1
  | Wet #11
    saturation #12
mods
  macro #2 -> #11.gain -6dB, #12.drive +3dB
```

### `value`

A value is a number, a note value, a word, a quoted text or a reference. A word and a quoted text are the same value: `tube` and `"tube"` are equal, and the formatter writes the quotes only when a word cannot stand.

```chain
chain 1
delay #1 time=1/8. feedback=40% pingpong=on
saturation #2 curve=tube
```

### `number`

A number has digits, a point and more digits when it has a fraction, and a unit when its parameter has one. A parameter with a unit takes a number with a unit of the same kind, and a parameter with no unit takes a number with no unit.

```chain
chain 1
compressor #1 threshold=-18.5dB ratio=4 attack=0.3ms
```

### `unit`

| Unit | Measures | Notes |
| --- | --- | --- |
| `dB` | Gain | |
| `Hz` | Frequency | The formatter writes 1000 Hz and more in `kHz`. |
| `kHz` | Frequency | A thousand hertz. |
| `ms` | Time | The formatter writes times under a second in `ms`. |
| `s` | Time | |
| `%` | A share of a range | |
| `st` | Pitch | Semitones. |

A number keeps its value in hertz and in seconds, so `2500Hz` and `2.5kHz` are the same value. The formatter writes `2.5kHz`.

```chain
chain 1
eq #1 hp=40Hz lp=12.5kHz
delay #2 feedback=25%
```

### `note`

A note value is a count, `/` and a division: `1/4` is a quarter note. A `.` after it makes it dotted, and a `t` makes it a triplet.

```chain
chain 1
delay #1 time=3/16
mods
  lfo #2 sync=1/8t
```

### `reference`

A reference names the output of a node with `@` and its id: a compressor can listen to a node before it. `@in` is the input of the chain. A reference to the node itself, or to a node that comes later in the signal, is an error. The signal meets the nodes from the top to the bottom, and each branch of a split from its first node to its last. In version 2, a node of the inserts can listen only to a node of the same strip, and `@in` is the input of that strip. An outside end, `@"path"`, is also a reference.

```chain
chain 1
eq #1
saturation #2
gate #3 key=@in
compressor #4 key=@1
```

### `compare`

A check compares with `<`, `<=`, `=`, `>=` or `>`.

```chain
chain 1
limiter #1
checks
  peak < 0dB
  latency >= 0ms
```

### `word`

A word starts with a letter and goes on with letters, digits and the characters `_ . : / + -`. A value that is not a word, such as a text with a space, is quoted.

```chain
chain 1
saturation #1 curve=tape
clap:org.example.amp-2 #2
```

### `quoted`

A quoted text is in double quotes. The escapes `\"`, `\\`, `\n`, `\t` and `\u{hex}` write a quote, a backslash, a new line, a tab and any character.

```chain
chain 1
compressor #1 "Vocal \"glue\"" key="Lead vox"
```

### `comment`

A comment starts with `--` and goes to the end of the line. The formatter keeps each comment at its place.

In a rack template of paw, a comment `-- key Name` at the end of a device line names a key to fill: the part that the device listens to, which paw chooses when it adds the rack (see [Racks](devices-view.md#racks)). The text of a part keeps no such comment. It has the field `key` on the line of the device, as `key=@"Kick"` for a part, `key=@in` for the input of the chain and `key=@3` for a node.

```chain
-- a comment can come before the header
chain 1
eq #1 -- at the end of a line
```

## The format

The formatter writes the one layout of a chain, and it never changes what the text means:

- two spaces for each step of indent, and one space between tokens;
- each number in the unit that fits its size, such as `4kHz` for `4000Hz`;
- quotes only where a word cannot stand, and always around the name of a node;
- one empty line where the text had one or more;
- each comment, at the place of the item after it.

With the schema of the host, the formatter also writes the fields of each line in the order of the schema, and it leaves out each field at its default. A text with an error stays as it is.

## Diagnostics

A diagnostic gives the line and the column of the problem, its code, and a message. The parser goes on after an error, so one pass finds each error of the text. A text with an error changes nothing in the host. A warning does not stop the text.

| Code | Severity | Problem |
| --- | --- | --- |
| `E101` | Error | The text does not start with the line `chain 2`. |
| `E102` | Error | The header names a version of the language that the reader does not know. |
| `E103` | Error | A tab in the indent of a line. |
| `E104` | Error | An indent that is not a whole number of steps of two spaces. |
| `E105` | Error | A line more than one step deeper than the line that holds it. |
| `E106` | Error | A character or a token that the line cannot have at its place. |
| `E107` | Error | A number with a unit that the language does not have. |
| `E108` | Error | A quoted text with no closing quote, or a bad escape. |
| `E109` | Error | A line at a place where its kind of line cannot go. |
| `E201` | Error | A kind that the schema does not have. |
| `E202` | Error | A parameter that the kind does not have, as a field or after `keeps`. |
| `E203` | Error | A value of the wrong type for its parameter. |
| `E204` | Error | A number with the wrong unit for its parameter. |
| `E205` | Error | A number out of the range of its parameter. |
| `E206` | Error | Two items with one id, or the id `in`. |
| `E207` | Error | One parameter twice on one line, or one key twice after `keeps`. |
| `E208` | Error | A split with a number of branches that its kind does not take. |
| `E209` | Error | A device with nodes under it. Only a split holds nodes. |
| `E210` | Error | A reference to no node, to the node itself, or to a later node. A wire whose end names no node line, or names an insert of a strip with no parameter or input after it, or leaves an insert. |
| `E211` | Error | A link to no node of its container, or to a parameter that the node does not have or that is not a number. |
| `E212` | Error | A list with the wrong count of values, or out of order. |
| `E213` | Error | A stream of the wrong type: at a wire, at a source, or between two inserts in series. The message names the stream or the property that is missing, such as a singer that needs MIDI with lyrics. A wire between two types that a converter of the schema joins is not an error. |
| `E214` | Error | An insert whose kind does not run live, such as a producer of tier `bake`. |
| `E215` | Error | A live wire from a node that does not run live into a node that does. Its output reaches the live graph through a lane. |
| `E216` | Error | Two store wires into one lane. |
| `E217` | Error | Wires that make a cycle. |
| `E218` | Error | A port or a parameter that the kind of the node does not have, such as `#3.side` when node 3 has no output `side`. |
| `E219` | Error | A `link` on a line that is not a split or that is in a linked split, a `keeps` on a line in no linked split, or either one in a text of version 1. |
| `E220` | Error | A kind that the language had and has no more. The split `outs` is the only one. The message names the form to use: `out2=@"<part>"` on the device that has more than one output pair. |
| `W302` | Warning | A lane or an outside end that the context does not have, or a text with no context. Its type is not checked. |

## Lints

A lint finds a text that is allowed but is often a mistake. Lints run only on a text with no error, and each one is a warning or a hint. Many have a fix, a change of the text that a tool can make for you. The traits, the fills and the branch levels of the [schema](chain-schema.md) and the silent ends of the context tell the lints what each kind does.

| Code | Severity | Problem | Fix |
| --- | --- | --- | --- |
| `L001` | Warning | A split with one branch, which a rack says the same as. | Make it the split kind of one branch of the schema, when the split and its branch set no field. |
| `L002` | Warning | A container with nothing in it. | Remove it. |
| `L003` | Warning | Two or more branches of a split that adds its branches, each at 0 dB, so the sum is louder than each branch. | Set the level of each branch so that the sum stays as loud as one branch: `-6dB` for two branches. |
| `L004` | Hint | A field at the default of its parameter. The formatter leaves it out too. | Remove the field. |
| `L005` | Warning | A gate after a distortion, with no key, so it opens on the noise of the distortion. | Set the key of the gate to `@in`. |
| `L006` | Hint | A limiter with nodes after it in its chain, which can raise the peaks again. | None. |
| `L007` | Warning | A key from an outside end that gives no sound now. | None. |
| `L008` | Warning | A parameter that its kind must have, such as an input of a template, with no value. | None. |
| `L009` | Warning | A kind with an open prefix that the schema does not have, such as a plugin that is not installed. Its fields stay as they are written, with no check. | None. |
| `L010` | Hint | A device that looks ahead in one branch of a split. Each branch then waits for it. | None. |

A comment `-- allow` with one or more codes turns lints off. At the end of the line of an item, or on a comment line just before it, it turns them off for that line. On the header line, it turns them off for the whole text.

```chain
chain 1 -- allow L006
limiter #1 ceiling=-2dB
compressor #2 ratio=4 -- allow L004
```

A diagnostic looks like this:

```text
3:24: error E204: `ratio` takes a number with no unit, not `40kHz`
```
