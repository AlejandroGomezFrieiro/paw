//! The device interface: anything that sits in a part's chain and makes or
//! changes sound. Built-in devices and hosted plugins both implement [`Device`].
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use anyhow::Result;
pub use paw_types::chain::MAX_PAIRS;
pub use paw_types::load::{LoadCause, LoadStep};
use serde::{Deserialize, Serialize};

use crate::event::EventBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProcessCtx {
    pub sample_rate: f32,
    pub tempo: f64,
    pub sig_num: u32,
    pub sig_den: u32,
    pub playing: bool,
    /// Project position, in beats, of the first frame of this block.
    pub position: f64,
    /// The same position in seconds from the start of the song.
    pub seconds: f64,
    /// The bar the block starts in, counting from 0, and where it starts
    /// in beats.
    pub bar: i64,
    pub bar_start: f64,
    /// How much work the built-in devices put into their costly settings.
    pub quality: Quality,
}

/// The quality the built-in devices play at. A device with a costly
/// setting, such as the oversampling of `saturation`, lowers it in
/// [`Quality::Edit`]. Live playback takes the quality from
/// [`Msg::SetQuality`](crate::Msg::SetQuality); an engine made for a render,
/// an export, a freeze or a bounce stays at [`Quality::Full`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, strum::EnumString)]
#[strum(serialize_all = "lowercase", parse_err_ty = anyhow::Error, parse_err_fn = Quality::unknown)]
pub enum Quality {
    /// The sound of a render: each device at its own settings.
    #[default]
    Full,
    /// Cheaper while the user edits: the sound is close, not final.
    Edit,
}

impl Quality {
    fn unknown(word: &str) -> anyhow::Error {
        anyhow::anyhow!("quality is \"full\" or \"edit\", not `{word}`")
    }
}

impl ProcessCtx {
    /// A context at the start of a song with one tempo and signature.
    pub fn at(sample_rate: f32, tempo: f64, sig_num: u32, sig_den: u32, playing: bool) -> Self {
        Self {
            sample_rate,
            tempo,
            sig_num,
            sig_den,
            playing,
            position: 0.0,
            seconds: 0.0,
            bar: 0,
            bar_start: 0.0,
            quality: Quality::Full,
        }
    }
}

/// What a device reads and writes for one block. Audio is processed in place.
pub struct Io<'a> {
    pub left: &'a mut [f32],
    pub right: &'a mut [f32],
    /// Events for this block, ordered by frame. A device may rewrite them for
    /// the devices after it.
    pub events: &'a mut EventBuf,
    /// The side-chain: another part's sound, as long as the block, for a
    /// device that listens to one ([`Ports::sidechain`]). None when nothing
    /// is connected; a compressor then listens to its own input.
    pub sidechain: Option<[&'a [f32]; 2]>,
    /// Where a device with more than one output pair puts the others: the
    /// second pair at index 0, up to the last that is routed somewhere
    /// (often none), and `None` for those that are not. Each channel holds
    /// at least a block; the device writes the first `left.len()` frames of
    /// the pairs it has, and leaves the rest silent. A device that can put
    /// a sound on its main pair or another (a drum kit) puts it on the other
    /// when that is routed.
    pub outputs: &'a mut [Option<[Vec<f32>; 2]>],
}

impl Io<'_> {
    /// Give what is heard from a device that has no answer for this block
    /// (its helper is late or has stopped): silence from an instrument,
    /// and the input and its events untouched from an effect.
    pub fn without_device(&mut self, instrument: bool) {
        if instrument {
            self.left.fill(0.0);
            self.right.fill(0.0);
        }
    }
}

/// The audio a device takes and gives besides its main stereo pair.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ports {
    /// Whether it listens to a side-chain (see [`Io::sidechain`]).
    pub sidechain: bool,
    /// The names of its output pairs, the main one first, for a device
    /// with more than one (see [`Io::outputs`]); empty for one.
    pub outputs: Vec<String>,
}

/// Runs on the audio thread: implementations must not allocate, lock or block.
///
/// A device is created and dropped on the main thread, and only `process` and
/// `set_param` are called from the audio thread in between.
pub trait Device: Send {
    fn process(&mut self, ctx: &ProcessCtx, io: &mut Io);
    /// `index` is the position of the parameter in the device's parameter list.
    fn set_param(&mut self, index: u32, value: f32);
    /// Whether the device is at rest: given a block of silence (side-chain
    /// included) and no events, it would put out silence. The host may then
    /// leave it asleep, without calling `process`, until a block that is not
    /// silent or has events. Asked on the audio thread after each block and
    /// after parameter changes.
    ///
    /// A device that says so must also stay as it is through such a block
    /// when it is called (a built-in device returns at once), so that its
    /// sound is the very same whether the host calls it or not. A device
    /// that cannot tell (most plugins) says false, and is never put to sleep.
    fn resting(&self) -> bool {
        false
    }
    /// Take a message its controller prepared ([`Controller::prepare`]),
    /// to act on at `frame` of the next block it processes. Called on the
    /// audio thread: the device copies the bytes, and must not allocate.
    /// False when it cannot take it (it has no use for messages, or no
    /// room).
    fn message(&mut self, _frame: u32, _data: &[u8]) -> bool {
        false
    }
    /// Move the parameter `index` by `offset` (in its own unit) from the
    /// value that it was set to, from the next block, and keep that value
    /// (a CLAP plugin gets `CLAP_EVENT_PARAM_MOD`). An offset of 0 ends the
    /// move. True when the device does it; else the host sets the value
    /// and the offset with [`Device::set_param`]. Audio thread: no
    /// allocation.
    fn modulate(&mut self, _index: u32, _offset: f32) -> bool {
        false
    }
}

/// Whether a buffer holds only silence (zeros, either sign).
#[inline]
pub fn silent(samples: &[f32]) -> bool {
    // Or-ing the bits without the sign, eight lanes at a time, vectorises;
    // an early exit would not.
    let mut acc = [0u32; 8];
    let (chunks, remainder) = samples.as_chunks::<8>();
    for chunk in chunks {
        for i in 0..8 {
            acc[i] |= chunk[i].to_bits() & 0x7fff_ffff;
        }
    }
    let mut any = acc.iter().fold(0, |a, b| a | b);
    for x in remainder {
        any |= x.to_bits() & 0x7fff_ffff;
    }
    any == 0
}

/// Whether a block of a device's input is silence: both channels, the
/// side-chain if it has one, and no events.
pub fn quiet(io: &Io) -> bool {
    io.events.is_empty()
        && silent(io.left)
        && silent(io.right)
        && io.sidechain.is_none_or(|[l, r]| silent(l) && silent(r))
}

/// When a hosted plugin may sleep: the bookkeeping CLAP, VST3, LV2 and the
/// sandbox share for [`Device::resting`]. Call [`begin`](Self::begin) at
/// the start of each block, then [`end`](Self::end) or
/// [`end_after_tail`](Self::end_after_tail) once the plugin has run.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rest {
    /// Frames the input has ended with silent and without events.
    quiet: u64,
    /// What the last block said: the plugin may sleep through silence.
    resting: bool,
}

impl Rest {
    /// At the start of a block. `woken` says that something not in the
    /// block (a state, a message) woke the plugin: its tail starts again.
    pub fn begin(&mut self, io: &Io, woken: bool) {
        self.resting = false;
        if woken {
            self.quiet = 0;
        }
        if quiet(io) {
            self.quiet = self.quiet.saturating_add(io.left.len() as u64);
        } else {
            self.quiet = 0;
        }
    }

    /// After the block: whether the plugin allows sleep from here on.
    pub fn end(&mut self, allows: bool) {
        self.resting = allows;
    }

