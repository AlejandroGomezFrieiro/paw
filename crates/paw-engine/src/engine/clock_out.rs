//! The song's clock to MIDI ports, so that other gear plays in time.
//!
//! While the song plays, each port gets 24 clock ticks for each quarter
//! note, each on the frame of its beat on the tempo map, so that a tempo
//! change or a ramp changes their spacing on its frame. Play from the
//! start of the song sends Start. Play from another place sends the song
//! position and then Continue. A stop sends Stop.
//!
//! A jump while the song plays (a seek, the loop's wrap) sends Stop, the
//! new song position and Continue. A receiver can ignore a song position
//! while it runs, so the stop before it makes each receiver take it.
//!
//! A song position counts sixteenth notes, and the receiver continues on
//! the first tick after Continue. Play from between two sixteenths gives
//! the next sixteenth as the position, and the ticks start there.

use crate::midi_out::{ClockMessage, ClockPorts};

use super::clock::Clock;

/// Clock ticks in a quarter note.
const TICKS_PER_BEAT: u64 = 24;
/// Clock ticks in a sixteenth note, the unit of a song position.
const TICKS_PER_SIXTEENTH: u64 = 6;
/// The largest song position: 14 bits.
const LAST_POSITION: u64 = 0x3FFF;
/// How far under a sixteenth a beat can be and still be on it: far under
/// a frame.
const ON_SIXTEENTH: f64 = 1e-9;

/// What the clock of one block is sent from.
pub(super) struct ClockBlock<'a> {
    /// The block's beats while the song plays, else `None`.
    pub(super) clock: Option<Clock<'a>>,
    /// The beats of the block: `end` is the beat after its last frame.
    pub(super) start: f64,
    pub(super) end: f64,
    /// The engine's count of seeks.
    pub(super) seeks: u32,
}

/// The ports that get the song's clock, and what they were told.
#[derive(Default)]
pub(super) struct ClockOut {
    pub(super) ports: ClockPorts,
    /// The ports were told to play, and not told to stop since.
    running: bool,
    /// The next tick to send, from the start of the song: tick `n` is on
    /// beat `n / 24`.
    next_tick: u64,
    /// The engine's count of seeks at the last block.
    seeks: u32,
    /// The loop wrapped while the ports ran.
    wrapped: bool,
}

impl ClockOut {
    /// The ports `ports`, told nothing yet, at the engine's count of seeks.
    pub(super) fn new(ports: ClockPorts, seeks: u32) -> Self {
        Self {
            ports,
            seeks,
            ..Self::default()
        }
    }

    /// Whether the ports were told to play and not told to stop.
    pub(super) fn running(&self) -> bool {
        self.running
    }

    /// The song goes back to the loop's start.
    pub(super) fn wrap(&mut self) {
        self.wrapped = self.running;
    }

    /// The messages of a block, each with its frame in the block, in the
    /// order they leave.
    pub(super) fn block(&mut self, block: &ClockBlock<'_>, mut emit: impl FnMut(usize, ClockMessage)) {
        let seeked = std::mem::replace(&mut self.seeks, block.seeks) != block.seeks;
        let jumped = std::mem::take(&mut self.wrapped) || seeked;
        let Some(clock) = block.clock else {
            if self.running {
                self.running = false;
                emit(0, ClockMessage::Stop);
            } else if jumped {
                emit(0, ClockMessage::SongPosition(position(sixteenth_at(block.start))));
            }
            return;
        };
        if self.running && jumped {
            emit(0, ClockMessage::Stop);
        }
        if !self.running || jumped {
            self.play_from(block.start, &mut emit);
        }
        loop {
            let beat = tick_beat(self.next_tick);
            if beat >= block.end {
                break;
            }
            emit(clock.frame_in_block(beat), ClockMessage::Tick);
            self.next_tick += 1;
        }
    }

    /// Tell the ports to play from `beat`: Start from the start of the
    /// song, else the song position and Continue.
    fn play_from(&mut self, beat: f64, emit: &mut impl FnMut(usize, ClockMessage)) {
        let sixteenth = sixteenth_at(beat);
        self.next_tick = sixteenth * TICKS_PER_SIXTEENTH;
        self.running = true;
        if sixteenth == 0 {
            emit(0, ClockMessage::Start);
        } else {
            emit(0, ClockMessage::SongPosition(position(sixteenth)));
            emit(0, ClockMessage::Continue);
        }
    }
}

/// The beat of tick `tick`.
fn tick_beat(tick: u64) -> f64 {
    #[expect(clippy::cast_precision_loss, reason = "a tick of a song is far under 2^52")]
    let tick = tick as f64;
    tick / TICKS_PER_BEAT as f64
}

/// The first sixteenth note at or after `beat`.
fn sixteenth_at(beat: f64) -> u64 {
    let sixteenth = (beat * 4.0 - ON_SIXTEENTH).ceil().max(0.0);
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a beat of the song is finite and not negative")]
    let sixteenth = sixteenth as u64;
    sixteenth
}

/// A sixteenth as a song position: positions past the last stay on it.
fn position(sixteenth: u64) -> u16 {
    u16::try_from(sixteenth.min(LAST_POSITION)).unwrap_or(u16::MAX)
}
