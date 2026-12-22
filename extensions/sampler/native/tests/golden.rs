//! The fixture instruments played by the engine and checked by ear: the
//! pitch of each note (every sample is a sine of known frequency), levels,
//! round robin order, keyswitches and attributes, release triggers, loops,
//! envelopes, choke groups.

use paw_sampler::audio::Store;
use paw_sampler::engine::{Engine, Program};
use paw_sampler::{fixtures, formats};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

const RATE: f64 = 48000.0;

fn dir() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("golden-{}", std::process::id()));
        fixtures::write(&dir).unwrap();
        dir
    })
}

fn engine(name: &str) -> Engine {
    let instrument = formats::read(&dir().join(name)).unwrap();
    assert!(instrument.warnings.is_empty(), "{name}: {:?}", instrument.warnings);
    let program = Arc::new(Program::new(instrument, &mut Store::default()));
    let mut e = Engine::new(RATE);
    assert!(e.play(program).is_ok());
    e
}

enum Ev {
    On(u8, u8),
    OnAttr(u8, u8, u8, u16),
    Off(u8),
    Cc(u8, u8),
}

/// Plays timed events (seconds) for `seconds`; the left channel.
fn play(e: &mut Engine, events: &[(f64, Ev)], seconds: f64) -> Vec<f32> {
    let frames = (seconds * RATE) as usize;
    let (mut left, mut right) = (vec![0.0f32; frames], vec![0.0f32; frames]);
    let mut at = 0;
    for (time, ev) in events {
        let frame = ((time * RATE) as usize).min(frames);
        // In blocks of 256, as a host would call it.
        while at < frame {
            let n = (frame - at).min(256);
            e.render(&mut left[at..at + n], &mut right[at..at + n]);
            at += n;
        }
        match *ev {
            Ev::On(key, vel) => e.note_on(key, vel as f32 / 127.0, 0, None),
            Ev::OnAttr(key, vel, t, data) => e.note_on(key, vel as f32 / 127.0, 0, Some((t, data))),
            Ev::Off(key) => e.note_off(key, 0),
            Ev::Cc(cc, v) => e.control(cc, v as f32 / 127.0),
        }
    }
    while at < frames {
        let n = (frames - at).min(256);
        e.render(&mut left[at..at + n], &mut right[at..at + n]);
        at += n;
    }
    left
}

fn window(x: &[f32], from: f64, to: f64) -> &[f32] {
    &x[(from * RATE) as usize..((to * RATE) as usize).min(x.len())]
}

/// The frequency of a sine by its upward zero crossings, interpolated.
fn frequency(x: &[f32]) -> f64 {
    let mut first = None;
    let mut last = 0.0;
    let mut count = 0;
    for i in 1..x.len() {
        if x[i - 1] < 0.0 && x[i] >= 0.0 {
            let t = (i - 1) as f64 + (-x[i - 1] / (x[i] - x[i - 1])) as f64;
            if first.is_none() {
                first = Some(t);
            } else {
                count += 1;
            }
            last = t;
        }
    }
    match first {
        Some(f) if count > 0 => count as f64 * RATE / (last - f),
        _ => 0.0,
    }
}

/// How strong one frequency is in a stretch (a single DFT bin).
fn strength(x: &[f32], freq: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &v) in x.iter().enumerate() {
        let a = std::f64::consts::TAU * freq * i as f64 / RATE;
        re += v as f64 * a.cos();
        im += v as f64 * a.sin();
    }
    2.0 * (re * re + im * im).sqrt() / x.len() as f64
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| v as f64 * v as f64).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn near(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!((got - want).abs() <= tolerance, "{what}: got {got:.2}, want {want:.2} ± {tolerance}");
}