    /// After the block, for a plugin that rings for `tail` frames after
    /// its input stops (`None` for for ever): it may sleep once the input
    /// was silent for that long and its output in this block is silent.
    pub fn end_after_tail(&mut self, tail: Option<u64>, output_silent: bool) {
        self.resting = tail.is_some_and(|tail| self.quiet >= tail) && output_silent;
    }

    /// Frames the input has ended with silent and without events.
    pub fn quiet(&self) -> u64 {
        self.quiet
    }

    /// What the last block said. The device adds what it knows of changes
    /// waiting for its next block, such as a parameter to deliver.
    pub fn resting(&self) -> bool {
        self.resting
    }
}

/// A value a device tells of one of its parameters by itself
/// ([`Controller::take_changes`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    /// The position of the parameter in [`Controller::params`].
    pub index: usize,
    pub value: f64,
    /// An edit: a person moved it in the device's window, or the device
    /// changed it by itself. Not an edit: the echo of a state the host gave
    /// the device, or a value the host read back after it. The state is
    /// the truth, and its echo only mirrors it.
    pub edit: bool,
    /// It came inside a gesture: a person held the control in the
    /// device's window (CLAP's `GESTURE_BEGIN` to `GESTURE_END`, VST3's
    /// `beginEdit` to `endEdit`, LV2's `ui:touch`).
    pub gesture: bool,
    /// The value the host knew for the parameter before this one, when it
    /// knew one.
    pub before: Option<f64>,
}

impl Change {
    /// A value that mirrors a state the host gave: no edit.
    pub fn echo(index: usize, value: f64) -> Self {
        Self { index, value, edit: false, gesture: false, before: None }
    }
}

/// The main-thread side of a device that has one, such as a hosted plugin:
/// everything about it that is not processing audio.
pub trait Controller {
    /// This instance's parameters, for devices that only know them once
    /// they exist.
    fn params(&self) -> Vec<ParamInfo>;
    /// The current value of a parameter, by position in [`params`](Self::params).
    fn value(&self, index: usize) -> Option<f64>;
    /// Told whenever the host sets a parameter, alongside the change sent to
    /// the audio thread, for formats that keep a main-thread copy of the value.
    fn set_value(&mut self, _index: usize, _value: f64) {}
    /// Everything needed to bring a new instance back to this one's state.
    fn save_state(&mut self) -> Result<Option<Vec<u8>>>;
    fn load_state(&mut self, state: &[u8]) -> Result<()>;
    /// Whether the project says what the device's state is, as for a kit of
    /// samples set from a script: then a new state in the project (an edit,
    /// an undo) is loaded into the running device. A plugin's state is only
    /// read back from it, and is loaded only when the plugin is made.
    fn follows_state(&self) -> bool {
        false
    }
    /// Whether a state given with [`load_state`](Self::load_state) is not
    /// taken on yet: some plugins take it on only in their next block, and
    /// a plugin in a helper process tells its new values after that block.
    /// The host says that a device took a state on (`device.state_applied`)
    /// once this is false again.
    fn state_pending(&self) -> bool {
        false
    }
    /// Called regularly, for whatever the device needs done on the main thread.
    fn idle(&mut self) {}
    /// Whether the device needs [`idle`](Self::idle) at a frame rate now:
    /// its window is open, or it has not told yet that it took a state on.
    /// Else the host calls it only now and then, or when the device rings
    /// (see [`set_bell`](Self::set_bell)).
    fn wants_idle(&self) -> bool {
        self.editor_open() || self.state_pending()
    }
    /// Given as the device goes into the session: the device marks it
    /// when it asks for a call on the main thread from another thread (a
    /// CLAP plugin's `request_callback`, which may come from the audio
    /// thread). The host then calls [`idle`](Self::idle) soon.
    fn set_bell(&mut self, _bell: crate::Bell) {}
    /// Given as the device goes into an engine: the device wakes the engine
    /// with it when it must run its next block for a reason that sends the
    /// engine no message (a plugin asks for a block), so that an engine at
    /// rest runs it.
    fn set_waker(&mut self, _waker: crate::Waker) {}
    /// A value of a parameter as the device itself writes it ("440 Hz",
    /// "Saw"), by position in [`params`](Self::params). None when the
    /// device has no text of its own for it.
    fn value_text(&mut self, _index: usize, _value: f64) -> Option<String> {
        None
    }
    /// The value that a text stands for, as the device itself reads it:
    /// the reverse of [`value_text`](Self::value_text). None when the
    /// device cannot read it.
    fn text_value(&mut self, _index: usize, _text: &str) -> Option<f64> {
        None
    }
    /// Parameters the device changed by itself since the last call: what a
    /// user did in the device's own editor, a preset it loaded, or the echo
    /// of a state it was given (see [`Change::edit`]).
    fn take_changes(&mut self) -> Vec<Change> {
        Vec::new()
    }
    /// Whether a person holds a control of the device's window now: a
    /// gesture began and did not end. A step of the undo tree for the
    /// gesture stays open while it holds.
    fn gesture_held(&self) -> bool {
        false
    }
    /// Whether the device said that its state changed since the last call
    /// (CLAP's `state.mark_dirty`), with no parameter to tell it by.
    fn take_dirty(&mut self) -> bool {
        false
    }
    /// Whether the device has a window of its own to show.
    fn has_editor(&self) -> bool {
        false
    }
    fn editor_open(&self) -> bool {
        false
    }
    /// Show the device's own window, titled `title`.
    fn open_editor(&mut self, _title: &str) -> Result<()> {
        anyhow::bail!("this device has no editor")
    }
    fn close_editor(&mut self) {}
    /// Frames by which the device's output is behind its input, for devices
    /// that look ahead. The host holds everything else back to match. Asked
    /// again whenever the device is idled, since a setting can change it.
    fn latency(&self) -> u32 {
        0
    }
    /// Say that the device is about to render faster than real time, into
    /// a file: called once, on the main thread, before its first block. A
    /// plugin told this can do at once what it would otherwise leave to a
    /// background thread, and take its time over quality.
    fn set_offline(&mut self, _offline: bool) {}
    /// Why the device has stopped working, if it has: a plugin running in
    /// a process of its own that crashed, hung or was ended. Asked
    /// regularly; a device that is well says nothing.
    fn health(&mut self) -> Option<String> {
        None
    }
    /// Blocks the device did not deliver in time (a plugin in a helper
    /// process that was late), since it was made.
    fn late_blocks(&self) -> u64 {
        0
    }
    /// A request from a script, for devices that are fed from outside the
    /// timeline: `method` names it, `data` is whatever bytes it takes, and the
    /// answer is bytes too, so it can cross `paw.api` as plain strings.
    fn call(&mut self, method: &str, _data: &[u8]) -> Result<Vec<u8>> {
        anyhow::bail!("this device has no method `{method}`")
    }
    /// The files that it plays without ([`method::MISSING_FILES`]). None
    /// when it has them all or does not know the method. Fails when it did
    /// not answer.
    fn missing_files(&mut self) -> Result<Option<MissingFiles>> {
        Ok(self.call(method::MISSING_FILES, &[]).ok().and_then(|answer| MissingFiles::of_answer(&answer)))
    }
    /// Ask what [`call`](Self::call) answers, for a method that changes
    /// nothing in the device. The main thread waits for the answer, so a
    /// device that can hang answers in a short time or fails.
    fn question(&mut self, method: &str, data: &[u8]) -> Result<Vec<u8>> {
        self.call(method, data)
    }
    /// Whether a [`question`](Self::question) keeps the device from its
    /// blocks until it is answered, so that a sound that plays drops.
    fn question_holds_audio(&self) -> bool {
        false
    }
    /// The notes of `notes`, in the order that they play from a fresh
    /// start, that the device is not sure to sound
    /// ([`method::SILENT_NOTES`]). None when it tells nothing: it does not
    /// know the method, or its answer is not such a list.
    fn silent_notes(&mut self, notes: &[AskedNote]) -> Option<Vec<SilentNote>> {
        let data = serde_json::to_vec(notes).ok()?;
        SilentNote::of_answer(&self.question(method::SILENT_NOTES, &data).ok()?, notes.len())
    }
    /// The MIDI controllers that turn the device up and down, as it tells
    /// them ([`method::DESCRIBE`]). Empty when it tells none.
    fn volume_controllers(&mut self) -> Vec<u8> {
        self.question(method::DESCRIBE, &[]).map_or_else(|_| Vec::new(), |answer| Described::of_answer(&answer).volume_controllers())
    }
    /// The same request as [`call`](Self::call), made into a message for
    /// the device's audio side ([`Device::message`]), so that it can act
    /// on an exact frame of the song: an LV2 property set with a
    /// `patch:Set`. None when the request can only be made on the main
    /// thread, as a call. Nothing changes in the device until the message
    /// is handed to it.
    fn prepare(&mut self, _method: &str, _data: &[u8]) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
    /// Whether a thread of the device's own works now: a thread that loads
    /// a model, reads samples or analyzes audio, not the thread that runs
    /// its blocks. A plugin delivers the result of that work in a later
    /// block, so the stepped engine waits while it is true. None when the
    /// host cannot see the threads (a plugin in this process).
    fn threads_working(&self) -> Option<bool> {
        None
    }
    /// What it takes and gives besides its main stereo pair, as this
    /// instance has it.
    fn ports(&self) -> Ports {
        Ports::default()
    }
    /// The parameters that the device has and that [`params`](Self::params)
    /// does not give, by the reason. None when it gives all of them.
    fn hidden_params(&self) -> Option<&HiddenParams> {
        None
    }
}

