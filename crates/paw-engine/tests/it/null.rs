//! Null tests: one rich project rendered two ways that must sound the same,
//! bit for bit. Each row of `ROWS` names a way to render the project that
//! the engine must not hear: sleep, a pool of threads, clips sent as pieces
//! or edited in place. Each render plays blocks of uneven sizes. The size of
//! a block is not one of the rows: automation moves once a block, so blocks
//! of another size give other samples.

use std::sync::{Arc, Mutex};

use paw_engine::host::HostPath;
use paw_engine::{
    AudioData, AudioRegion, AutoLane, AutoTarget, Automation, ClipSet, Delay, Device, DeviceSlot,
    Engine, EngineHandle, GraphPlan, Io, MAX_BLOCK, MidiEv, Msg, PartRt, PartSlot, Piece,
    PieceEdit, Pool, ProcessCtx, Registry, SchedEntry, Schedule, SendRt, WorkClock,
};
use paw_types::{Ctl, EventKind};

use crate::common::SR;

/// How a recipe turns a setting on: never, from the start, or on and off
/// every `n` blocks while the song plays.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Toggle {
    Off,
    On,
    Every(usize),
}

/// How part 1 gets its clips.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Clips {
    /// The clips after the change, in one list, from the start.
    List,
    /// The same clips as pieces, given in reverse order, from the start.
    Pieces,
    /// The clips before the change as pieces, then at `CHANGE` all of the
    /// clips after it, whole.
    Whole,
    /// The clips before the change as pieces, then at `CHANGE` an edit of
    /// only the pieces that change.
    Edit,
}

/// One way to render the project.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Recipe {
    sleep: Toggle,
    pool: Toggle,
    /// The threads of the pool, when `pool` is on from the start.
    threads: u32,
    clips: Clips,
}

const PLAIN: Recipe = Recipe {
    sleep: Toggle::Off,
    pool: Toggle::Off,
    threads: 0,
    clips: Clips::List,
};

/// Each row: what the engine must not hear, the reference and the variant.
const ROWS: &[(&str, Recipe, Recipe)] = &[
    ("devices that sleep", PLAIN, Recipe { sleep: Toggle::On, ..PLAIN }),
    ("sleep turned off and on while playing", PLAIN, Recipe { sleep: Toggle::Every(400), ..PLAIN }),
    ("a pool of 2 threads", PLAIN, Recipe { pool: Toggle::On, threads: 2, ..PLAIN }),
    ("a pool of 3 threads", PLAIN, Recipe { pool: Toggle::On, threads: 3, ..PLAIN }),
    ("a pool of 8 threads", PLAIN, Recipe { pool: Toggle::On, threads: 8, ..PLAIN }),
    ("a pool given and taken while playing", PLAIN, Recipe { pool: Toggle::Every(20), ..PLAIN }),
    ("clips sent as pieces", PLAIN, Recipe { clips: Clips::Pieces, ..PLAIN }),
    (
        "an edit of some pieces against the clips sent whole",
        Recipe { clips: Clips::Whole, ..PLAIN },
        Recipe { clips: Clips::Edit, ..PLAIN },
    ),
];

/// The unit of the frames of the script.
const BLOCK: usize = 512;
/// The frame where the song jumps back to beat 2.25, with notes held.
const SEEK_BACK: usize = 100 * BLOCK;
/// The frame where part 1 gets its new clips.
const CHANGE: usize = 200 * BLOCK;
/// The frame where the song jumps on, into the middle of the long region.
const SEEK_ON: usize = 260 * BLOCK;
/// Long enough after `SEEK_ON` for every tail to die away before the
/// second section, at beat 40, and to play it.
const LENGTH: usize = SEEK_ON + 38 * 24000;

type Seen = Arc<Mutex<Vec<String>>>;

/// A device that writes down each event that it gets, with its frame.
struct Recorder(Seen);

