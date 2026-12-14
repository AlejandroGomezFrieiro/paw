//! The main thread's end of the engine.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

mod outbox;

use std::sync::Arc;

use paw_types::EventKind;
use rtrb::{Consumer, Producer, RingBuffer};

use crate::midi_out::MidiOut;

use super::{Engine, Waker};
use super::msg::{Garbage, Msg};
use super::shared::Shared;

pub use outbox::{Patience, QueueFull};
pub(super) use outbox::Outbox;

/// The main thread's end of the engine.
pub struct EngineHandle {
    pub(super) tx: Producer<Msg>,
    pub(super) garbage: Consumer<Garbage>,
    pub shared: Arc<Shared>,
    pub sample_rate: f64,
    pub(super) midi_tx: Option<Producer<(u32, EventKind)>>,
    pub(super) waker: Waker,
    /// The messages that wait for room in the queue.
    pub(super) outbox: Outbox,
}

impl EngineHandle {
    /// What wakes the engine from rest without a message, for a device to
    /// keep ([`Controller::set_waker`]).
    ///
    /// [`Controller::set_waker`]: crate::device::Controller::set_waker
    pub fn waker(&self) -> Waker {
        self.waker.clone()
    }

    /// The sending end of the engine's MIDI input queue, for the one thread
    /// that reads MIDI ports. Notes pushed into it reach every armed part at
    /// the start of the next callback.
    /// Each message comes with the key of the port it came from.
    pub fn take_midi_input(&mut self) -> Option<Producer<(u32, EventKind)>> {
        self.midi_tx.take()
    }

    /// The receiving end of a new queue of the MIDI the parts send to their
    /// output ports, for the one thread that sends it on
    /// ([`MidiOutputs::set_queue`]). Until one is asked for, nothing is
    /// sent: an offline render never is.
    ///
    /// [`MidiOutputs::set_queue`]: crate::midi_out::MidiOutputs::set_queue
    pub fn midi_output(&mut self) -> Consumer<MidiOut> {
        let (tx, rx) = RingBuffer::new(crate::midi_out::MIDI_OUT_CAPACITY);
        self.send(Msg::SetMidiOut(Some(Box::new(tx))));
        rx
    }

    /// The receiving end of a new queue of everything the engine plays, left
    /// and right interleaved, with room for `seconds` of it, for one thread
    /// to read. Until it is asked for (and after [`stop_monitor`]) nothing
    /// is copied.
    ///
    /// [`stop_monitor`]: Self::stop_monitor
    pub fn monitor(&mut self, seconds: f64) -> Consumer<f32> {
        let (tx, rx) = RingBuffer::new(((self.sample_rate * seconds) as usize).max(64) * 2);
        self.send(Msg::SetMonitor(Some(Box::new(tx))));
        rx
    }

    /// Stop copying what the engine plays.
    pub fn stop_monitor(&mut self) {
        self.send(Msg::SetMonitor(None));
    }

    /// Queue a message, or hand it back if the queue is full or messages
    /// wait in the outbox. The message goes after the waiting messages, so
    /// it never overtakes one.
    pub fn try_send(&mut self, msg: Msg) -> Result<(), Msg> {
        self.rest_readings_of_removal(&msg);
        self.outbox.try_send(&mut self.tx, msg)
    }

    /// Queue a message. It never waits for ever and never loses the
    /// message. When the queue is full, it waits as the [`Patience`] lets
    /// it for the audio thread to make room. Then the message waits in the
    /// outbox, after the messages that wait there already, and
    /// [`take_stall`](Self::take_stall) gives the cause.
    pub fn send(&mut self, msg: Msg) {
        self.rest_readings_of_removal(&msg);
        self.outbox.send(&mut self.tx, msg);
    }

    fn rest_readings_of_removal(&self, msg: &Msg) {
        match msg {
            Msg::RemoveDevice { slot } => self.shared.rest_device_readings(*slot),
            Msg::RemovePart { slot } => self.shared.rest_part_readings(*slot),
            _ => {}
        }
    }

    /// How long a send waits for room in a full queue. The owner of a
    /// stepped stream gives [`Patience::NoWait`].
    pub fn set_patience(&mut self, patience: Patience) {
        self.outbox.patience = patience;
    }

    /// Move the messages of the outbox into the queue while it has room.
    /// True when no message waits.
    pub fn flush_outbox(&mut self) -> bool {
        self.outbox.flush(&mut self.tx)
    }

    /// The count of messages that wait in the outbox.
    pub fn waiting(&self) -> usize {
        self.outbox.len()
    }