/// The parameters of a plugin that the host does not show, by the reason,
/// so that a device with an empty list of parameters can say why.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenParams {
    /// Parameters that only stand for a MIDI controller on a channel, as a
    /// JUCE plugin gives one for each channel and controller. A MIDI
    /// controller from a clip or a lane moves them.
    pub midi_controllers: u32,
    /// The names of the parameters that the plugin marks hidden or read
    /// only.
    pub flagged: Vec<String>,
}

impl HiddenParams {
    /// Whether no parameter is hidden.
    pub fn is_empty(&self) -> bool {
        self.midi_controllers == 0 && self.flagged.is_empty()
    }
}

/// A new device, with its controller if it has one.
pub struct Instance {
    pub device: Box<dyn Device>,
    pub controller: Option<Box<dyn Controller>>,
}

impl Instance {
    pub fn simple(device: impl Device + 'static) -> Self {
        Self {
            device: Box::new(device),
            controller: None,
        }
    }
}

/// What kind of value a parameter takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum ParamKind {
    /// Off or on.
    Boolean,
    /// Named steps.
    Enum,
    /// Whole steps.
    Stepped,
    Continuous,
}

/// One parameter of a device, described the same way for every kind of
/// device: built-in, CLAP, VST3, LV2 or a Lua device.
///
/// It goes between processes as JSON, by the names of its fields (see the
/// plugin sandbox); a field left out takes its value from
/// [`ParamInfo::default`], where `automatable` is true.
///
/// Build one with [`ParamInfo::new`] or [`ParamInfo::choice`] and the
/// methods that set one field each:
/// `ParamInfo::new("gain").range(-60.0, 12.0).default_value(-6.0).unit("dB")`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the fields are the JSON of the sandbox wire and of the scan cache"
)]
pub struct ParamInfo {
    /// The identifier used in projects and scripts. Unique within a device.
    pub key: String,
    /// The device's own id for the parameter, which stays the same in a new
    /// version of the device even when the parameters are put in another
    /// order or renamed: a CLAP parameter id or a VST3 `ParamID` (in
    /// decimal), an LV2 port symbol. Empty for a device whose parameters
    /// have no id other than their key (see [`stable_id`](Self::stable_id)).
    pub id: String,
    /// The name to show.
    pub name: String,
    /// The group the parameter is in, levels joined by `/` ("Osc 1/Pitch"),
    /// where the device says; else empty.
    pub group: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: String,
    /// Names for integer steps, for parameters that choose between options.
    pub choices: Vec<String>,
    /// For a parameter that takes only some values: how many equal steps
    /// there are from `min` to `max` (one less than the values it takes).
    /// 0 for a continuous parameter.
    pub steps: u32,
    /// The parameter is a switch: off at `min`, on at `max`.
    pub boolean: bool,
    /// Each step is a named option, as `choices` names them or else as
    /// the device writes them (see [`Controller::value_text`]).
    pub enumeration: bool,
    /// The host may automate it (most parameters).
    pub automatable: bool,
    /// The device shows it, but does not take values for it.
    pub read_only: bool,
    /// The format lets it take a different value for each note (CLAP's
    /// per-note automation or modulation).
    pub per_note: bool,
}

/// An automatable parameter from 0 to 0, with no name and no unit.
impl Default for ParamInfo {
    fn default() -> Self {
        Self {
            key: String::new(),
            id: String::new(),
            name: String::new(),
            group: String::new(),
            min: 0.0,
            max: 0.0,
            default: 0.0,
            unit: String::new(),
            choices: Vec::new(),
            steps: 0,
            boolean: false,
            enumeration: false,
            automatable: true,
            read_only: false,
            per_note: false,
        }
    }
}

impl ParamInfo {
    /// A parameter whose key and shown name are `key`.
    pub fn new(key: &str) -> Self {
        Self {
            key: key.into(),
            name: key.into(),
            ..Self::default()
        }
    }

    /// A parameter that chooses between named options, the option at
    /// `default` first.
    pub fn choice(key: &str, choices: &[&str], default: usize) -> Self {
        let last = choices.len() - 1;
        Self {
            choices: choices.iter().map(|s| s.to_string()).collect(),
            steps: last as u32,
            enumeration: true,
            ..Self::new(key).range(0.0, last as f32).default_value(default as f32)
        }
    }

