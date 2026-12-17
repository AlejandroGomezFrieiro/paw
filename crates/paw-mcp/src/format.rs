//! Kernel data as compact text for a model: ids in brackets, positions in
//! beats with `bar.beat` beside them, levels in dB.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::fmt::Write as _;

use serde_json::Value;

use crate::answer::{
    Clip, ClipContent, Device, Lane, Level, Loudness, Mark, Message, Note, Param, Part, Project, ProjectHeader, Region,
    Transport,
};
use crate::music::{Meter, name, num};

/// The items of a JSON array; an empty Lua table arrives as `{}`, so
/// anything that is not an array is no items.
pub(crate) fn items(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// `8 (3.1)`: beats, and where that is in bars.
pub(crate) fn at(beats: f64, meter: &Meter) -> String {
    format!("{} ({})", num(beats), meter.format(beats))
}

/// A length in beats, with bars when it is a whole number of them.
pub(crate) fn span(beats: f64, meter: &Meter) -> String {
    let bars = beats / meter.bar();
    if (bars - bars.round()).abs() < 1e-6 && bars >= 1.0 {
        let n = bars.round() as i64;
        format!(
            "{} beats = {n} bar{}",
            num(beats),
            if n == 1 { "" } else { "s" }
        )
    } else {
        format!("{} beats", num(beats))
    }
}

/// A level to a tenth: `-14.2`.
pub(crate) fn tenths(value: f64) -> String {
    num((value * 10.0).round() / 10.0)
}

pub(crate) fn db(value: f64) -> String {
    format!("{} dB", tenths(value))
}


/// The messages that paw said while a tool ran, the first line of each.
pub(crate) fn messages(out: &mut String, list: &[Message]) {
    if list.is_empty() {
        return;
    }
    out.push_str("paw messages:\n");
    for m in list {
        let first = m.text.lines().next().unwrap_or("");
        if m.level == Level::Info {
            let _ = writeln!(out, "  {first}");
        } else {
            let _ = writeln!(out, "  [{}] {first}", m.level.word());
        }
    }
}

/// The loudness a render or a file measured: `loudness: -14.2 LUFS ...`.
pub(crate) fn loudness(l: &Loudness) -> String {
    let level = |value: Option<f64>| value.map(tenths);
    let Some(integrated) = level(l.integrated) else {
        return "loudness: not measurable (silent, or shorter than 400 ms)\n".into();
    };
    let mut out = format!("loudness: {integrated} LUFS integrated");
    if let Some(v) = level(l.short_term_max) {
        let _ = write!(out, ", short-term maximum {v} LUFS");
    }
    if let Some(v) = level(l.lra) {
        let _ = write!(out, ", range {v} LU");
    }
    if let Some(v) = level(l.true_peak) {
        let _ = write!(out, ", true peak {v} dBTP");
    }
    out.push('\n');
    out
}

pub(crate) fn transport(t: &Transport, meter: &Meter) -> String {
    let mut out = format!(
        "{} at {}",
        if t.playing { "playing" } else { "stopped" },
        at(t.position, meter)
    );
    let _ = write!(
        out,
        " · loop {} {}–{}",
        if t.loop_enabled { "on" } else { "off" },
        at(t.loop_start, meter),
        at(t.loop_end, meter)
    );
    if t.metronome {
        out.push_str(" · metronome on");
    }
    if t.recording {
        out.push_str(" · RECORDING");
    }
    out
}

pub(crate) fn project_header(p: &ProjectHeader, meter: &Meter) -> String {
    let file = match &p.path {
        Some(path) => format!("file {path}"),
        None => "never saved".into(),
    };
    let (sig_num, sig_den) = meter.first_signature();
    format!(
        "Project \"{}\" ({file}{}) · {} BPM · {}/{}{} · length {}",
        p.name,
        if p.modified { ", unsaved changes" } else { "" },
        num(p.tempo),
        sig_num,
        sig_den,
        p.key.as_ref().map(|key| format!(" · key {key}")).unwrap_or_default(),
        span(p.length, meter)
    ) + &tempo_changes(p, meter)
}

/// " · then 90 BPM at 5.1 (ramping to the next), 6/8 at 9.1" for a song
/// whose tempo or signature changes along the way.
fn tempo_changes(p: &ProjectHeader, meter: &Meter) -> String {
    let mut changes: Vec<(f64, String)> = Vec::new();
    for c in p.tempo_changes.iter() {
        let ramp = if c.ramp { ", ramping to the next" } else { "" };
        changes.push((c.beat, format!("{} BPM at {}{ramp}", num(c.bpm), meter.format(c.beat))));
    }
    for c in p.signatures.sig_changes.iter() {
        changes.push((c.beat, format!("{}/{} at {}", c.num, c.den, meter.format(c.beat))));
    }
    if changes.is_empty() {
        return String::new();
    }
    changes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ramp = if p.tempo_ramp { " (ramping from the start)" } else { "" };
    let list: Vec<String> = changes.into_iter().map(|c| c.1).collect();
    format!("{ramp} · then {}", list.join(", "))
}

pub(crate) fn project(p: &Project) -> String {
    let meter = Meter::from_signatures(&p.header.signatures);
    let mut out = project_header(&p.header, &meter);
    let _ = writeln!(out, "\nTransport: {}", transport(&p.transport, &meter));
    let _ = writeln!(out, "Parts ({}):", p.parts.len());
    for t in p.parts.iter() {
        part(&mut out, t, &meter, false);
    }
    part(&mut out, &p.master, &meter, false);
    places(&mut out, &p.marks, &p.regions, &meter);
    if !p.key_changes.is_empty() {
        let _ = writeln!(out, "Key changes ({}):", p.key_changes.len());
        for k in p.key_changes.iter() {
            let _ = writeln!(out, "  {} at {}", k.key, at(k.beat, &meter));
        }
    }
    out
}

/// The marks, then the regions, each a line.
pub(crate) fn places(out: &mut String, marks: &[Mark], regions: &[Region], meter: &Meter) {
    if !marks.is_empty() {
        let _ = writeln!(out, "Marks ({}):", marks.len());
        for m in marks {
            let _ = writeln!(out, "  {}", Place::Mark(m).line(meter));
        }
    }
    if !regions.is_empty() {
        let _ = writeln!(out, "Regions ({}):", regions.len());
        for r in regions {
            let _ = writeln!(out, "  {}", Place::Region(r).line(meter));
        }
    }
}

/// A mark or a region of the song.
#[derive(Clone, Copy)]
pub(crate) enum Place<'a> {
    Mark(&'a Mark),
    Region(&'a Region),
}

impl Place<'_> {
    /// `[id 2] region "Chorus" at 9.1, 8 beats = 2 bars, to 11.1`, or
    /// `[id 3] mark "Hit" at 12.1, kind sync, held at 22.000 s`.
    pub(crate) fn line(self, meter: &Meter) -> String {
        let (id, word, name, beat) = match self {
            Self::Mark(m) => (m.id, "mark", &m.name, m.beat),
            Self::Region(r) => (r.id, "region", &r.name, r.beat),
        };
        let mut line = format!("[id {id}] {word}");
        if let Some(name) = name.as_deref().filter(|n| !n.is_empty()) {
            let _ = write!(line, " \"{name}\"");
        }
        if let Self::Mark(Mark { letter: Some(letter), .. }) = self {
            let _ = write!(line, " '{letter}");
        }
        let _ = write!(line, " at {}", at(beat, meter));
        match self {
            Self::Region(r) => {
                let _ = write!(line, ", {}, to {}", span(r.length, meter), meter.format(r.beat + r.length));
            }
            Self::Mark(m) => {
                if let Some(kind) = &m.kind {
                    let _ = write!(line, ", kind {kind}");
                }
                if let Some(seconds) = m.seconds {
                    let _ = write!(line, ", held at {seconds:.3} s");
                }
                if let Some(note) = &m.note {
                    let _ = write!(line, ", note \"{note}\"");
                }
            }
        }
        line
    }
}

fn part_line(t: &Part) -> String {
    let mut line = if t.master {
        "Master [id 0]".to_string()
    } else {
        let index = t.index.map(|i| format!("{i}. ")).unwrap_or_default();
        format!("{index}\"{}\" [id {}]", t.name, t.id)
    };
    let _ = write!(line, " vol {}, pan {}", db(t.volume), num(t.pan));
    if !t.master {
        match (t.output, &t.output_name) {
            (Some(id), Some(name)) => {
                let _ = write!(line, ", out → \"{name}\" [id {id}]");
            }
            (Some(id), None) => {
                let _ = write!(line, ", out → [id {id}]");
            }
            (None, _) => line.push_str(", out → master"),
        }
    }
    for (on, label) in [(t.mute, "MUTED"), (t.solo, "SOLO"), (t.armed, "ARMED")] {
        if on {
            let _ = write!(line, ", {label}");
        }
    }
    if let Some(input) = &t.input {
        let _ = write!(line, ", input {input}");
    }
    line
}

pub(crate) fn part(out: &mut String, t: &Part, meter: &Meter, detail: bool) {
    let _ = writeln!(out, "{}", part_line(t));
    if !t.sends.is_empty() {
        let list: Vec<String> =
            t.sends.iter().map(|send| format!("\"{}\" [id {}] {}", send.name, send.target, db(send.level))).collect();
        let _ = writeln!(out, "   sends: {}", list.join(", "));
    }
    if t.devices.is_empty() {
        out.push_str("   devices: none\n");
    } else if detail {
        out.push_str("   devices:\n");
        for d in t.devices.iter() {
            device(out, d, "     ", 32);
        }
    } else {
        let list: Vec<String> = t.devices.iter().map(device_short).collect();
        let _ = writeln!(out, "   devices: {}", list.join(", "));
    }
    if !t.clips.is_empty() {
        let limit = if detail { usize::MAX } else { 16 };
        out.push_str("   clips:\n");
        for c in t.clips.iter().take(limit) {
            let _ = writeln!(out, "     {}", clip_line(c, meter));
        }
        if t.clips.len() > limit {
            let _ = writeln!(out, "     ... and {} more (get_part lists them all)", t.clips.len() - limit);
        }
    }
    for l in t.lanes.iter() {
        let _ = writeln!(out, "   automation: {}", lane(l, meter));
    }
    if let Some(m) = t.meter.as_ref().filter(|_| detail) {
        let _ = writeln!(
            out,
            "   meter now: left {}, right {} (the engine's live peak: -120 dB when nothing plays)",
            db(m.left),
            db(m.right)
        );
    }
}

fn device_short(d: &Device) -> String {
    let mut text = format!("[id {}] {} ({})", d.id, d.name, d.kind);
    if d.bypass {
        text.push_str(" BYPASSED");
    }
    if d.missing {
        text.push_str(" NOT LOADED");
    }
    text
}

pub(crate) fn clip_line(c: &Clip, meter: &Meter) -> String {
    let mut line = format!(
        "[id {}] \"{}\" {} at {}, {} long, to {}",
        c.id,
        c.name,
        c.kind(),
        at(c.start, meter),
        span(c.length, meter),
        meter.format(c.start + c.length)
    );
    match &c.content {
        ClipContent::Midi { note_count, range, .. } => {
            let _ = write!(line, ", {note_count} note{}", if *note_count == 1 { "" } else { "s" });
            match range {
                Some((lo, hi)) if lo == hi => {
                    let _ = write!(line, " ({})", name(*lo));
                }
                Some((lo, hi)) => {
                    let _ = write!(line, " ({}–{})", name(*lo), name(*hi));
                }
                None => {}
            }
        }
        ClipContent::Audio { file, offset, gain } => {
            let _ = write!(line, ", file {file}, offset {} s, gain {}", num(*offset), db(*gain));
        }
        ClipContent::Other(_) => {}
    }
    if c.muted {
        line.push_str(", MUTED");
    }
    line
}

/// A clip, and its notes when they are there.
pub(crate) fn clip(out: &mut String, c: &Clip, meter: &Meter) {
    let _ = writeln!(out, "{}", clip_line(c, meter));
    if let Some(part) = &c.part_name {
        let _ = writeln!(out, "on part \"{part}\" [id {}]", c.part);
    }
    let ClipContent::Midi { note_count, notes, filtered, .. } = &c.content else {
        return;
    };
    let notes: &[Note] = notes.as_deref().unwrap_or_default();
    if *filtered {
        let _ = writeln!(out, "{} of {note_count} notes match the filter", notes.len());
    }
    if notes.is_empty() {
        return;
    }
    out.push_str(
        "notes: pitch start length velocity (beats from the clip's start; bar.beat within the clip) [note id]\n",
    );
    for n in notes {
        let _ = write!(
            out,
            "  {} {} {} {}  ({})",
            name(n.pitch),
            num(n.start),
            num(n.length),
            n.velocity,
            meter.format(n.start)
        );
        if let Some(lyric) = &n.lyric {
            let _ = write!(out, " lyric \"{lyric}\"");
        }
        let _ = write!(out, " [id {}]", n.id);
        out.push('\n');
    }
}

fn param_value(p: &Param) -> String {
    if !p.choices.is_empty() {
        let index = p.value.round() as usize;
        let current = p.choices.get(index).map_or("?", String::as_str);
        return format!("{current} ({}; one of {})", num(p.value), p.choices.join("|"));
    }
    format!(
        "{}{}{} (range {} to {}, default {})",
        num(p.value),
        if p.unit.is_empty() { "" } else { " " },
        p.unit,
        num(p.min),
        num(p.max),
        num(p.default)
    )
}

/// A device with its parameters, at most `limit` of them.
pub(crate) fn device(out: &mut String, d: &Device, indent: &str, limit: usize) {
    let _ = writeln!(
        out,
        "{indent}{} · {} format · position {} in the chain of part [id {}]",
        device_short(d),
        d.format,
        d.index,
        d.part
    );
    let params: &[Param] = d.params.as_deref().unwrap_or_default();
    let total = d.param_count;
    if params.is_empty() {
        if total > 0 && !d.filtered {
            let _ = writeln!(out, "{indent}  {total} parameters (get_device lists them)");
        } else if d.filtered {
            let _ = writeln!(out, "{indent}  no parameter matches the filter");
        } else {
            let _ = writeln!(out, "{indent}  no parameters");
        }
        return;
    }
    if params.len() > limit {
        let _ = writeln!(
            out,
            "{indent}  {} parameters; get_device lists them (with a filter for big plugins)",
            params.len()
        );
        return;
    }
    if d.filtered || d.only_changed {
        let _ = writeln!(out, "{indent}  {} of {total} parameters:", params.len());
    }
    for p in params {
        let label = if p.name.eq_ignore_ascii_case(&p.key) || p.name.is_empty() {
            p.key.clone()
        } else {
            format!("{} \"{}\"", p.key, p.name)
        };
        let _ = writeln!(out, "{indent}  {label}: {}", param_value(p));
    }
}

pub(crate) fn lane(l: &Lane, meter: &Meter) -> String {
    let target = match (l.target.as_deref(), l.device, &l.param) {
        (Some("param"), Some(device), Some(param)) => format!("device [id {device}] parameter {param}"),
        (Some(other), _, _) => other.to_string(),
        (None, _, _) => "no target".to_string(),
    };
    let mut text = format!(
        "[id {}] {target}, {}, range {} to {}",
        l.id,
        if l.enabled { "on" } else { "OFF" },
        num(l.min.max(-1e9)),
        num(l.max.min(1e9)),
    );
    let points: &[(f64, f64)] = l.points.as_deref().unwrap_or_default();
    if points.is_empty() {
        let count = l.point_count;
        let _ = write!(text, ", {count} point{}", if count == 1 { "" } else { "s" });
    } else {
        let list: Vec<String> =
            points.iter().take(64).map(|(beat, value)| format!("{}→{}", at(*beat, meter), num(*value))).collect();
        let _ = write!(text, ", points (beat (bar.beat)→value): {}", list.join(", "));
        if points.len() > 64 {
            let _ = write!(text, " ... and {} more", points.len() - 64);
        }
    }
    text
}