/// What is heard in a window of a score.
enum Heard {
    /// A pitch in Hz, within a tolerance.
    Pitch(f64, f64),
    /// A level (RMS), within a tolerance.
    Level(f64, f64),
    /// One frequency at least (`true`) or at most this strong.
    Strength(f64, bool, f64),
    /// At most this level.
    Quiet(f64),
    /// No step from one frame to the next is steeper than this.
    Smooth(f64),
    /// The levels of the windows of this length from these times rise
    /// (`true`), or fall and are not silent.
    Rises(f64, &'static [f64], bool),
}

use Ev::{Cc, Off, On, OnAttr};
use Heard::{Level, Pitch, Quiet, Rises, Smooth, Strength};

/// A sine of 0.5 at full velocity, unity gain, panned to the middle.
const FULL: f64 = 0.353_553_390_593_273_8;

/// Each instrument played: its file, the events, how long, and what is
/// heard from when to when.
type Score = (&'static str, &'static [(f64, Ev)], f64, &'static [(f64, f64, Heard, &'static str)]);

const ROUND_ROBIN: &[(f64, Ev)] = &[(0.0, On(69, 100)), (0.15, Off(69)), (0.2, On(69, 100)), (0.35, Off(69)), (0.4, On(69, 100)), (0.55, Off(69)), (0.6, On(69, 100)), (0.75, Off(69)), (0.8, On(69, 100)), (0.95, Off(69)), (1.0, On(69, 100)), (1.15, Off(69))];

const IN_TURN: &[(f64, f64, Heard, &str)] = &[
    (0.02, 0.14, Pitch(440.0, 5.0), "the first"),
    (0.22, 0.34, Pitch(550.0, 5.0), "the second"),
    (0.42, 0.54, Pitch(660.0, 5.0), "the third"),
    (0.62, 0.74, Pitch(440.0, 5.0), "the first again"),
];

/// Staccato's keyswitch at the same moment as a note, before it; then sustain's.
const KEYSWITCHES: &[(f64, Ev)] = &[(0.0, On(69, 100)), (0.2, Off(69)), (0.3, On(25, 100)), (0.3, On(69, 100)), (0.31, Off(25)), (0.5, Off(69)), (0.6, On(69, 100)), (0.8, Off(69)), (0.9, On(24, 100)), (0.91, Off(24)), (1.0, On(69, 100)), (1.2, Off(69))];

const SWITCHED: &[(f64, f64, Heard, &str)] = &[
    (0.02, 0.18, Pitch(440.0, 1.0), "the default articulation"),
    (0.32, 0.48, Pitch(660.0, 1.0), "a keyswitch at the same moment, before the note"),
    (0.62, 0.78, Pitch(660.0, 1.0), "the keyswitch sticks"),
    (1.02, 1.18, Pitch(440.0, 1.0), "back to sustain"),
];

/// Staccato (M2-123 11.0) by attribute on one note; spiccato (11.5), which
/// is not there; a chord of sustain on A4 and staccato on E5.
const ATTRIBUTES: &[(f64, Ev)] = &[(0.0, OnAttr(69, 100, 0x11, 0x0000)), (0.2, Off(69)), (0.3, On(69, 100)), (0.5, Off(69)), (0.6, OnAttr(69, 100, 0x11, 0x5000)), (0.8, Off(69)), (0.9, OnAttr(69, 100, 0x10, 0x0000)), (0.9, OnAttr(76, 100, 0x11, 0x0000)), (1.2, Off(69)), (1.2, Off(76))];

/// E5 is 988.88 Hz staccato and 659.26 Hz sustained, 7 semitones over each A4.
const ATTRIBUTED: &[(f64, f64, Heard, &str)] = &[
    (0.02, 0.18, Pitch(660.0, 1.0), "the attribute's articulation"),
    (0.32, 0.48, Pitch(440.0, 1.0), "the next note plays the default"),
    (0.62, 0.78, Pitch(660.0, 1.0), "spiccato falls back to staccato"),
    (0.95, 1.15, Strength(440.0, true, 0.2), "A4 sustains"),
    (0.95, 1.15, Strength(988.882_7, true, 0.2), "E5 is staccato"),
    (0.95, 1.15, Strength(659.255_1, false, 0.02), "E5 is not sustain"),
    (0.95, 1.15, Strength(660.0, false, 0.02), "A4 is not staccato"),
];

