//! The tools that read the project: what is there, what it says, what is wrong.

use std::fmt::Write as _;

use serde_json::{Map, Value, json};

use super::{Args, Effect, Outcome, Reply, Run, Tool, Tools, enrich};
use crate::answer::{
    ClipAnswer, DeviceAnswer, DiagnoseAnswer, FindAnswer, FindDevicesAnswer, PartAnswer, ProjectAnswer, StatusAnswer,
};
use crate::format;
use crate::music::{self, Meter, num};
use crate::schema::*;

pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "get_project",
            title: "Read the project",
            description: "The whole session in one call: name, file, tempo, time signature, key, length, transport, marks, regions and key changes, and every part with its id, volume, pan, routing and sends, devices (id, kind), clips (id, position, length, note count and range) and automation lanes. Start here; ids it shows are what the other tools take. The result is also given as structured JSON. Reads only.".into(),
            schema: obj(json!({}), &[]),
            effect: Effect::Reads,
            run: Run::Call(Tools::get_project),
        },
        Tool {
            name: "get_part",
            title: "Read a part in detail",
            description: "One part in full: settings, routing, sends, every device with its parameters' current values, every clip, automation lanes with their points, and the engine's live meter for the part (-120 dB when nothing is playing: use render to measure a part's level). Reads only.".into(),
            schema: obj(json!({"part": part_ref("The part")}), &["part"]),
            effect: Effect::Reads,
            run: Run::Call(Tools::get_part),
        },
        Tool {
            name: "get_clip",
            title: "Read a clip's notes",
            description: "A clip and its notes (id, pitch, start and length in beats from the clip's start, velocity), or an audio clip's file, offset and gain. Note ids are what edit_clip takes to change one note. Filter a big clip with `from`, `to` and `pitches`. Reads only.".into(),
            schema: {
                let mut properties = note_filter();
                properties["clip"] = json!({"type": "integer", "description": "Clip id"});
                obj(properties, &["clip"])
            },
            effect: Effect::Reads,
            run: Run::Call(Tools::get_clip),
        },
        Tool {
            name: "get_device",
            title: "Read a device's parameters",
            description: "A device's parameters: key, name, current value, range, default, unit, and the choices of switch-like ones. Every device also has fx_wet and fx_gain (the dry/wet mix and gain around it). Plugins can have hundreds of parameters: pass `filter` to see only matching ones. Reads only.".into(),
            schema: obj(json!({
                "device": {"type": "integer", "description": "Device id"},
                "filter": {"type": "string", "description": "Only parameters whose key or name contains this text"}
            }), &["device"]),
            effect: Effect::Reads,
            run: Run::Call(Tools::get_device),
        },
        Tool {
            name: "find_devices",
            title: "Search addable devices",
            description: "Search the devices and plugins (CLAP, LV2, VST3) that can be added to a part: every word must appear in the kind, name, vendor, category or format. Built-in devices come first: instruments synth (subtractive synth), drums (General MIDI drum kit: 36 kick, 37 rim, 38 and 40 snare, 39 clap, 42 closed hat, 44 pedal hat, 46 open hat, toms 41-50, cymbals 49-59) and sampler; effects eq, compressor, limiter, gate, saturation, gain, utility, delay, reverb, chorus, flanger, phaser, tremolo; tools meter, tuner, mono, stereo. Use it before add_device when you want a particular plugin. Reads only.".into(),
            schema: obj(json!({
                "query": {"type": "string", "description": "Words to look for, such as \"reverb\", \"eq\", \"surge\". Empty lists everything"},
                "format": {"type": "string", "enum": ["builtin", "clap", "lv2", "vst3"], "description": "Only this format"},
                "limit": {"type": "integer", "minimum": 1, "maximum": 200, "description": "At most this many (default 25)"},
                "params": {"type": "boolean", "description": "Also list each match's parameters (default false)"}
            }), &[]),
            effect: Effect::Reads,
            run: Run::Call(Tools::find_devices),
        },
        Tool {
            name: "get_status",
            title: "Transport and messages",
            description: "Where the transport is (playing, position, loop, metronome), the audio engine (backend, sample rate, CPU, dropouts), whether the project has unsaved changes, and paw's recent messages, warnings and errors. Reads only.".into(),
            schema: obj(json!({"messages": {"type": "integer", "minimum": 0, "maximum": 100, "description": "How many recent messages (default 10)"}}), &[]),
            effect: Effect::Reads,
            run: Run::Call(Tools::get_status),
        },
        Tool {
            name: "find",
            title: "Find parts, clips, notes by a query",
            description: "Find things in the project with paw's query language, a CSS selector over the project tree. Kinds: part, group, clip, note, cc, device, lane, point, mark, region. Tests in brackets: `[name~=pizz]` (regex), `=`, `!=`, `<`, `>=`, `^=` (starts with), `$=`, `*=`; pitches as c4, c#4 or 60; `a > b` is a b right inside an a, `a b` one anywhere inside it, `,` joins queries. Examples: `note[pitch>=c5]`, `clip[name~=riff] > note[vel>100]`, `part:has(device[kind=synth])`, `clip:has(note[pitch=c#5])`, `part[mute]`. Returns each match's kind, id, part, clip and a one-line description. Reads only.".into(),
            schema: obj(json!({
                "query": {"type": "string", "description": "The query, such as `clip[name~=riff] > note[pitch>=c5]`"},
                "limit": {"type": "integer", "minimum": 1, "maximum": 500, "description": "At most this many matches (default 50)"}
            }), &["query"]),
            effect: Effect::Reads,
            run: Run::Call(Tools::find),
        },
        Tool {
            name: "diagnose",
            title: "Check the project for problems",
            description: "Look for what makes a project not sound as meant: empty parts, MIDI parts with no (or a bypassed) instrument, which are silent, empty clips, notes that start after their clip ends, plugins that did not load, sends and outputs to parts that are gone or muted, automation outside its range, clips on the master, a soloed part; and what other tools in paw have reported. With `measure` it also renders the song and flags a silent mix, clipping, an over-hot true peak and parts that clip, and gives the loudness. Returns findings with a severity (error, warning, info), a rule name and the part, clip or device concerned. Reads only (the render is not written).".into(),
            schema: obj(json!({
                "part": part_ref("Only this part (default every part and the master)"),
                "measure": {"type": "boolean", "description": "Also render and measure the whole song for clipping, silence and loudness (takes as long as a render; default false)"}
            }), &[]),
            effect: Effect::Reads,
            run: Run::Call(Tools::diagnose),
        },
    ]
}

