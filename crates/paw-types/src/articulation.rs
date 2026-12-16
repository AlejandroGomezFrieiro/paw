//! The names of the attribute of a MIDI 2.0 note ([`Attr`]) for people:
//! the articulations of the Note On Orchestral Articulation Profile
//! (M2-123), a pitch in 7.9, and any other type. The piano roll writes
//! the tag of an articulation on its note, and `paw.attr.describe` gives
//! the whole description to Lua.
//!
//! The sixteen bits of data of an articulation are, from the top: the
//! subclass (4 bits), the variation (4), the direction (2), two reserved
//! bits, the reset of the round robin (1) and the string (3) (Figure 1 of
//! M2-123).

use std::fmt::Write as _;

use crate::event::Attr;

/// A classification of M2-123: its name, and the name and the tag of each
/// subclass, from subclass 0.
struct Class {
    kind: u8,
    name: &'static str,
    subclasses: &'static [(&'static str, &'static str)],
}

/// The classifications 0x10 to 0x17 of M2-123.
const CLASSES: [Class; 8] = [
    Class {
        kind: 0x10,
        name: "Core sounds: sustains and strikes",
        subclasses: &[
            ("Normal", "nor"),
            ("Normal (part 2)", "nor"),
            ("Legato", "leg"),
            ("Molto legato", "mleg"),
            ("Glissando", "gls"),
            ("Détaché", "det"),
            ("Marcato", "mrc"),
            ("Martelé", "mrt"),
            ("Senza vibrato", "nv"),
            ("Con vibrato", "vib"),
            ("Synchronized vibrato", "svib"),
        ],
    },
    Class {
        kind: 0x11,
        name: "Staccatos and shorts",
        subclasses: &[
            ("Staccato off the string", "stc"),
            ("Staccato on the string", "stco"),
            ("Slurred staccato", "slst"),
            ("Accented staccato", "acst"),
            ("Staccatissimo", "stcs"),
            ("Spiccato", "spc"),
            ("Sautillé", "sau"),
            ("Martellato", "mtl"),
            ("Long staccato", "lst"),
            ("Portato", "por"),
            ("Pizzicato", "pz"),
            ("Bartók pizzicato", "bpz"),
            ("Col legno battuto", "clb"),
            ("Col legno gestrichen", "clg"),
            ("String hand tap", "htap"),
            ("Jeté", "jet"),
        ],
    },
    Class {
        kind: 0x12,
        name: "Same note trills and repeats",
        subclasses: &[
            ("Tremolo, flutter tongue", "trm"),
            ("Growl", "grl"),
            ("Other coloristic tremolo", "ctrm"),
            ("One note trill", "1tr"),
            ("2 repeats", "rp2"),
            ("3 repeats", "rp3"),
            ("4 repeats", "rp4"),
            ("5 repeats", "rp5"),
            ("6 repeats", "rp6"),
            ("Faster repeats", "rpf"),
        ],
    },
    Class {
        kind: 0x13,
        name: "Intervallic trills",
        subclasses: &[
            ("Trill, half step", "trm2"),
            ("Trill, half step, baroque", "trm2b"),
            ("Trill, whole step", "trM2"),
            ("Trill, whole step, baroque", "trM2b"),
            ("Tremolo, minor 3rd", "trm3"),
            ("Tremolo, major 3rd", "trM3"),
            ("Tremolo, perfect 4th", "tr4"),
            ("Tremolo, tritone", "trtt"),
            ("Tremolo, perfect 5th", "tr5"),
            ("Tremolo, minor 6th", "trm6"),
            ("Tremolo, major 6th", "trM6"),
            ("Tremolo, minor 7th", "trm7"),
            ("Tremolo, major 7th", "trM7"),
            ("Tremolo, octave", "tr8"),
        ],
    },
    Class {
        kind: 0x14,
        name: "Additional colours, sustained",
        subclasses: &[
            ("Natural harmonics", "hrm"),
            ("Artificial harmonics", "ahrm"),
            ("Col legno tratto", "clt"),
            ("Flautando", "fla"),
            ("Octaves", "oct"),
            ("Intervals, chords", "chd"),
            ("Cuivré", "cui"),
            ("Lontano", "lon"),
            ("Singing into the instrument", "sing"),
        ],
    },
    Class {
        kind: 0x15,
        name: "Pitch and dynamic gestures",
        subclasses: &[
            ("Fall at the end", "fall"),
            ("Fall into the note", "fin"),
            ("Rise at the end", "rise"),
            ("Rise into the note", "rin"),
            ("Blue note down", "blu-"),
            ("Blue note up", "blu+"),
            ("Grace note from below", "grc"),
            ("Grace note from above", "grcb"),
            ("Shake", "shk"),
            ("Crescendo", "cre"),
            ("Decrescendo", "dim"),
            ("Crescendo, decrescendo", "<>"),
            ("Decrescendo, crescendo", "><"),
            ("Sforzando crescendo", "sfz<"),
        ],
    },
    Class {
        kind: 0x16,
        name: "Scales, runs and arpeggios",
        subclasses: &[
            ("Playable runs", "run"),
            ("Playable tremolos", "ptrm"),
            ("Playable glissando", "pgls"),
            ("Major scale run", "smaj"),
            ("Minor scale run", "smin"),
            ("Dominant 7th run", "sdom"),
            ("Diminished run, whole-half", "sdw"),
            ("Diminished run, half-whole", "sdh"),
            ("Whole tone scale from C", "wt1"),
            ("Whole tone scale from C#", "wt2"),
            ("Major pentatonic", "pmaj"),
            ("Minor pentatonic", "pmin"),
            ("Lydian", "lyd"),
            ("Lydian b7", "lyd7"),
            ("Chromatic", "chr"),
            ("Other scales and runs", "scl"),
        ],
    },
    Class {
        kind: 0x17,
        name: "Effects and noises",
        subclasses: &[
            ("Noises, sustained", "fx"),
            ("Behind the bridge", "bbr"),
            ("Random pizzicato", "rpz"),
            ("Harmonic glissando", "hgls"),
            ("Random glissando", "rgls"),
            ("Air, chiff, squeak", "air"),
            ("Mechanical, sustained", "mech"),
            ("Mechanical, short", "mchs"),
            ("Finger glide", "fgl"),
            ("Fret buzz", "fret"),
            ("Thump", "thmp"),
            ("Knock", "knck"),
            ("Slap", "slap"),
            ("Pop", "pop"),
            ("Tap", "tap"),
            ("Click", "clik"),
        ],
    },
];