    /// The cause of the stall that started the outbox, once for each
    /// stall.
    pub fn take_stall(&mut self) -> Option<QueueFull> {
        self.outbox.take_stall()
    }

    /// Queue a message for an engine this thread drives itself, pumping the
    /// engine to make room if the queue is full.
    pub fn send_while(&mut self, msg: Msg, engine: &mut Engine) {
        let mut msg = msg;
        while let Err(back) = self.try_send(msg) {
            msg = back;
            engine.pump();
        }
    }

    /// Free whatever the audio thread has finished with.
    pub fn collect_garbage(&mut self) {
        while self.garbage.pop().is_ok() {}
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use std::time::Duration;

    use super::outbox::WaitClock;
    use super::*;

    /// A clock that moves 1 ms at each pause, and counts the pauses.
    struct FakeClock {
        now: Duration,
        pauses: Arc<AtomicU32>,
    }

    impl WaitClock for FakeClock {
        fn now(&self) -> Duration {
            self.now
        }

        fn pause(&mut self) {
            self.now += Duration::from_millis(1);
            self.pauses.fetch_add(1, Relaxed);
        }
    }

    /// An engine whose queue is full of seeks to beat 1, and the count of
    /// the pauses of its handle's clock.
    fn full(patience: Patience) -> (Engine, EngineHandle, u32, Arc<AtomicU32>) {
        let (engine, mut handle) = Engine::new(48000.0).unwrap();
        let pauses = Arc::new(AtomicU32::new(0));
        handle.outbox.clock = Box::new(FakeClock { now: Duration::ZERO, pauses: pauses.clone() });
        handle.set_patience(patience);
        let mut queued = 0;
        while handle.try_send(Msg::Seek(1.0)).is_ok() {
            queued += 1;
        }
        (engine, handle, queued, pauses)
    }

    #[test]
    fn a_send_into_the_full_queue_of_a_stepped_engine_gives_the_error_with_no_wait() {
        let (mut engine, mut handle, queued, pauses) = full(Patience::NoWait);

        handle.send(Msg::Seek(42.0));

        assert_eq!(pauses.load(Relaxed), 0, "the send waited");
        let stall = handle.take_stall();
        assert_eq!(stall, Some(QueueFull::Stepped));
        assert_eq!(stall.unwrap().to_string(), "the engine queue is full: play a block");
        assert_eq!(handle.waiting(), 1);
        engine.pump();
        assert!(handle.flush_outbox(), "the outbox moves into the queue that has room");
        let (mut left, mut right) = (vec![0.0f32; 64], vec![0.0f32; 64]);
        engine.process(&mut left, &mut right);
        assert_eq!(engine.shared().seeks(), queued + 1, "each message reaches the engine");
        assert_eq!(engine.shared().position().to_bits(), 42.0f64.to_bits(), "the kept message comes last");
    }

    #[test]
    fn a_message_of_try_send_or_send_while_never_overtakes_a_waiting_message() {
        for through_send_while in [false, true] {
            let (mut engine, mut handle, queued, _) = full(Patience::NoWait);
            handle.send(Msg::Seek(10.0));
            assert_eq!(handle.waiting(), 1);

            if through_send_while {
                handle.send_while(Msg::Seek(20.0), &mut engine);
            } else {
                let mut msg = Msg::Seek(20.0);
                while let Err(back) = handle.try_send(msg) {
                    msg = back;
                    engine.pump();
                }
            }

            assert!(handle.flush_outbox());
            let (mut left, mut right) = (vec![0.0f32; 64], vec![0.0f32; 64]);
            engine.process(&mut left, &mut right);
            assert_eq!(engine.shared().seeks(), queued + 2, "each message reaches the engine");
            assert_eq!(engine.shared().position().to_bits(), 20.0f64.to_bits(), "the later message comes last");
        }
    }

    #[test]
    fn a_stalled_audio_thread_holds_the_sender_only_for_the_bound_of_the_first_send() {
        let (_engine, mut handle, _, pauses) = full(Patience::Bounded(Duration::from_millis(50)));

        handle.send(Msg::Seek(42.0));
        let stall = handle.take_stall();
        handle.send(Msg::Seek(43.0));

        assert_eq!(stall, Some(QueueFull::Stalled { waited: Duration::from_millis(50) }));
        assert_eq!(
            stall.unwrap().to_string(),
            "the audio engine took no changes for 0.1 s: paw keeps them and sends them when the engine takes them again"
        );
        assert_eq!(pauses.load(Relaxed), 50, "only the first send of a stall waits");
        assert_eq!(handle.waiting(), 2, "a send behind waiting messages waits in the outbox");
        assert_eq!(handle.take_stall(), None, "a stall gives its cause once");
    }
}