impl Tools {
    fn get_project(&mut self, _a: &Args) -> Outcome {
        let r = self.lua("project", json!({}))?;
        let project = r.read::<ProjectAnswer>()?.project;
        let meter = Meter::from_signatures(&project.header.signatures);
        Self::reply(format::project(&project), &r, &meter)
    }

    fn get_part(&mut self, a: &Map<String, Value>) -> Outcome {
        let meter = self.meter()?;
        let r = self.lua("part", json!({ "part": a["part"] }))?;
        let mut out = String::new();
        format::part(&mut out, &r.read::<PartAnswer>()?.part, &meter, true);
        Self::reply(out, &r, &meter)
    }

    fn get_clip(&mut self, a: &Map<String, Value>) -> Outcome {
        let meter = self.meter()?;
        let mut filter = Map::new();
        for key in ["from", "to"] {
            if let Some(v) = a.get(key) {
                filter.insert(key.into(), json!(music::position(v, &meter, key)?));
            }
        }
        if let Some(p) = a.get("pitches") {
            filter.insert("pitches".into(), json!(music::pitches(p)?));
        }
        let filter = (!filter.is_empty()).then_some(Value::Object(filter));
        let r = self.lua("clip", json!({ "clip": a["clip"], "filter": filter }))?;
        let mut out = String::new();
        format::clip(&mut out, &r.read::<ClipAnswer>()?.clip, &meter);
        Self::reply(out, &r, &meter)
    }

    fn get_device(&mut self, a: &Map<String, Value>) -> Outcome {
        let r = self.lua("device", json!({ "device": a["device"], "filter": a.get("filter") }))?;
        let d = r.read::<DeviceAnswer>()?.device;
        let mut out = String::new();
        format::device(&mut out, &d, "", usize::MAX);
        if let Some(part) = &d.part_name {
            let _ = writeln!(out, "on part \"{part}\"");
        }
        Self::reply(out, &r, &Meter::default())
    }