/// The first type of the articulations that a library defines itself.
const LIBRARY_OWN: u8 = 0x1A;

/// The type of a pitch in 7.9 (semitones and 512ths).
const PITCH: u8 = 3;

/// An attribute for people. `code` and `class` are there for an
/// articulation only. `tag` is a few letters for the piano roll, and
/// `text` is one line for `K`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    pub code: Option<String>,
    pub tag: String,
    pub name: String,
    pub class: Option<&'static str>,
    pub text: String,
}

/// The fields of the data of an articulation.
#[derive(Clone, Copy)]
struct Fields {
    subclass: u8,
    variation: u8,
    direction: u8,
    reset: bool,
    string: u8,
}

impl Fields {
    fn of(data: u16) -> Self {
        let bits = |shift: u16, mask: u16| u8::try_from(data >> shift & mask).unwrap_or(0);
        Fields { subclass: bits(12, 15), variation: bits(8, 15), direction: bits(6, 3), reset: data >> 3 & 1 == 1, string: bits(0, 7) }
    }

    /// The code of an articulation of the type `kind`: the type, a dot,
    /// the subclass, and the variation when it is not 0 (`11.A`, `10.23`).
    fn code(self, kind: u8) -> String {
        let mut code = format!("{kind:X}.{:X}", self.subclass);
        if self.variation > 0 {
            let _ = write!(code, "{:X}", self.variation);
        }
        code
    }

    /// What the variation, the direction, the string and the reset add to
    /// the name of an articulation.
    fn extras(self) -> Vec<String> {
        let mut out = Vec::new();
        if self.variation > 0 {
            out.push(format!("variation {}", self.variation + 1));
        }
        match self.direction {
            1 => out.push("down stroke".to_owned()),
            2 => out.push("up stroke".to_owned()),
            _ => {}
        }
        match self.string {
            0 => {}
            7 => out.push("another string".to_owned()),
            string => out.push(format!("string {string}")),
        }
        if self.reset {
            out.push("round robin from its start".to_owned());
        }
        out
    }
}