    /// The name to show, where it differs from the key.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.name = name.into();
        self
    }

    /// The lowest and the highest value.
    #[must_use]
    pub fn range(mut self, min: f32, max: f32) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// The value of a new device.
    #[must_use]
    pub fn default_value(mut self, default: f32) -> Self {
        self.default = default;
        self
    }

    /// The unit to show after a value (`dB`, `Hz`).
    #[must_use]
    pub fn unit(mut self, unit: &str) -> Self {
        self.unit = unit.into();
        self
    }

    /// The device's own id for the parameter: [`id`](Self::id), or the key
    /// for a device that gives none.
    pub fn stable_id(&self) -> &str {
        if self.id.is_empty() {
            &self.key
        } else {
            &self.id
        }
    }

    /// What kind of value it takes.
    pub fn kind(&self) -> ParamKind {
        if self.boolean {
            ParamKind::Boolean
        } else if self.enumeration || !self.choices.is_empty() {
            ParamKind::Enum
        } else if self.steps > 0 {
            ParamKind::Stepped
        } else {
            ParamKind::Continuous
        }
    }

    /// The number of the step nearest to `value`, for a parameter that
    /// takes steps (one with choices takes one step for each).
    pub fn step_of(&self, value: f64) -> Option<usize> {
        let steps = match self.steps {
            0 => self.choices.len().checked_sub(1).filter(|&n| n > 0)? as u32,
            n => n,
        };
        let span = self.max as f64 - self.min as f64;
        if span <= 0.0 {
            return Some(0);
        }
        let at = ((value - self.min as f64) / span * steps as f64).round();
        Some(at.clamp(0.0, steps as f64) as usize)
    }

    /// The value of step `step` (see [`step_of`](Self::step_of)).
    fn step_value(&self, step: usize) -> f64 {
        let steps = match self.steps {
            0 => self.choices.len().saturating_sub(1).max(1) as u32,
            n => n,
        };
        self.min as f64 + (self.max as f64 - self.min as f64) * step as f64 / steps as f64
    }

    /// A value as text, where the device has no text of its own for it: the
    /// name of a step, `on` or `off`, or the number in its unit, written as
    /// paw writes it everywhere (`2.5 kHz`, `-18.0 dB`, `120 ms`; the same
    /// rules as `paw.params.format`).
    pub fn format(&self, value: f64) -> String {
        if self.boolean && self.choices.is_empty() {
            let on = value > (self.min as f64 + self.max as f64) / 2.0;
            return if on { "on" } else { "off" }.into();
        }
        if let Some(choice) = self
            .step_of(value)
            .and_then(|at| self.choices.get(at))
        {
            return choice.clone();
        }
        let v = value;
        match self.unit.as_str() {
            "dB" => format!("{v:.1} dB"),
            "Hz" if v >= 1000.0 => format!("{} kHz", trim(v / 1000.0, if v >= 10000.0 { 1 } else { 2 })),
            "Hz" => format!("{} Hz", trim(v, if v < 100.0 { 1 } else { 0 })),
            "ms" if v >= 1000.0 => format!("{} s", trim(v / 1000.0, 2)),
            "ms" => format!("{} ms", trim(v, if v < 10.0 { 2 } else if v < 100.0 { 1 } else { 0 })),
            "s" if v < 1.0 => {
                let digits = if v < 0.01 { 2 } else if v < 0.1 { 1 } else { 0 };
                format!("{} ms", trim(v * 1000.0, digits))
            }
            "s" => format!("{} s", trim(v, if v < 10.0 { 2 } else { 1 })),
            ":1" if v >= self.max as f64 && self.max >= 50.0 => "∞:1".into(),
            ":1" => format!("{}:1", trim(v, if v < 10.0 { 1 } else { 0 })),
            "%" => format!("{} %", trim(v, 0)),
            "Q" => trim(v, if v < 10.0 { 2 } else { 1 }),
            "st" => format!("{} st", trim(v, 2)),
            "ct" => format!("{} ct", trim(v, 0)),
            unit => {
                let range = self.max as f64 - self.min as f64;
                let digits = if range >= 100.0 {
                    0
                } else if range >= 10.0 {
                    1
                } else if range > 2.0 {
                    2
                } else {
                    3
                };
                let number = format!("{v:.digits$}");
                if unit.is_empty() { number } else { format!("{number} {unit}") }
            }
        }
    }

    /// The value text stands for, where the device has no reading of its
    /// own: the name of a step, `on` or `off`, or a number, with no unit,
    /// with the parameter's unit, or with a larger or smaller unit of the
    /// same kind ("2.5 kHz", "2.5k" or "250 ms" for a parameter in Hz or in s).
    ///
    /// # Errors
    ///
    /// [`ParseError::NotANumber`] when the text is none of these, and
    /// [`ParseError::Unit`] for a unit that does not fit the parameter.
    pub fn parse(&self, text: &str) -> Result<f64, ParseError> {
        let text = text.trim();
        if let Some(at) = self.choices.iter().position(|c| c.eq_ignore_ascii_case(text)) {
            return Ok(self.step_value(at));
        }
        if self.boolean {
            match text.to_ascii_lowercase().as_str() {
                "on" | "true" | "yes" => return Ok(self.max as f64),
                "off" | "false" | "no" => return Ok(self.min as f64),
                _ => {}
            }
        }
        let end = text
            .char_indices()
            .find(|&(i, c)| {
                let sign = i == 0 && (c == '-' || c == '+');
                !(c.is_ascii_digit() || c == '.' || sign || c == 'e' || c == 'E')
            })
            .map_or(text.len(), |(i, _)| i);
        let value: f64 = text[..end].parse().map_err(|_| ParseError::NotANumber)?;
        let value = value * self.scale_of(text[end..].trim())?;
        if value.is_finite() { Ok(value) } else { Err(ParseError::NotANumber) }
    }

    /// What one of the unit `typed` is in the unit of the parameter: 1 for
    /// no unit or the parameter's own, the ratio of the two for a unit of
    /// the same kind.
    fn scale_of(&self, typed: &str) -> Result<f64, ParseError> {
        if typed.is_empty() || typed.eq_ignore_ascii_case(&self.unit) {
            return Ok(1.0);
        }
        let own = UnitKind::of(&self.unit);
        match (UnitKind::of(typed), own) {
            (Some((kind, typed_size)), Some((own_kind, own_size))) if kind == own_kind => Ok(typed_size / own_size),
            _ => Err(ParseError::Unit {
                typed: typed.to_owned(),
                wants: match own {
                    Some((kind, _)) => kind.words().to_owned(),
                    None if self.unit.is_empty() => "a number with no unit".to_owned(),
                    None => format!("a value in {}", self.unit),
                },
            }),
        }
    }
}

/// A kind of quantity whose value can be typed in more than one unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum UnitKind {
    Time,
    Frequency,
}

impl UnitKind {
    /// The kind of `unit` and the size of one of it in the first unit of
    /// the kind (seconds, hertz).
    fn of(unit: &str) -> Option<(Self, f64)> {
        match unit.to_ascii_lowercase().as_str() {
            "ms" => Some((Self::Time, 0.001)),
            "s" => Some((Self::Time, 1.0)),
            "hz" => Some((Self::Frequency, 1.0)),
            "khz" | "k" => Some((Self::Frequency, 1000.0)),
            _ => None,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Self::Time => "a time (ms, s)",
            Self::Frequency => "a frequency (Hz, kHz)",
        }
    }
}

/// Why a text is not a value of a parameter ([`ParamInfo::parse`]).
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The text is not a step, a switch or a number.
    #[error("not a value")]
    NotANumber,
    /// The number has a unit that the parameter does not take.
    #[error("takes {wants}: `{typed}` does not fit it")]
    Unit { typed: String, wants: String },
}

/// A number with at most `digits` decimals and no zeros at the end.
fn trim(value: f64, digits: usize) -> String {
    let mut text = format!("{value:.digits$}");
    if digits > 0 {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if text == "-0" { "0".into() } else { text }
}

/// Turn display names into keys: lower case, words joined by `_`, and a
/// number appended where two names would otherwise collide.
pub fn assign_keys(params: &mut [ParamInfo]) {
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    for param in params {
        let mut key = String::new();
        for ch in param.name.chars() {
            if ch.is_alphanumeric() {
                key.extend(ch.to_lowercase());
            } else if !key.ends_with('_') && !key.is_empty() {
                key.push('_');
            }
        }
        let key = key.trim_end_matches('_').to_string();
        let key = if key.is_empty() {
            "param".to_string()
        } else {
            key
        };
        let count = seen.entry(key.clone()).or_insert(0);
        *count += 1;
        param.key = if *count == 1 {
            key
        } else {
            format!("{key}_{count}")
        };
    }
}

/// What a device does: makes sound from notes, or changes the sound that
/// comes in. Scripts see it as `instrument` or `effect`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, strum::Display, strum::EnumString,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "lowercase")]
#[strum(
    serialize_all = "lowercase",
    const_into_str,
    parse_err_ty = anyhow::Error,
    parse_err_fn = Category::unknown
)]
pub enum Category {
    Instrument,
    #[default]
    Effect,
}

impl Category {
    /// The word scripts and projects use.
    pub const fn as_str(self) -> &'static str {
        self.into_str()
    }

    fn unknown(word: &str) -> anyhow::Error {
        anyhow::anyhow!("a category is \"instrument\" or \"effect\", not `{word}`")
    }
}

/// Where a device comes from: paw's own code, a plugin of one of the
/// formats, or a Lua script. Scripts see it as `builtin`, `clap`, `lv2`,
/// `vst3` or `lua`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, strum::Display, strum::EnumString,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "lowercase")]
#[strum(
    serialize_all = "lowercase",
    const_into_str,
    parse_err_ty = anyhow::Error,
    parse_err_fn = DeviceFormat::unknown
)]
pub enum DeviceFormat {
    #[default]
    Builtin,
    Clap,
    Lv2,
    Vst3,
    Lua,
}