    fn find_devices(&mut self, a: &Map<String, Value>) -> Outcome {
        let r = self.lua("find_devices", Value::Object(a.clone()))?;
        let found = r.read::<FindDevicesAnswer>()?;
        let shown = found.devices.len() as u64;
        let mut out = format!(
            "{} of {} device kinds match{}:\n",
            found.total,
            found.all,
            if shown < found.total {
                format!(" (showing {shown}; narrow the query or raise limit)")
            } else {
                String::new()
            }
        );
        for d in found.devices.iter() {
            let extra: Vec<&str> = [d.vendor.as_str(), d.category.as_str()].into_iter().filter(|v| !v.is_empty()).collect();
            let _ = writeln!(
                out,
                "  {} — {} ({}{}{}) · {} params",
                d.kind,
                d.name,
                d.format,
                if extra.is_empty() { "" } else { ", " },
                extra.join(", "),
                d.params
            );
            for p in d.param_info.as_deref().unwrap_or_default() {
                let _ = writeln!(
                    out,
                    "      {} \"{}\" {} to {} (default {})",
                    p.key,
                    p.name,
                    num(p.min),
                    num(p.max),
                    num(p.default)
                );
            }
        }
        Self::reply(out, &r, &Meter::default())
    }

    fn get_status(&mut self, a: &Map<String, Value>) -> Outcome {
        let r = self.lua("status", json!({ "messages": a.get("messages") }))?;
        let status = r.read::<StatusAnswer>()?;
        let meter = Meter::from_signatures(&status.project.signatures);
        let e = &status.engine;
        let mut out = format::project_header(&status.project, &meter);
        let _ = writeln!(out, "\nTransport: {}", format::transport(&status.transport, &meter));
        let _ = writeln!(
            out,
            "Engine: {} backend, {} Hz, buffer {}, CPU {:.0}%, {} dropouts",
            e.backend,
            e.sample_rate,
            e.buffer_size,
            e.cpu * 100.0,
            e.xruns
        );
        let _ = writeln!(out, "Kernel socket: {}", self.kernel.socket.display());
        if status.messages.is_empty() {
            out.push_str("No messages.\n");
        } else {
            format::messages(&mut out, &status.messages);
        }
        let mut data = r.value;
        enrich(&mut data, &meter);
        data["socket"] = json!(self.kernel.socket.display().to_string());
        Ok(Reply { text: out, data })
    }

    fn find(&mut self, a: &Map<String, Value>) -> Outcome {
        let r = self.lua("find", Value::Object(a.clone()))?;
        let FindAnswer { total, found } = r.read()?;
        let mut out = format!(
            "{total} match{}{}:\n",
            if total == 1 { "" } else { "es" },
            if (found.len() as u64) < total {
                format!(" (showing {}; raise limit or narrow the query)", found.len())
            } else {
                String::new()
            }
        );
        for n in found.iter() {
            let id = n.id.map(|id| format!(" [id {id}]")).unwrap_or_default();
            let _ = writeln!(out, "  {}{id}: {}", n.kind, n.text);
        }
        let meter = self.meter()?;
        Self::reply(out, &r, &meter)
    }

    fn diagnose(&mut self, a: &Map<String, Value>) -> Outcome {
        let r = self.lua("diagnose", Value::Object(a.clone()))?;
        let found = r.read::<DiagnoseAnswer>()?;
        let mut out = String::new();
        let c = &found.counts;
        if found.findings.is_empty() {
            out.push_str("No problems found.\n");
        } else {
            let plural = |n: u64| if n == 1 { "" } else { "s" };
            let _ = writeln!(
                out,
                "{} error{}, {} warning{}, {} note{}:",
                c.error,
                plural(c.error),
                c.warning,
                plural(c.warning),
                c.info,
                plural(c.info)
            );
        }
        for f in found.findings.iter() {
            let _ = writeln!(out, "  [{}] {}: {}", f.severity.word(), f.rule, f.message);
        }
        if let Some(m) = &found.measure {
            let level = |value: Option<f64>| value.map_or_else(|| "?".into(), format::tenths);
            let _ = writeln!(
                out,
                "measured: {} LUFS integrated, true peak {} dBTP, sample peak {} dBFS",
                level(m.integrated),
                level(m.true_peak),
                level(m.sample_peak)
            );
        }
        if !found.published.is_empty() {
            out.push_str("reported by other tools in paw:\n");
            for p in found.published.iter() {
                let source = p.source.as_ref().map(|s| format!("{s}: ")).unwrap_or_default();
                let _ = writeln!(out, "  [{}] {source}{}", p.severity.word(), p.message);
            }
        }
        Self::reply(out, &r, &Meter::default())
    }
}