impl Device for Recorder {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        let mut seen = self.0.lock().unwrap();
        for event in io.events.as_slice() {
            seen.push(format!("{} {:?}", event.frame, event.kind));
        }
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

fn tone() -> Arc<AudioData> {
    let wave = |f: f32| {
        let mut phase = 0.0f32;
        let samples: Vec<f32> = std::iter::repeat_with(|| {
            phase += f;
            (phase - f).sin()
        })
        .take(44100 * 4)
        .collect();
        samples.into()
    };
    Arc::new(AudioData { sample_rate: 44100, channels: [wave(0.03), wave(0.05)] })
}

fn region(data: &Arc<AudioData>, start: f64, end: f64) -> AudioRegion {
    AudioRegion {
        start,
        end,
        data: data.clone(),
        offset: 0.0,
        gain: 0.5,
        fade_in: 0.0,
        fade_out: 0.0,
        fade_in_curve: 0.0,
        fade_out_curve: 0.0,
        declick_in: false,
        declick_out: false,
        hold: Default::default(),
        direction: Default::default(),
    }
}

fn region_copy(r: &AudioRegion) -> AudioRegion {
    AudioRegion { hold: Default::default(), data: r.data.clone(), ..*r }
}

/// Clips that overlap, with notes and controllers on the same beats in
/// different clips, and sound of their own. The same keys come from clip
/// to clip, so which clip ends a note and which starts it depends on
/// their order.
fn overlapping_clips(data: &Arc<AudioData>) -> Vec<ClipSet> {
    const COUNT: u8 = 24;
    (0..COUNT)
        .map(|c| {
            let mut set = ClipSet::default();
            let start = f64::from(c % 7) * 1.5;
            for i in 0..12u8 {
                let at = start + f64::from(i) * 0.5;
                let length = 0.5 + f64::from(c % 3) * 0.25;
                set.push_note(at, at + length, 48 + i % 5, 0.3 + 0.02 * f32::from(c));
                let ctl = Ctl::Cc(1 + i % 2);
                set.push_event(at, EventKind::Control { ctl, value: f64::from(c) / f64::from(COUNT), ch: 0 });
            }
            if c % 4 == 0 {
                set.push_event(start + 0.25, EventKind::Program { program: c, bank: None, ch: 0 });
            }
            set.finish();
            if c % 3 == 0 {
                set.audio.push(AudioRegion {
                    offset: 0.05 * f64::from(c),
                    gain: 0.25,
                    fade_in: 0.1,
                    fade_out: 0.2,
                    fade_in_curve: 0.0,
                    fade_out_curve: 0.0,
                    declick_in: true,
                    ..region(data, start, start + 3.0 + f64::from(c) * 0.1)
                });
            }
            set
        })
        .collect()
}

/// The order of clip `index` in its part. Clips 20 to 23 come in among
/// the others.
fn order(index: usize) -> u64 {
    match index {
        20 => 450,
        21 => 451,
        22 => 50,
        23 => 5000,
        _ => (index as u64 + 1) * 100,
    }
}

/// Clip `index` as a piece, its events counted from its first, as the
/// sync sends them.
fn piece(clips: &[ClipSet], index: usize) -> Piece {
    let order = order(index);
    let clip = &clips[index];
    let offset = clip.midi.first().map_or(0.0, |e| e.beat);
    let midi = clip.midi.iter().map(|e| MidiEv { beat: e.beat - offset, kind: e.kind });
    Piece::new(index as u64 + 100, order, midi.collect(), clip.audio.iter().map(region_copy).collect())
        .with_offset(offset)
}

/// The clips of part 1 before the change: 0 to 19.
fn pieces_before(clips: &[ClipSet]) -> Vec<Piece> {
    (0..20).map(|i| piece(clips, i)).collect()
}

/// The clips of part 1 after the change: 3 and 11 gone, 20 to 23 in.
const AFTER: fn(&usize) -> bool = |i| ![3, 11].contains(i);

fn pieces_after(clips: &[ClipSet]) -> Vec<Piece> {
    (0..24).filter(AFTER).rev().map(|i| piece(clips, i)).collect()
}

/// The clips of part 1 after the change in one list, in their order.
fn list_after(clips: &[ClipSet]) -> ClipSet {
    let mut indices: Vec<usize> = (0..24).filter(AFTER).collect();
    indices.sort_by_key(|&i| order(i));
    let mut set = ClipSet::default();
    for clip in indices.into_iter().map(|i| &clips[i]) {
        set.midi.extend_from_slice(&clip.midi);
        set.audio.extend(clip.audio.iter().map(region_copy));
    }
    set.finish();
    set
}

/// Many short regions of the tone, every third one backwards, and one long
/// region that `SEEK_ON` lands in the middle of. As pieces, they come in
/// reverse order.
fn regions(data: &Arc<AudioData>, recipe: Recipe) -> ClipSet {
    let mut regions: Vec<AudioRegion> = (0..200u8)
        .map(|k| {
            let start = f64::from(k) * 0.0625;
            let short = AudioRegion {
                offset: f64::from(k % 7) * 0.1,
                fade_in: 0.01,
                fade_out: 0.02,
                fade_in_curve: 0.0,
                fade_out_curve: 0.0,
                declick_in: true,
                declick_out: true,
                ..region(data, start, start + 0.0625)
            };
            if k % 3 == 0 { short.reversed().unwrap() } else { short }
        })
        .collect();
    regions.insert(17, AudioRegion { gain: 0.25, ..region(data, 1.03, 9.0) });
    if recipe.clips == Clips::List {
        let mut list = ClipSet::default();
        list.audio = regions;
        return list;
    }
    let piece = Piece::new(1, 1, Arc::from([]), regions.into_iter().rev().collect());
    ClipSet::default().with_pieces(vec![piece], 4)
}

/// A part's notes: a phrase from beat 0 and another from beat 40.
fn phrase(n: u32) -> ClipSet {
    let mut clips = ClipSet::default();
    for section in [0.0, 40.0] {
        for step in 0..24u8 {
            let at = section + f64::from(step) * 0.25;
            let key = 36 + u8::try_from((n * 7 + u32::from(step) * 5) % 40).unwrap();
            clips.push_note(at, at + 0.2, key, 0.8);
        }
    }
    clips.finish();
    clips
}

struct Rig {
    engine: Engine,
    handle: EngineHandle,
    seen: Seen,
    clips: Vec<ClipSet>,
}

impl Rig {
    fn send(&mut self, msg: Msg) {
        self.handle.send_while(msg, &mut self.engine);
    }
}

/// Parts 1 to 6 play into buses 7 and 8 and the master, each with volume
/// and pan automation. Part 1 has the overlapping clips and an event
/// recorder, part 5 the regions. Some devices have a host path that mixes
/// wet and dry with a latency, one is bypassed, and two parts send to a
/// bus, one before its fader and late.
fn rich_fixture(recipe: Recipe) -> Rig {
    let (mut engine, handle) = Engine::new(SR).unwrap();
    engine.set_offline(true);
    engine.set_work_clock(WorkClock::PerPart(100_000));
    engine.set_sleep(recipe.sleep == Toggle::On);
    let data = tone();
    let mut rig = Rig { engine, handle, seen: Seen::default(), clips: overlapping_clips(&data) };
    let registry = Registry::with_builtins();
    let chains: [(u32, &[&str]); 8] = [
        (1, &["synth", "delay", "eq"]),
        (2, &["drums", "chorus", "utility"]),
        (3, &["synth", "phaser", "tremolo", "gain"]),
        (4, &["synth", "flanger", "compressor"]),
        (5, &["saturation"]),
        (6, &["synth", "saturation", "limiter"]),
        (7, &["reverb", "delay"]),
        (8, &["delay"]),
    ];
    let mut next = 0;
    let mut list = Vec::new();
    for (n, kinds) in chains {
        let slot = PartSlot(n);
        rig.send(Msg::InsertPart { slot, part: PartRt::new() });
        let mut chain = Vec::new();
        if n == 1 {
            let dev = DeviceSlot(next);
            next += 1;
            rig.send(Msg::insert_device(dev, Box::new(Recorder(rig.seen.clone()))));
            chain.push(dev);
        }
        for kind in kinds {
            let factory = registry.get(kind).unwrap();
            let dev = DeviceSlot(next);
            next += 1;
            #[expect(clippy::cast_possible_truncation, reason = "48 kHz is exact in f32")]
            let rate = SR as f32;
            rig.send(Msg::insert_device(dev, factory.create(rate, MAX_BLOCK).unwrap().device));
            if dev.0 % 3 == 1 {
                let base = u32::try_from(factory.info().params.len()).unwrap();
                let path = Box::new(HostPath::new(base, 9000, MAX_BLOCK));
                rig.send(Msg::SetHost { device: dev, path });
                rig.send(Msg::SetParam { device: dev, param: base, value: 50.0 });
            }
            if dev.0 == 5 {
                rig.send(Msg::SetBypass { device: dev, bypass: true });
            }
            chain.push(dev);
        }
        rig.send(Msg::SetGraph { slot: slot.into(), plan: GraphPlan::serial(&chain) });
        let clips = match (n, recipe.clips) {
            (1, Clips::List) => list_after(&rig.clips),
            (1, Clips::Pieces) => ClipSet::default().with_pieces(pieces_after(&rig.clips), 64),
            (1, _) => ClipSet::default().with_pieces(pieces_before(&rig.clips), 64),
            (5, _) => regions(&data, recipe),
            (7 | 8, _) => ClipSet::default(),
            _ => phrase(n),
        };
        rig.send(Msg::SetClips { part: slot, clips: Box::new(clips) });
        let lanes = vec![
            AutoLane::new(AutoTarget::Volume, vec![(0.0, -12.0), (8.0, -3.0)]),
            AutoLane::new(AutoTarget::Pan, vec![(0.0, -0.5), (8.0, 0.5)]),
        ];
        let automation = Box::new(Automation { lanes, ..Default::default() });
        rig.send(Msg::SetAutomation { part: slot, automation });
        let output = match n {
            1..=3 => PartSlot(7),
            4..=6 => PartSlot(8),
            _ => PartSlot::MASTER,
        };
        let mut entry = SchedEntry::new(slot, output);
        if n == 1 {
            entry.sends.push(SendRt::new(PartSlot::MASTER, 0.5));
        }
        if n == 3 {
            entry.sends.push(SendRt { pre: true, delay: Delay::new(140), ..SendRt::new(PartSlot(8), 0.5) });
            entry.delay = Delay::new(64);
        }
        list.push(entry);
    }
    list.push(SchedEntry::new(PartSlot::MASTER, PartSlot::NONE));
    rig.send(Msg::SetSchedule(Box::new(Schedule::new(list, 0))));
    rig.send(Msg::SetTempo(120.0));
    if recipe.pool == Toggle::On {
        rig.engine.set_pool(Some(Box::new(Pool::new(recipe.threads as usize))));
    }
    rig.send(Msg::Play);
    rig
}

/// The frames of the next block from `done`, of uneven sizes. A block
/// never crosses an event of the script.
fn block_size(done: usize, last: usize) -> usize {
    let size = (last * 31 + 97) % 700 + 1;
    let next_event = [SEEK_BACK, CHANGE, SEEK_ON, LENGTH].into_iter().find(|at| *at > done).unwrap();
    size.min(next_event - done)
}

/// What a render gives: the output, bit for bit, the events that part 1
/// got, and the meters of each part at each event of the script.
#[derive(Clone)]
struct Render {
    out: Vec<u32>,
    seen: Vec<String>,
    meters: Vec<u32>,
    /// The blocks that devices ran and the blocks that they slept.
    blocks: (u64, u64),
}

fn render(recipe: Recipe) -> Render {
    let mut rig = rich_fixture(recipe);
    let (mut left, mut right) = (vec![0.0f32; 700], vec![0.0f32; 700]);
    let (mut out, mut meters) = (Vec::new(), Vec::new());
    let (mut done, mut size, mut block) = (0, 0, 0);
    while done < LENGTH {
        match done {
            SEEK_BACK => rig.send(Msg::Seek(2.25)),
            SEEK_ON => rig.send(Msg::Seek(7.75)),
            CHANGE => change_clips(&mut rig, recipe.clips),
            _ => {}
        }
        if [SEEK_BACK, CHANGE, SEEK_ON].contains(&done) {
            for slot in 0..9 {
                let (l, r) = rig.engine.shared().meter(PartSlot(slot));
                meters.extend([l.to_bits(), r.to_bits()]);
            }
        }
        if let Toggle::Every(n) = recipe.sleep
            && block % n == 0
        {
            rig.send(Msg::SetSleep(block % (2 * n) != 0));
        }
        if let Toggle::Every(n) = recipe.pool
            && block % n == 0
        {
            let pool = (block % (2 * n) == 0).then(|| Box::new(Pool::new(4)));
            rig.send(Msg::SetPool(pool));
            rig.handle.collect_garbage();
        }
        size = block_size(done, size);
        rig.engine.process(&mut left[..size], &mut right[..size]);
        for (l, r) in left[..size].iter().zip(&right[..size]) {
            out.extend([l.to_bits(), r.to_bits()]);
        }
        done += size;
        block += 1;
    }
    let blocks = check_render(&mut rig, recipe);
    let seen = rig.seen.lock().unwrap().clone();
    Render { out, seen, meters, blocks }
}

fn change_clips(rig: &mut Rig, clips: Clips) {
    match clips {
        Clips::Whole => {
            let whole = ClipSet::default().with_pieces(pieces_after(&rig.clips), 64);
            rig.send(Msg::SetClips { part: PartSlot(1), clips: Box::new(whole) });
        }
        Clips::Edit => {
            let edit = PieceEdit {
                remove: vec![(103, 400), (111, 1200), (999, 1)],
                add: (20..24).map(|i| piece(&rig.clips, i)).collect(),
                removed: Vec::with_capacity(3),
            };
            rig.send(Msg::EditClips { part: PartSlot(1), edit: Box::new(edit) });
        }
        Clips::List | Clips::Pieces => {}
    }
}

/// What each render must show of itself: devices sleep only with sleep on,
/// a pool shares work, and nothing leaks.
fn check_render(rig: &mut Rig, recipe: Recipe) -> (u64, u64) {
    let shared = rig.engine.shared().clone();
    let (runs, sleeps) = shared.device_blocks();
    assert!(runs > 0, "{recipe:?}: devices run");
    match recipe.sleep {
        Toggle::Off => assert_eq!(sleeps, 0, "{recipe:?}: with sleep off, every device runs"),
        Toggle::On | Toggle::Every(_) => assert!(sleeps > 0, "{recipe:?}: through the silence devices sleep"),
    }
    if recipe.pool == Toggle::On {
        assert_eq!(shared.threads(), recipe.threads, "{recipe:?}: the threads of the pool");
    }
    assert_eq!(shared.shared_groups() > 0, recipe.pool != Toggle::Off, "{recipe:?}: a pool shares groups");
    rig.handle.collect_garbage();
    assert_eq!(shared.leaked(), 0, "{recipe:?}: nothing leaks");
    (runs, sleeps)
}

#[test]
fn each_way_to_render_the_rich_project_sounds_the_same() {
    let mut renders: Vec<(Recipe, Render)> = Vec::new();
    let mut rendered = |recipe: Recipe| {
        if let Some((_, got)) = renders.iter().find(|(r, _)| *r == recipe) {
            return got.clone();
        }
        let got = render(recipe);
        renders.push((recipe, got.clone()));
        got
    };
    for (what, reference, variant) in ROWS {
        let want = rendered(*reference);
        assert!(want.out.iter().any(|bits| f32::from_bits(*bits).abs() > 0.01), "{what}: something sounds");
        assert!(want.seen.len() > 200, "{what}: part 1 gets {} events", want.seen.len());
        let got = rendered(*variant);
        let first = want.out.iter().zip(&got.out).position(|(a, b)| a != b);
        assert!(first.is_none(), "{what}: the output differs from value {first:?} on");
        assert_eq!(want.out.len(), got.out.len(), "{what}: the length");
        assert!(want.seen == got.seen, "{what}: part 1 gets the same events");
        assert_eq!(want.meters, got.meters, "{what}: the meters at each event");
        if variant.sleep == Toggle::On {
            let ((plain, _), (runs, sleeps)) = (want.blocks, got.blocks);
            assert_eq!(runs + sleeps, plain, "{what}: each block of a device runs or sleeps");
            assert!(sleeps * 5 > plain * 2, "{what}: 0.4 of the blocks of the devices sleep: {sleeps} of {plain}");
        }
    }
}