impl DeviceFormat {
    /// The word scripts and projects use.
    pub const fn as_str(self) -> &'static str {
        self.into_str()
    }

    /// A plugin of one of the formats that paw hosts (CLAP, LV2, VST3).
    pub const fn is_plugin(self) -> bool {
        matches!(self, Self::Clap | Self::Lv2 | Self::Vst3)
    }

    fn unknown(word: &str) -> anyhow::Error {
        anyhow::anyhow!("no device format `{word}`")
    }
}

#[derive(Clone, Debug, Default)]
pub struct DeviceInfo {
    /// The identifier used in projects and scripts, such as `synth` or
    /// `clap:org.surge-synth-team.surge-xt`.
    pub kind: String,
    pub name: String,
    pub category: Category,
    pub format: DeviceFormat,
    pub vendor: String,
    /// The plugin's own id, as its format names it: a CLAP plugin id, a
    /// VST3 class id (the 16 bytes as 32 hex digits), an LV2 URI. Empty for
    /// a device that is not a plugin.
    pub id: String,
    /// The version the plugin gives, where it gives one.
    pub version: String,
    /// Empty for devices whose parameters are only known per instance.
    pub params: Vec<ParamInfo>,
    /// What the plugin says it is, in its format's words: a CLAP plugin's
    /// features (`audio-effect`, `ara:supported`). Empty for others.
    pub features: Vec<String>,
}

impl DeviceInfo {
    /// A device of paw's own: no vendor, no plugin id, no version.
    pub fn builtin(kind: &str, name: &str, category: Category, params: Vec<ParamInfo>) -> Self {
        Self {
            kind: kind.into(),
            name: name.into(),
            category,
            format: DeviceFormat::Builtin,
            params,
            ..Self::default()
        }
    }

    /// The same device, with the features (in CLAP's words) that it says
    /// it has, so that a script finds a device by its job and not by its
    /// name (a MIDI file puts its drum channel on a `drum-machine`).
    #[must_use]
    pub fn with_features(mut self, features: &[&str]) -> Self {
        self.features = features.iter().map(|&f| f.to_owned()).collect();
        self
    }
}

/// Creates device instances. Lives on the main thread.
pub trait DeviceFactory {
    fn info(&self) -> &DeviceInfo;
    /// The new device starts with every parameter at its default.
    fn create(&self, sample_rate: f32, max_block: usize) -> Result<Instance>;
    /// Frames of latency of a device that has no [`Controller`] to ask.
    fn latency(&self, _sample_rate: f32) -> u32 {
        0
    }
    /// The ports of a device that has no [`Controller`] to ask.
    fn ports(&self) -> Ports {
        Ports::default()
    }
    /// Whether [`start`](Self::start) makes this device without the main
    /// thread waiting for it: a plugin in a process of its own, which may
    /// take long or hang while it is made.
    fn starts_apart(&self) -> bool {
        false
    }
    /// Begin making a device, with `state` (as its controller saved it)
    /// loaded into it, and return at once; [`Starting::poll`] gives the
    /// result. None for factories that only make devices in [`create`].
    /// `test` is what a test asked of this one device. The work that waits
    /// for the device runs through `jobs`, which wakes the main thread
    /// after the work ends: the result is there to poll by then.
    ///
    /// [`create`]: Self::create
    fn start(
        &self,
        _sample_rate: f32,
        _max_block: usize,
        _state: Option<Vec<u8>>,
        _test: StartTest,
        _jobs: &dyn Spawner,
    ) -> Option<Box<dyn Starting>> {
        None
    }
}

/// Where a factory runs the work that waits for a device made apart: the
/// jobs of the kernel. The kernel counts the work as in flight until it
/// ends, and wakes its loop after the end.
pub trait Spawner {
    /// Run `work` on a thread of its own, at once. `name` names the thread.
    ///
    /// # Errors
    ///
    /// The thread could not be made.
    fn spawn(&self, name: &'static str, work: Box<dyn FnOnce() + Send>) -> std::io::Result<()>;
    /// Wake the loop of the main thread with no work: a start that failed
    /// at once has its result there to poll now.
    fn wake(&self);
}

/// What a test asked of one device that is made apart, before it starts
/// (`sandbox.hang` and `sandbox.deadline` on a device that is loading).
/// The default is what a user gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartTest {
    /// The device is not made until it is given up on: as a plugin that
    /// waits on a dead network mount.
    pub hang: bool,
    /// Give up on the device when it is not made in this time, in place
    /// of the factory's own limit.
    pub deadline: Option<std::time::Duration>,
}

/// The deadline that a test gives as data of `sandbox.deadline`: whole
/// milliseconds as text, "0" for none.
pub fn test_deadline(data: &[u8]) -> Result<Option<std::time::Duration>> {
    let text = std::str::from_utf8(data).unwrap_or_default().trim();
    let ms: u64 = text
        .parse()
        .map_err(|_| anyhow::anyhow!("sandbox.deadline takes milliseconds, not `{text}`"))?;
    Ok((ms > 0).then(|| std::time::Duration::from_millis(ms)))
}

/// A device that is being made apart from the main thread (see
/// [`DeviceFactory::start`]). Dropping it gives up on the device.
pub trait Starting {
    /// The device once it is made, with its state loaded; why it could not
    /// be made; or None while that is not known yet. Asked on the main
    /// thread, and never blocks.
    fn poll(&mut self) -> Option<Result<Instance, LoadFailure>>;
    /// Block until [`poll`](Self::poll) has its answer, at most `limit`.
    /// Gives whether the answer is there. A caller that must have the
    /// device now (a render, a script that reads the plugin) waits here
    /// for the event, not in a loop of sleeps.
    fn wait(&mut self, limit: std::time::Duration) -> bool;
}

/// A load that failed: its cause, and the words for the user.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{words}")]
pub struct LoadFailure {
    pub cause: LoadCause,
    pub words: String,
}

impl LoadFailure {
    /// A failure of the host, in `words`: it gives the cause
    /// [`LoadCause::Broken`].
    pub fn broken(words: impl Into<String>) -> Self {
        let words = words.into();
        Self { cause: LoadCause::Broken { words: words.clone() }, words }
    }
}

/// A [`DeviceFactory`] made from a descriptor and a constructor function.
pub struct FnFactory {
    pub info: DeviceInfo,
    pub make: fn(f32) -> Box<dyn Device>,
    /// Seconds by which the device's output is behind its input.
    pub latency: f32,
    /// The names of its output pairs, for a device with more than one.
    pub outputs: &'static [&'static str],
}

impl DeviceFactory for FnFactory {
    fn info(&self) -> &DeviceInfo {
        &self.info
    }

    fn create(&self, sample_rate: f32, _max_block: usize) -> Result<Instance> {
        Ok(Instance {
            device: (self.make)(sample_rate),
            controller: None,
        })
    }

    fn latency(&self, sample_rate: f32) -> u32 {
        (self.latency * sample_rate).round() as u32
    }

    fn ports(&self) -> Ports {
        Ports {
            outputs: self.outputs.iter().map(|s| s.to_string()).collect(),
            ..Ports::default()
        }
    }
}

/// Every device kind the session can instantiate, by kind name. It stays on
/// the main thread, like the factories in it.
/// Starts a rescan of the plugin files: see [`Registry::rescan`].
pub type Rescan = Rc<dyn Fn(Option<&str>) -> Box<dyn PluginRescan>>;