const SCORES: &[Score] = &[
    ("basic.sfz", &[(0.0, On(57, 127)), (0.3, Off(57)), (0.4, On(69, 127)), (0.7, Off(69)), (0.8, On(81, 127))], 1.1, &[
        (0.05, 0.25, Pitch(220.0, 0.5), "A3"),
        (0.45, 0.65, Pitch(440.0, 0.5), "A4"),
        (0.85, 1.05, Pitch(880.0, 1.0), "A5"),
        (0.45, 0.65, Level(FULL, 0.01), "the level"),
    ]),
    ("smpl.sfz", &[(0.0, On(69, 127)), (1.0, Off(69))], 1.2, &[
        (0.1, 0.9, Pitch(440.0, 0.5), "the file says A3: an octave above it"),
        (0.7, 0.9, Level(FULL, 0.02), "a quarter-second sample still sounds in its loop"),
    ]),
    ("rr.sfz", ROUND_ROBIN, 1.2, IN_TURN),
    ("rr.dspreset", ROUND_ROBIN, 1.2, IN_TURN),
    ("ks.sfz", KEYSWITCHES, 1.3, SWITCHED),
    ("ks.dspreset", KEYSWITCHES, 1.3, SWITCHED),
    ("ks.sfz", ATTRIBUTES, 1.3, ATTRIBUTED),
    ("ks.dspreset", ATTRIBUTES, 1.3, ATTRIBUTED),
    ("vel.sfz", &[(0.0, On(69, 40)), (0.2, Off(69)), (0.3, On(69, 100)), (0.5, Off(69))], 0.6, &[
        (0.02, 0.18, Pitch(440.0, 1.0), "soft"),
        (0.32, 0.48, Pitch(660.0, 1.0), "loud"),
        (0.02, 0.18, Level(FULL, 0.01), "amp_veltrack=0: soft at full level"),
        (0.32, 0.48, Level(FULL, 0.01), "amp_veltrack=0: loud at full level"),
    ]),
    ("release.sfz", &[(0.0, On(69, 127)), (0.5, Off(69))], 1.0, &[
        (0.1, 0.45, Pitch(440.0, 1.0), "the note"),
        (0.55, 0.75, Pitch(880.0, 1.0), "the release sample"),
        (0.9, 1.0, Quiet(1e-4), "and then silence"),
    ]),
    ("release.sfz", &[(0.0, Cc(64, 127)), (0.0, On(69, 127)), (0.2, Off(69)), (0.5, Cc(64, 0))], 1.0, &[
        (0.25, 0.45, Pitch(440.0, 1.0), "held by the sustain pedal"),
        (0.55, 0.75, Pitch(880.0, 1.0), "its release trigger with the pedal"),
    ]),
    ("loop.sfz", &[(0.0, On(69, 127)), (2.0, Off(69))], 2.1, &[
        (0.5, 1.9, Pitch(480.0, 0.2), "the loop's pitch"),
        (1.5, 1.9, Level(FULL, 0.01), "five times the sample's length, still sounding"),
        // The steepest step of a sine of this level at 480 Hz, and 5 % more.
        (0.05, 1.95, Smooth(0.032_986_7), "no click where the loop joins"),
    ]),
    ("envelope.sfz", &[(0.0, On(69, 127)), (1.0, Off(69))], 1.6, &[
        (0.0, 0.1, Rises(0.1, &[0.0, 0.3, 0.6], true), "the attack"),
        (0.6, 0.9, Level(std::f64::consts::FRAC_1_SQRT_2, 0.01), "full after the attack"),
        (0.6, 0.9, Pitch(440.0, 0.5), "*sine plays the key"),
        (1.0, 1.29, Rises(0.09, &[1.0, 1.2], false), "the release"),
        (1.31, 1.6, Quiet(1e-5), "silent once the release ends"),
    ]),
    ("choke.sfz", &[(0.0, On(69, 127)), (0.3, On(71, 127)), (0.6, Off(71)), (0.6, Off(69))], 0.7, &[
        (0.05, 0.25, Pitch(440.0, 1.0), "the open hat"),
        (0.32, 0.55, Strength(440.0, false, 0.01), "choked"),
        (0.32, 0.55, Pitch(660.0, 1.0), "the closed hat"),
    ]),
];