/// The short tag of `attr` that a note shows (`pz`, `11.A`, `p2.0`), as
/// [`describe`] gives it, or None for no attribute (type 0). A painter
/// asks it for each note, so it makes no other words.
pub fn tag(attr: Attr) -> Option<String> {
    if attr.is_none() {
        return None;
    }
    let fields = Fields::of(attr.data);
    if let Some(class) = CLASSES.iter().find(|class| class.kind == attr.kind) {
        return Some(class.subclasses.get(usize::from(fields.subclass)).map_or_else(|| fields.code(attr.kind), |(_, tag)| (*tag).to_owned()));
    }
    if (LIBRARY_OWN..=0x1F).contains(&attr.kind) {
        return Some(fields.code(attr.kind));
    }
    if attr.kind == PITCH {
        return Some(format!("p{:.1}", f64::from(attr.data) / 512.0));
    }
    Some(format!("a{:02X}", attr.kind))
}

/// What `attr` is, for people, or None for no attribute (type 0).
pub fn describe(attr: Attr) -> Option<Described> {
    let tag = tag(attr)?;
    let fields = Fields::of(attr.data);
    if let Some(class) = CLASSES.iter().find(|class| class.kind == attr.kind) {
        let code = fields.code(attr.kind);
        let sub = class.subclasses.get(usize::from(fields.subclass));
        let mut name = sub.map_or_else(|| format!("subclass {:X}", fields.subclass), |(name, _)| (*name).to_owned());
        let extras = fields.extras();
        if !extras.is_empty() {
            name = format!("{name}, {}", extras.join(", "));
        }
        let text = format!("{name} ({code})");
        return Some(Described { code: Some(code), tag, name, class: Some(class.name), text });
    }
    if (LIBRARY_OWN..=0x1F).contains(&attr.kind) {
        let code = fields.code(attr.kind);
        let name = format!("the library's own articulation {code}");
        let text = format!("the library's own articulation ({code})");
        return Some(Described { tag, code: Some(code), name, class: Some("Custom"), text });
    }
    if attr.kind == PITCH {
        let semitones = f64::from(attr.data) / 512.0;
        let name = format!("pitch {semitones:.2}");
        let text = format!("{name} (MIDI 2.0 attribute 3)");
        return Some(Described { code: None, tag, name, class: None, text });
    }
    let name = format!("attr 0x{:02X} 0x{:04X}", attr.kind, attr.data);
    Some(Described { code: None, tag, text: name.clone(), name, class: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_attribute_has_its_words() {
        let some = |code: Option<&str>, tag: &str, name: &str, class: Option<&'static str>, text: &str| {
            Some(Described { code: code.map(str::to_owned), tag: tag.to_owned(), name: name.to_owned(), class, text: text.to_owned() })
        };
        let rows = [
            (0x00, 0xA000, None),
            (0x11, 0xA000, some(Some("11.A"), "pz", "Pizzicato", Some("Staccatos and shorts"), "Pizzicato (11.A)")),
            (0x10, 0x2300, some(Some("10.23"), "leg", "Legato, variation 4", Some("Core sounds: sustains and strikes"), "Legato, variation 4 (10.23)")),
            (0x11, 0xA000 | 2 << 6 | 1 << 3 | 4, some(Some("11.A"), "pz", "Pizzicato, up stroke, string 4, round robin from its start", Some("Staccatos and shorts"), "Pizzicato, up stroke, string 4, round robin from its start (11.A)")),
            (0x10, 1 << 6 | 7, some(Some("10.0"), "nor", "Normal, down stroke, another string", Some("Core sounds: sustains and strikes"), "Normal, down stroke, another string (10.0)")),
            (0x10, 0xF000, some(Some("10.F"), "10.F", "subclass F", Some("Core sounds: sustains and strikes"), "subclass F (10.F)")),
            (0x1B, 0x3000, some(Some("1B.3"), "1B.3", "the library's own articulation 1B.3", Some("Custom"), "the library's own articulation (1B.3)")),
            (0x18, 0x1000, some(None, "a18", "attr 0x18 0x1000", None, "attr 0x18 0x1000")),
            (0x03, 1024, some(None, "p2.0", "pitch 2.00", None, "pitch 2.00 (MIDI 2.0 attribute 3)")),
            (0x03, 64, some(None, "p0.1", "pitch 0.12", None, "pitch 0.12 (MIDI 2.0 attribute 3)")),
            (0x02, 5, some(None, "a02", "attr 0x02 0x0005", None, "attr 0x02 0x0005")),
        ];
        for (kind, data, want) in rows {
            let tag = want.as_ref().map(|described| described.tag.clone());
            assert_eq!(describe(Attr { kind, data }), want, "type {kind:#04X}, data {data:#06X}");
            assert_eq!(super::tag(Attr { kind, data }), tag, "the tag of type {kind:#04X}, data {data:#06X}");
        }
    }
}