/// A rescan of the plugin files in two steps. [`look`](Self::look) reads
/// the files, which can take minutes, and can run on a thread.
/// [`register`](Self::register) then registers what it found, on the main
/// thread.
pub trait PluginRescan: Send {
    /// How many files [`look`](Self::look) reads.
    fn files(&self) -> usize;
    /// Read each file, and add one to `done` after each.
    fn look(&mut self, done: &std::sync::atomic::AtomicUsize);
    /// Register the plugins again with what the look found. Gives notes
    /// on the files that cannot be used.
    fn register(self: Box<Self>, registry: &mut Registry) -> Vec<String>;
}

/// Looks for plugins in one more directory and registers what it finds
/// there: see [`Registry::add_dir`].
pub type AddDir = Rc<dyn Fn(&mut Registry, &std::path::Path) -> (Vec<String>, Vec<String>)>;

/// Stops looking for plugins in a directory added before: see
/// [`Registry::remove_dir`].
pub type RemoveDir = Rc<dyn Fn(&std::path::Path)>;

/// Loads an attachment for plugins: see [`Registry::attach`].
pub type Attach = Rc<dyn Fn(&std::path::Path) -> Result<String>>;

/// The folders searched for the plugins of each format: see
/// [`Registry::plugin_dirs`].
pub type PluginDirs = Rc<dyn Fn() -> Vec<(String, Vec<std::path::PathBuf>)>>;

/// What scripts posted to the devices of one kind: each topic with its data.
type Posts = Vec<(String, Arc<[u8]>)>;

#[derive(Default, Clone)]
pub struct Registry {
    factories: BTreeMap<String, Rc<dyn DeviceFactory>>,
    rescan: Option<Rescan>,
    add_dir: Option<AddDir>,
    remove_dir: Option<RemoveDir>,
    attach: Option<Attach>,
    plugin_dirs: Option<PluginDirs>,
    /// What scripts posted to every device of a kind: by kind, each topic
    /// with its latest data, in the order the topics were first posted.
    posts: BTreeMap<String, Posts>,
    /// Kinds that were renamed, and what they are called now.
    aliases: BTreeMap<String, String>,
    /// The plugin files that refused to load when a scan looked into them:
    /// by `<format>:<name of the file without its extension>`, in
    /// lowercase, why.
    refused: BTreeMap<String, String>,
}

impl Registry {
    pub fn with_builtins() -> Self {
        let mut registry = Self::default();
        crate::devices::register(&mut registry);
        registry
    }

    pub fn register(&mut self, factory: Rc<dyn DeviceFactory>) {
        self.factories.insert(factory.info().kind.clone(), factory);
    }

    /// Keep that the plugin file `file` of `format` (`vst3`, `clap`)
    /// refused to load, and `why`, for the kinds of that format and its
    /// name that the registry does not have ([`refused`](Self::refused)).
    pub fn refuse(&mut self, format: &str, file: &std::path::Path, why: &str) {
        let Some(stem) = file.file_stem().map(|s| s.to_string_lossy()) else {
            return;
        };
        let name = file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        self.refused.insert(
            format!("{format}:{stem}").to_lowercase(),
            format!("its plugin file {name} is installed and refuses to load: {why}"),
        );
    }

    /// Keep the plugin files that refused to load in `other` too: a scan
    /// into a registry of its own.
    pub fn keep_refused(&mut self, other: &Registry) {
        self.refused.extend(other.refused.iter().map(|(file, why)| (file.clone(), why.clone())));
    }

    /// Why a kind that the registry does not have is not there, when a
    /// plugin file of its format and its name refused to load:
    /// `vst3:Guitarcatcher` and the VST3 file `Guitarcatcher.vst3`.
    pub fn refused(&self, kind: &str) -> Option<&str> {
        self.refused.get(&kind.to_lowercase()).map(String::as_str)
    }

    /// Make no more devices of `kind` (an extension that brought it was
    /// taken away); devices already made go on. Returns whether it was there.
    pub fn unregister(&mut self, kind: &str) -> bool {
        self.factories.remove(kind).is_some()
    }

    /// Make no more devices of each kind whose descriptor `drop` picks;
    /// devices already made go on.
    pub fn unregister_where(&mut self, mut drop: impl FnMut(&DeviceInfo) -> bool) {
        self.factories.retain(|_, factory| !drop(factory.info()));
    }

    /// Say how to stop looking in a directory added with [`Registry::add_dir`].
    pub fn set_remove_dir(&mut self, remove_dir: RemoveDir) {
        self.remove_dir = Some(remove_dir);
    }

    /// Look in `dir` no more (later rescans leave it out), and make no more
    /// devices of `kinds`, those found there.
    pub fn remove_dir(&mut self, dir: &std::path::Path, kinds: &[String]) {
        if let Some(remove_dir) = self.remove_dir.clone() {
            remove_dir(dir);
        }
        for kind in kinds {
            self.unregister(kind);
        }
    }

    /// Say how to look for plugins again (the program that found them knows).
    pub fn set_rescan(&mut self, rescan: Rescan) {
        self.rescan = Some(rescan);
    }

    /// Say how to look for plugins in a directory of one's choosing.
    pub fn set_add_dir(&mut self, add_dir: AddDir) {
        self.add_dir = Some(add_dir);
    }

    /// Look for plugins in `dir` too from now on, and register those in it:
    /// the device kinds found there, and notes on what could not be used.
    /// `None` when there is nothing to do it with.
    pub fn add_dir(&mut self, dir: &std::path::Path) -> Option<(Vec<String>, Vec<String>)> {
        let add_dir = self.add_dir.clone()?;
        Some(add_dir(self, dir))
    }

    /// Say how to tell the folders searched for plugins.
    pub fn set_plugin_dirs(&mut self, plugin_dirs: PluginDirs) {
        self.plugin_dirs = Some(plugin_dirs);
    }

    /// The folders searched for the plugins of each format, in order, by
    /// the name of the format (`clap`, `lv2`, `vst3`): those added with
    /// [`Registry::add_dir`] too. `None` when this program hosts no plugins.
    pub fn plugin_dirs(&self) -> Option<Vec<(String, Vec<std::path::PathBuf>)>> {
        self.plugin_dirs.as_ref().map(|plugin_dirs| plugin_dirs())
    }

    /// Say how to load an attachment for plugins.
    pub fn set_attach(&mut self, attach: Attach) {
        self.attach = Some(attach);
    }

    /// Load the attachment in `path` (a native library an extension ships,
    /// offered every plugin made from now on). Its name; an error when
    /// there is nothing to load it with or it cannot be loaded.
    pub fn attach(&mut self, path: &std::path::Path) -> Result<String> {
        let attach = self
            .attach
            .clone()
            .ok_or_else(|| anyhow::anyhow!("this program hosts no plugins"))?;
        attach(path)
    }

    /// Start to look into plugin files again: all of them, or those
    /// `name` matches. `None` when there is nothing to do it with. The
    /// caller runs [`PluginRescan::look`], then gives the rescan back to
    /// [`PluginRescan::register`].
    pub fn rescan(&self, name: Option<&str>) -> Option<Box<dyn PluginRescan>> {
        let rescan = self.rescan.clone()?;
        Some(rescan(name))
    }

    pub fn get(&self, kind: &str) -> Option<&Rc<dyn DeviceFactory>> {
        self.factories.get(kind).or_else(|| {
            self.aliases
                .get(kind)
                .and_then(|now| self.factories.get(now))
        })
    }

    /// Make devices of `old`, a kind that was renamed, as `new`: projects
    /// saved before the rename keep working.
    pub fn alias(&mut self, old: &str, new: &str) {
        self.aliases.insert(old.to_string(), new.to_string());
    }