fn hear(x: &[f32], part: &[f32], heard: &Heard, what: &str) {
    match *heard {
        Pitch(hz, tolerance) => near(frequency(part), hz, tolerance, what),
        Level(level, tolerance) => near(rms(part), level, tolerance, what),
        Strength(hz, least, bound) => assert!((strength(part, hz) > bound) == least, "{what}: {}", strength(part, hz)),
        Quiet(most) => assert!(rms(part) < most, "{what}: {}", rms(part)),
        Smooth(most) => {
            let worst = part.windows(2).map(|w| f64::from((w[1] - w[0]).abs())).fold(0.0, f64::max);
            assert!(worst < most, "{what}: a step of {worst}");
        }
        Rises(length, starts, rises) => {
            let levels: Vec<f64> = starts.iter().map(|&at| rms(window(x, at, at + length))).collect();
            let ordered = levels.windows(2).all(|w| (w[0] < w[1]) == rises);
            assert!(ordered && levels.iter().all(|&l| l > 0.0), "{what}: {levels:?}");
        }
    }
}

#[test]
fn each_fixture_instrument_sounds_as_its_score_says() {
    for (file, events, seconds, heard) in SCORES {
        let x = play(&mut engine(file), events, *seconds);
        for (from, to, heard, what) in *heard {
            hear(&x, window(&x, *from, *to), heard, &format!("{file}: {what}"));
        }
    }
}

#[test]
fn polyphony_is_limited_and_voices_are_stolen() {
    let mut e = engine("basic.sfz");
    let mut values: Vec<f64> = paw_sampler::params::PARAMS.iter().map(|p| p.default).collect();
    values[1] = 4.0;
    e.settings = paw_sampler::params::settings(&values);
    let events: Vec<(f64, Ev)> = (0..8).map(|i| (i as f64 * 0.01, Ev::On(60 + i, 100))).collect();
    play(&mut e, &events, 0.2);
    assert_eq!(e.voice_count(), 4);
}

#[test]
fn a_flac_sample_plays_like_a_wav() {
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("flac");
    std::fs::create_dir_all(&dir).unwrap();
    // Whole blocks of 4096: flacenc writes a short last block's size as the
    // stream's smallest, and symphonia then cannot read the stream.
    let samples: Vec<i32> = (0..12 * 4096).map(|i| ((i as f64 / RATE * 440.0 * std::f64::consts::TAU).sin() * 16000.0) as i32).collect();
    let config = flacenc::config::Encoder::default().into_verified().unwrap();
    let source = flacenc::source::MemSource::from_samples(&samples, 1, 16, 48000);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size).unwrap();
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink).unwrap();
    std::fs::write(dir.join("a440.flac"), sink.as_slice()).unwrap();
    std::fs::write(dir.join("flac.sfz"), "<region> sample=a440.flac pitch_keycenter=69\n").unwrap();
    let instrument = formats::read(&dir.join("flac.sfz")).unwrap();
    let program = Arc::new(Program::new(instrument, &mut Store::default()));
    assert!(program.instrument.warnings.is_empty(), "{:?}", program.instrument.warnings);
    let mut e = Engine::new(RATE);
    assert!(e.play(program).is_ok());
    let x = play(&mut e, &[(0.0, Ev::On(81, 127)), (0.5, Ev::Off(81))], 0.5);
    near(frequency(window(&x, 0.05, 0.45)), 880.0, 1.0, "an octave up");
    near(rms(window(&x, 0.05, 0.45)), 16000.0 / 32768.0 / 2f64.sqrt(), 0.01, "its level");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The instrument `ks.sfz` with one more keyswitch below the others, so
