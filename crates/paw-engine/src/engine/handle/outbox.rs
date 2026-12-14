//! What a send does when the queue to the audio thread is full. The
//! message waits on the main thread, in the order of the sends, and the
//! audio thread never waits.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use rtrb::{Producer, PushError};

use super::super::msg::Msg;

/// How long a send waits for the audio thread to make room in a full
/// queue, before its message waits in the outbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patience {
    /// No wait: the owner of the stream plays the blocks (the stepped
    /// backend), so no room comes while the send waits.
    NoWait,
    /// A wait of at most this time. The audio thread takes all queued
    /// messages in each block, so a longer wait means that it stopped.
    Bounded(Duration),
}

impl Default for Patience {
    fn default() -> Self {
        Self::Bounded(Duration::from_secs(1))
    }
}

/// Why messages wait in the outbox. The messages are kept: they go to the
/// engine, in order, when it has room.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum QueueFull {
    /// The stepped backend takes messages only when a block plays.
    #[error("the engine queue is full: play a block")]
    Stepped,
    /// The audio thread took no message for the whole wait.
    #[error(
        "the audio engine took no changes for {:.1} s: paw keeps them and sends them when the engine takes them again",
        waited.as_secs_f64()
    )]
    Stalled { waited: Duration },
}

/// The time of a bounded wait, and its pause between two tries.
pub(super) trait WaitClock: Send {
    fn now(&self) -> Duration;
    fn pause(&mut self);
}

/// The wall clock, with a pause of 1 ms.
struct SystemClock {
    start: Instant,
}

impl WaitClock for SystemClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn pause(&mut self) {
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The messages that did not fit in the queue, and the stall that put
/// them there.
pub(crate) struct Outbox {
    /// The messages in the order of their sends. When it is not empty, each
    /// new message goes after them, so that the engine takes all in order.
    waiting: VecDeque<Msg>,
    pub(super) patience: Patience,
    pub(super) clock: Box<dyn WaitClock>,
    /// The cause of the stall that started the outbox, until a caller
    /// takes it. Each stall gives its cause once.
    fresh: Option<QueueFull>,
}

impl Default for Outbox {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            patience: Patience::default(),
            clock: Box::new(SystemClock { start: Instant::now() }),
            fresh: None,
        }
    }
}

impl Outbox {
    pub(super) fn send(&mut self, tx: &mut Producer<Msg>, msg: Msg) {
        if !self.flush(tx) {
            self.waiting.push_back(msg);
            return;
        }
        let Err(PushError::Full(msg)) = tx.push(msg) else {
            return;
        };
        if let Err((msg, full)) = self.wait_for_room(tx, msg) {
            self.waiting.push_back(msg);
            self.fresh = Some(full);
        }
    }

    /// Queue a message with no wait, behind the messages that wait. When
    /// one of them still waits or the queue is full, the message comes back.
    pub(super) fn try_send(&mut self, tx: &mut Producer<Msg>, msg: Msg) -> Result<(), Msg> {
        if !self.flush(tx) {
            return Err(msg);
        }
        tx.push(msg).map_err(|PushError::Full(msg)| msg)
    }

    /// Move the waiting messages into the queue while it has room. True
    /// when none waits.
    pub(super) fn flush(&mut self, tx: &mut Producer<Msg>) -> bool {
        while let Some(msg) = self.waiting.pop_front() {
            if let Err(PushError::Full(back)) = tx.push(msg) {
                self.waiting.push_front(back);
                return false;
            }
        }
        true
    }

    pub(super) fn len(&self) -> usize {
        self.waiting.len()
    }

    pub(super) fn take_stall(&mut self) -> Option<QueueFull> {
        self.fresh.take()
    }

    fn wait_for_room(&mut self, tx: &mut Producer<Msg>, msg: Msg) -> Result<(), (Msg, QueueFull)> {
        let Patience::Bounded(bound) = self.patience else {
            return Err((msg, QueueFull::Stepped));
        };
        let start = self.clock.now();
        let mut msg = msg;
        loop {
            let waited = self.clock.now().saturating_sub(start);
            if waited >= bound {
                return Err((msg, QueueFull::Stalled { waited }));
            }
            self.clock.pause();
            match tx.push(msg) {
                Ok(()) => return Ok(()),
                Err(PushError::Full(back)) => msg = back,
            }
        }
    }
}