    /// What a kind is called now: itself, unless it was renamed.
    pub fn resolve<'a>(&'a self, kind: &'a str) -> &'a str {
        match self.aliases.get(kind) {
            Some(now) if !self.factories.contains_key(kind) => now,
            _ => kind,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Rc<dyn DeviceFactory>> {
        self.factories.values()
    }

    /// Keep `data` as the latest under `topic` for devices of `kind`, to be
    /// given to every one made from now on (a render's included) through
    /// [`Controller::call`] before its first block; `None` forgets the topic.
    pub fn post(&mut self, kind: &str, topic: &str, data: Option<Arc<[u8]>>) {
        let posts = self.posts.entry(kind.to_string()).or_default();
        match (posts.iter().position(|(t, _)| t == topic), data) {
            (Some(at), Some(data)) => posts[at].1 = data,
            (None, Some(data)) => posts.push((topic.to_string(), data)),
            (Some(at), None) => {
                posts.remove(at);
            }
            (None, None) => {}
        }
    }

    /// What is posted to devices of `kind`: each topic and its latest data.
    pub fn posts(&self, kind: &str) -> &[(String, Arc<[u8]>)] {
        self.posts
            .get(self.resolve(kind))
            .map_or(&[], Vec::as_slice)
    }
}

/// The files a device keeps beside its state ([`FILE_SAVE`]), packed into
/// one answer: for each, its name's length (4 bytes, little-endian), the
/// name, its length (8 bytes) and its bytes.
pub fn pack_files(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, bytes) in files {
        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(bytes);
    }
    out
}

/// The files that [`pack_files`] packed.
pub fn unpack_files(mut data: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    fn take<'a>(data: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
        anyhow::ensure!(data.len() >= n, "the files end too early");
        let (head, rest) = data.split_at(n);
        *data = rest;
        Ok(head)
    }
    let mut files = Vec::new();
    while !data.is_empty() {
        let n = u32::from_le_bytes(take(&mut data, 4)?.try_into()?) as usize;
        let name = String::from_utf8(take(&mut data, n)?.to_vec())?;
        let n = u64::from_le_bytes(take(&mut data, 8)?.try_into()?) as usize;
        files.push((name, take(&mut data, n)?.to_vec()));
    }
    Ok(files)
}

/// The methods of [`Controller::call`] that more than one host answers
/// (scripts reach them through `paw.api.device_call`): each host matches
/// these names, and a host that does not know one fails with "no method".
pub mod method {
    /// The plugin's own presets, as JSON (`[{ id, name }]`).
    pub const PRESETS: &str = "presets";
    /// Load one of the plugin's own presets by its id, or `file:<path>`.
    pub const PRESET_LOAD: &str = "preset.load";
    /// Write the state as a preset file of the format (VST3: `.vstpreset`).
    pub const PRESET_EXPORT: &str = "preset.export";
    /// What the plugin calls its keys, as JSON (`{ "36": "Kick" }`): CLAP's note-name.
    pub const NOTE_NAMES: &str = "note-names";
    /// The properties of an LV2 plugin, as JSON.
    pub const PROPERTIES: &str = "properties";
    /// Set an LV2 property: `{ "property": uri, "value": value }`.
    pub const PROPERTY_SET: &str = "property.set";
    /// The files that the plugin plays without, as JSON
    /// ([`MissingFiles`](super::MissingFiles)), or `null` when it has them
    /// all. A render asks each plugin that it plays: one that does not know
    /// the method lacks nothing that paw can see.
    pub const MISSING_FILES: &str = "missing-files";
    /// The notes that the plugin does not sound, each with the reason, as
    /// JSON. The data is a list of [`AskedNote`](super::AskedNote) in the
    /// order that they play from a fresh start, and the answer a list of
    /// [`SilentNote`](super::SilentNote).
    pub const SILENT_NOTES: &str = "silent-notes";
    /// What the instrument is, as JSON ([`Described`](super::Described)).
    pub const DESCRIBE: &str = "describe";
}

/// The call that asks a device for the files it keeps beside its state in
/// the project, packed ([`pack_files`]); a device without such files does
/// not know the method.
pub const FILE_SAVE: &str = "paw.file.save";
/// The call that gives a device made again the files it kept, packed.
pub const FILE_LOAD: &str = "paw.file.load";
/// The call that gives a device the audio clips of its part, as JSON, each
/// time they or the tempo change; a device that does not take clips does
/// not know the method, and is not asked again.
pub const CLIPS: &str = "paw.clips";
/// The call that asks an attachment whether its plugin works on something
/// that it shows later (an ARA analysis): `1` when it does. A device that
/// does not know the method works on nothing that paw can see.
pub const BUSY: &str = "paw.busy";
/// The files that a device plays without: the rest of it sounds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct MissingFiles {
    pub count: usize,
    /// The first of them, and why it could not be read, in words.
    pub why: String,
}

impl MissingFiles {
    /// The answer to [`method::MISSING_FILES`]: `None` when the device
    /// lacks nothing.
    pub fn of_answer(answer: &[u8]) -> Option<Self> {
        serde_json::from_slice::<Option<Self>>(answer).ok()?.filter(|files| files.count > 0)
    }
}

/// A note that a device is asked about ([`method::SILENT_NOTES`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct AskedNote {
    pub key: u8,
    /// From 0 to 1.
    pub velocity: f32,
    /// From 0.
    pub channel: u8,
    /// The attribute of a MIDI 2.0 note: its type and its data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<(u8, u16)>,
}

/// When a note that a device was asked about gives no sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Silence {
    /// No note like it sounds.
    Always,
    /// It does not sound in its place, and others like it do.
    Turn,
    /// It sounds or can sound, and others like it do not.
    Sometimes,
    /// It is a keyswitch, whose silence is no fault.
    Switch,
}

/// What a device says of a note that it is not sure to sound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
pub struct SilentNote {
    /// Its place in the notes asked about, from 0.
    pub note: usize,
    pub silent: Silence,
    /// The words that come after the name of its key, such as `has no
    /// region`.
    #[serde(default)]
    pub why: String,
}

impl SilentNote {
    /// The answer to [`method::SILENT_NOTES`] about `asked` notes. None
    /// when it is not such a list, or names a note that was not asked.
    pub fn of_answer(answer: &[u8], asked: usize) -> Option<Vec<Self>> {
        serde_json::from_slice::<Vec<Self>>(answer).ok().filter(|told| told.iter().all(|silent| silent.note < asked))
    }
}

/// What paw reads of the answer to [`method::DESCRIBE`]. A device can tell
/// more there, for scripts.
#[derive(Debug, Default, Deserialize)]
pub struct Described {
    #[serde(default)]
    controllers: Vec<DescribedController>,
}

/// A MIDI controller that a device follows, and what it moves.
#[derive(Debug, Deserialize)]
struct DescribedController {
    number: u8,
    #[serde(default)]
    moves: Vec<String>,
}

impl Described {
    /// The answer, or one that tells nothing when it has another form.
    pub fn of_answer(answer: &[u8]) -> Self {
        serde_json::from_slice(answer).unwrap_or_default()
    }