/// that each has another switch layer, and with a first value for the
/// volume.
fn one_more_keyswitch() -> Arc<Program> {
    let path = dir().join("ks-more.sfz");
    let text = "<control> set_cc7=127\n\
                <global> sw_lokey=23 sw_hikey=26 sw_default=24 lokey=48 hikey=96 pitch_keycenter=69 ampeg_release=0.02\n\
                <group> sw_last=23 sw_label=Tremolo <region> sample=a440.wav\n\
                <group> sw_last=25 sw_label=Staccato <region> sample=e660.wav\n\
                <group> sw_last=24 sw_label=Sustain <region> sample=a440.wav\n";
    std::fs::write(&path, text).unwrap();
    Arc::new(Program::new(formats::read(&path).unwrap(), &mut Store::default()))
}

#[test]
fn an_instrument_read_again_under_a_held_note_changes_nothing_that_was_set() {
    let sounds = |renewed: Option<Arc<Program>>| {
        let mut e = engine("ks.sfz");
        let was_renewed = renewed.is_some();
        let mut x = play(&mut e, &[(0.0, Ev::On(25, 100)), (0.0, Ev::Cc(7, 90)), (0.0, Ev::Cc(64, 127)), (0.0, Ev::On(69, 100)), (0.1, Ev::Off(69))], 0.2);
        if let Some(program) = renewed {
            assert!(e.renew(program).is_ok());
        }
        assert!(e.take_idle().is_none(), "the pedal holds a note of the program from before");
        x.extend(play(&mut e, &[(0.0, Ev::On(72, 100)), (0.2, Ev::Cc(64, 0)), (0.2, Ev::Off(72))], 0.4));
        assert_eq!(e.take_idle().is_some(), was_renewed, "the notes ended, and the program before goes back");
        x
    };
    let whole = sounds(None);
    near(frequency(window(&whole, 0.0, 0.2)), 660.0, 3.0, "the keyswitch chose the staccato");
    assert!(whole == sounds(Some(one_more_keyswitch())), "the same sound, frame for frame");
}

#[test]
fn an_engine_keeps_a_few_programs_and_has_room_again_when_their_notes_end() {
    let mut e = engine("loop.sfz");
    let program = e.program().unwrap().clone();
    let mut renewed = 0;
    while e.has_room() {
        play(&mut e, &[(0.0, Ev::On(69, 100))], 0.01);
        assert!(e.renew(program.clone()).is_ok());
        renewed += 1;
    }
    assert_eq!(renewed, 3);
    assert!(e.renew(program).is_err(), "each program has a note that sounds");
    play(&mut e, &[(0.0, Ev::Off(69))], 0.5);
    assert!(e.take_idle().is_some() && e.has_room());
}

#[test]
fn renders_repeat_exactly() {
    let run = || {
        let mut e = engine("rr.sfz");
        play(&mut e, &[(0.0, Ev::On(69, 100)), (0.1, Ev::Off(69)), (0.2, Ev::On(69, 90)), (0.3, Ev::Off(69))], 0.5)
    };
    assert_eq!(run(), run());
}

#[test]
fn describe_measures_each_articulations_onset_delay() {
    let instrument = formats::read(&dir().join("delay.sfz")).unwrap();
    let program = Program::new(instrument, &mut Store::default());
    let v = paw_sampler::describe::describe(Some(&program), "", None, &[0.0; 10]);
    let delay = |i: usize| v["articulations"][i]["delay_ms"].as_f64().unwrap();
    near(delay(0), 0.0, 0.1, "sustain starts at once");
    near(delay(1), 30.0, 0.5, "staccato's sample starts 30 ms late");
    near(delay(2), 20.0, 0.5, "pizzicato skips 10 ms of it");
    near(v["delay_ms"].as_f64().unwrap(), 20.0, 0.5, "the instrument's median");
}