    /// The controllers that scale the level of the sound. One that only
    /// chooses or crossfades the samples can leave it as it is.
    fn volume_controllers(&self) -> Vec<u8> {
        let is_level = |word: &String| matches!(word.as_str(), "amplitude" | "volume");
        self.controllers.iter().filter(|controller| controller.moves.iter().any(is_level)).map(|controller| controller.number).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_about_silent_notes_that_is_no_list_of_the_asked_notes_tells_nothing() {
        let good = SilentNote { note: 1, silent: Silence::Always, why: "has no region".into() };
        let rows: [(&str, Option<Vec<SilentNote>>); 9] = [
            ("[]", Some(Vec::new())),
            (r#"[{"note":1,"silent":"always","why":"has no region"}]"#, Some(vec![good])),
            ("", None),
            ("null", None),
            ("what?", None),
            ("{}", None),
            (r#"["always"]"#, None),
            (r#"[{"note":0,"silent":"never","why":""}]"#, None),
            (r#"[{"note":2,"silent":"always","why":"has no region"}]"#, None),
        ];
        for (answer, want) in rows {
            assert_eq!(SilentNote::of_answer(answer.as_bytes(), 2), want, "{answer:?}");
        }
    }

    #[test]
    fn the_volume_controllers_of_a_description_are_those_that_move_the_level() {
        let rows = [
            (r#"{"controllers":[{"number":1,"moves":["crossfade","cutoff"]},{"number":4,"moves":["pan"]},{"number":20,"moves":["amplitude"]},{"number":21,"moves":["volume"]}]}"#, &[20, 21][..]),
            (r#"{"controllers":[{"number":32,"moves":["choice"]},{"number":64,"moves":["choice","crossfade"]}]}"#, &[]),
            (r#"{"name":"Tuba"}"#, &[]),
            (r#"{"controllers":"all"}"#, &[]),
            ("", &[]),
        ];
        for (answer, want) in rows {
            assert_eq!(Described::of_answer(answer.as_bytes()).volume_controllers(), want, "{answer:?}");
        }
    }

    #[test]
    fn a_plugin_file_that_refuses_to_load_answers_for_the_kind_of_its_format_and_name_only() {
        let mut registry = Registry::default();
        registry.refuse("vst3", std::path::Path::new("/plugins/Guitarcatcher.vst3"), "no class");
        assert_eq!(
            registry.refused("vst3:guitarcatcher"),
            Some("its plugin file Guitarcatcher.vst3 is installed and refuses to load: no class")
        );
        assert_eq!(registry.refused("clap:Guitarcatcher"), None, "a CLAP plugin of that name is not installed");
    }

    #[test]
    fn the_words_of_a_category_a_format_and_a_quality_go_both_ways() {
        for word in ["instrument", "effect"] {
            assert_eq!(word.parse::<Category>().unwrap().to_string(), word);
        }
        for word in ["builtin", "clap", "lv2", "vst3", "lua"] {
            assert_eq!(word.parse::<DeviceFormat>().unwrap().as_str(), word);
        }
        assert_eq!(["full", "edit"].map(|w| w.parse::<Quality>().unwrap()), [Quality::Full, Quality::Edit]);
        let refused = |result: Result<(), anyhow::Error>| result.unwrap_err().to_string();
        assert_eq!(
            refused("Effect".parse::<Category>().map(drop)),
            "a category is \"instrument\" or \"effect\", not `Effect`"
        );
        assert_eq!(refused("vst2".parse::<DeviceFormat>().map(drop)), "no device format `vst2`");
        assert_eq!(refused("best".parse::<Quality>().map(drop)), "quality is \"full\" or \"edit\", not `best`");
    }

    #[test]
    fn a_parameter_goes_through_json_as_it_is() {
        let param = ParamInfo {
            id: "7".into(),
            group: "Osc 1".into(),
            steps: 3,
            read_only: true,
            per_note: true,
            ..ParamInfo::choice("Wave", &["Sine", "Saw", "Square", "Noise"], 1)
        };
        let json = serde_json::to_value(&param).unwrap();
        assert_eq!(json["read_only"], true, "the fields keep their names");
        assert_eq!(serde_json::from_value::<ParamInfo>(json).unwrap(), param);
        let bare: ParamInfo = serde_json::from_str("{}").unwrap();
        assert_eq!(bare, ParamInfo::default(), "a field left out takes its default");
        assert!(bare.automatable, "a parameter that does not say is automatable");
    }

    #[test]
    fn a_parameter_says_what_kind_of_value_it_takes() {
        let gain = ParamInfo::new("Gain").range(-24.0, 24.0).default_value(0.0).unit("dB");
        assert_eq!(gain.kind(), ParamKind::Continuous);
        assert_eq!(gain.stable_id(), "Gain", "a built-in parameter's id is its key");
        assert!(gain.automatable);
        let wave = ParamInfo::choice("Wave", &["Sine", "Saw", "Square"], 1);
        assert_eq!((wave.kind(), wave.steps), (ParamKind::Enum, 2));
        let switch = ParamInfo {
            boolean: true,
            steps: 1,
            ..ParamInfo::new("On").range(0.0, 1.0).default_value(0.0)
        };
        assert_eq!(switch.kind(), ParamKind::Boolean);
        let voices = ParamInfo {
            steps: 15,
            ..ParamInfo::new("Voices").range(1.0, 16.0).default_value(8.0)
        };
        assert_eq!(voices.kind(), ParamKind::Stepped);
    }

    #[test]
    fn a_number_takes_the_unit_of_its_parameter_or_another_of_the_same_kind() {
        let unit_error = |typed: &str, wants: &str| Err(ParseError::Unit { typed: typed.into(), wants: wants.into() });
        let rows: [(&str, &str, Result<f64, ParseError>); 15] = [
            ("Hz", "440", Ok(440.0)),
            ("Hz", "440 Hz", Ok(440.0)),
            ("Hz", "2.5 kHz", Ok(2500.0)),
            ("Hz", "2.5khz", Ok(2500.0)),
            ("Hz", "0.8k", Ok(800.0)),
            ("kHz", "500 Hz", Ok(0.5)),
            ("s", "250 ms", Ok(0.25)),
            ("ms", "1.5 s", Ok(1500.0)),
            ("ms", "20 MS", Ok(20.0)),
            ("dB", "-6 dB", Ok(-6.0)),
            ("Hz", "20 ms", unit_error("ms", "a frequency (Hz, kHz)")),
            ("ms", "2 kHz", unit_error("kHz", "a time (ms, s)")),
            ("dB", "3 Hz", unit_error("Hz", "a value in dB")),
            ("", "3 dB", unit_error("dB", "a number with no unit")),
            ("Hz", "much", Err(ParseError::NotANumber)),
        ];
        for (unit, text, want) in rows {
            let param = ParamInfo::new("P").range(-100000.0, 100000.0).default_value(0.0).unit(unit);
            assert_eq!(param.parse(text), want, "{text:?} for a parameter in {unit:?}");
        }
        assert_eq!(
            unit_error("ms", "a frequency (Hz, kHz)").unwrap_err().to_string(),
            "takes a frequency (Hz, kHz): `ms` does not fit it",
            "the message of a unit that does not fit"
        );
    }

    #[test]
    fn values_read_as_text_and_back() {
        let freq = ParamInfo::new("Freq").range(20.0, 20000.0).default_value(1000.0).unit("Hz");
        assert_eq!(freq.format(2500.0), "2.5 kHz");
        assert_eq!(freq.format(80.0), "80 Hz");
        assert_eq!(freq.parse("2.5 kHz"), Ok(2500.0));
        let gain = ParamInfo::new("Gain").range(-24.0, 24.0).default_value(0.0).unit("dB");
        assert_eq!(gain.format(-18.0), "-18.0 dB");
        assert_eq!(gain.parse("-6 dB"), Ok(-6.0));
        assert_eq!(gain.parse("loud"), Err(ParseError::NotANumber));
        let wave = ParamInfo::choice("Wave", &["Sine", "Saw", "Square"], 1);
        assert_eq!(wave.format(2.0), "Square");
        assert_eq!(wave.parse("saw"), Ok(1.0));
        // Steps of a range that is not one apart, as a VST3 list is (0 to 1).
        let list = ParamInfo {
            choices: vec!["A".into(), "B".into(), "C".into()],
            steps: 2,
            enumeration: true,
            ..ParamInfo::new("List").range(0.0, 1.0).default_value(0.0)
        };
        assert_eq!(list.format(0.5), "B");
        assert_eq!(list.parse("C"), Ok(1.0));
        let switch = ParamInfo {
            boolean: true,
            steps: 1,
            ..ParamInfo::new("On").range(0.0, 1.0).default_value(0.0)
        };
        assert_eq!(switch.format(1.0), "on");
        assert_eq!(switch.parse("off"), Ok(0.0));
    }

}
