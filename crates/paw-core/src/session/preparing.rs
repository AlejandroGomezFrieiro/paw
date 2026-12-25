//! The glue of the preparation of an offline span (ADR 0228): the turns
//! of the session move it on. The preparation itself, its needs and their
//! states are in `render/needs.rs`. This file gives it what the session
//! has: the sounds, the loads that a test holds, the factories of the
//! devices, the jobs and the context of a sync.

use paw_engine::Msg;
use paw_engine::device::{LoadFailure, StartTest};

use super::Session;
use super::deadline::{Deadline, LOAD_WAIT, SOUND_WAIT};
use super::loading::LoadJobs;
use super::render::{Failed, Kind, Load, Look, Preparation, Ready, Refusal, Waits, Work};
use super::statelanes;
use crate::model::Id;
use crate::sync::{LiveDevices, install};

impl Session {
    /// Give each device need of `preparation` its words and its part.
    pub(super) fn name_needs(&self, preparation: &mut Preparation) {
        preparation.name_devices(|kind| self.device_name(kind));
    }

    /// Move the preparation of the span of `waits` on, if it prepares.
    /// With `block`, wait on the kernel thread until each need is met or
    /// one failed, or until only devices that a test holds keep it back.
    /// Gives true when the preparation ended.
    pub(crate) fn prepare(&mut self, waits: &mut Waits, block: bool) -> bool {
        let sounds = Deadline::after(SOUND_WAIT);
        let loads = Deadline::after(LOAD_WAIT);
        loop {
            let Some((preparation, live)) = waits.preparing() else { return false };
            match self.look_at_needs(preparation, live) {
                Look::Ended => break,
                Look::Held => return false,
                Look::Working if !block => return false,
                Look::Working => self.wait_for_a_need(preparation, (&sounds, &loads)),
            }
        }
        let outcome = match waits.preparing() {
            Some((preparation, live)) => self.end_preparation(preparation, live),
            None => return false,
        };
        waits.prepared(outcome);
        true
    }

    /// The devices of `preparation` that a test holds as they load live
    /// (`sandbox.hold`): the span holds them too.
    fn held_loads(&self, preparation: &Preparation) -> Vec<Id> {
        preparation.devices().filter(|id| self.loads.held(*id)).collect()
    }

    /// Look once at the needs: take in the sounds and the devices made,
    /// and start the next loads. Never waits.
    fn look_at_needs(&mut self, preparation: &mut Preparation, live: &mut LiveDevices) -> Look {
        let sounds = self.sound_needs(&preparation.heard, preparation.sample_rate);
        let held = self.held_loads(preparation);
        for (id, instance) in preparation.take_made(&held) {
            self.install_in_span(preparation, live, id, instance);
        }
        for id in preparation.to_start(&held) {
            let load = self.start_span_load(preparation, id);
            preparation.set_load(id, load);
        }
        preparation.look(sounds, &held)
    }

    /// Begin to make a device of the span, apart from the kernel thread,
    /// with the saved state of the span's copy.
    fn start_span_load(&self, preparation: &Preparation, id: Id) -> Load {
        let Some(device) = preparation.project.device(id) else {
            return Load::Failed(LoadFailure::broken("it is not in the project"));
        };
        let jobs = LoadJobs::new(self.clock.jobs.clone(), self.clock.bell.bell(preparation.bell));
        #[expect(clippy::cast_precision_loss, reason = "a sample rate")]
        let rate = preparation.sample_rate as f32;
        match self.begin_load(device, rate, StartTest::default(), &jobs) {
            Ok(starting) => Load::Starting(starting),
            Err(failure) => Load::Failed(failure),
        }
    }

    /// Put a device of the span that was made in place of its stand-in:
    /// its messages wait for the end of the preparation.
    fn install_in_span(&mut self, preparation: &mut Preparation, live: &mut LiveDevices, id: Id, instance: paw_engine::Instance) {
        let Some(device) = preparation.project.device(id).cloned() else { return };
        let Some(&slot) = preparation.mirror.map().device_slots().get(&id) else { return };
        let target = preparation.target.clone();
        let msgs = &mut preparation.msgs;
        install(&device, instance, slot, &mut self.sync_ctx(Some(live), target), &mut |msg| msgs.push(msg));
        if let Some((part, _)) = preparation.project.find_device(id) {
            preparation.mirror.deliver_clips_to(part);
        }
    }

    /// Wait on the kernel thread for the next end of a load or of a sound,
    /// within the budgets of each. A need whose budget is over fails.
    fn wait_for_a_need(&mut self, preparation: &mut Preparation, (sounds, loads): (&Deadline, &Deadline)) {
        let held = self.held_loads(preparation);
        match loads.left() {
            Some(left) if preparation.wait_for_a_load(&held, left) => return,
            None => preparation.fail_open(Kind::Devices, LOAD_WAIT),
            Some(_) => {}
        }
        if preparation.sounds_open() {
            match sounds.left() {
                Some(left) => {
                    self.wait_for_a_sound(left);
                }
                None => preparation.fail_open(Kind::Sounds, SOUND_WAIT),
            }
        }
    }

    /// End the preparation: the span's copy of the project gets the lengths
    /// that the decodes found, and the engine's copy is brought to it with
    /// the devices made, the sounds that came in, the latency of the
    /// devices and the states of the state lanes at the start. Gives what
    /// the thread takes and the needs that it plays without, or why it
    /// does not play.
    fn end_preparation(&mut self, preparation: &mut Preparation, live: &mut LiveDevices) -> Result<(Ready, Vec<Failed>), Refusal> {
        for (id, device) in live.iter_mut() {
            if let Some(controller) = device.controller.as_mut().filter(|_| preparation.plays_device(*id)) {
                preparation.set_files(*id, &controller.missing_files());
            }
        }
        self.name_needs(preparation);
        let skipped = preparation.refuse_or_skip()?;
        if preparation.work == Work::Measure {
            self.doc.warnings.extend(skipped.iter().map(|need| need.left_out(Work::Measure)));
        }
        for (id, length) in super::stretching::length_fixes(&preparation.project, &self.sounds.audio.corrections) {
            if let Some(clip) = preparation.project.clip_mut(id) {
                clip.length = length;
            }
        }
        if preparation.sounds_waited {
            preparation.mirror.resend_clips(|clip| matches!(clip.playable(), Some(crate::model::ClipContent::Audio { .. })));
            preparation.mirror.resend_frozen(|part| crate::model::freeze::frozen_file(part).is_some());
        }
        let mut msgs = std::mem::take(&mut preparation.msgs);
        let target = preparation.target.clone();
        let project = preparation.project.clone();
        preparation.mirror.bring(project, &mut self.sync_ctx(Some(live), target), &mut |msg| msgs.push(msg), &mut Vec::new());
        self.give_starting_states(preparation, live, &mut msgs);
        let opts = preparation.opts.clone();
        let extent = self
            .span_extent(&preparation.project, &opts, preparation.work)
            .and_then(|(rate, frames)| (preparation.fits)(rate, frames).map(|()| (rate, frames)));
        let (sample_rate, frames) = extent.map_err(|err| Refusal { message: format!("{err:#}"), failed: Vec::new() })?;
        let ready = Ready {
            msgs,
            frames,
            latency: preparation.mirror.map().latency() as usize,
            plugins: live.values().any(|device| device.controller.is_some()),
            sounds: self.span_sounds(&preparation.project, &opts, sample_rate),
        };
        Ok((ready, skipped))
    }

    /// Give each device of the span the state of its state lane in force
    /// at the start, whole, so that the plugin holds it from the first
    /// frame.
    fn give_starting_states(&mut self, preparation: &Preparation, live: &mut LiveDevices, msgs: &mut Vec<Msg>) {
        let slots = preparation.mirror.map().device_slots();
        for (id, state) in &statelanes::states_at(&preparation.project, preparation.mirror.map(), preparation.opts.start) {
            let Some(device) = live.get_mut(id) else { continue };
            match statelanes::give_all(device, state) {
                Ok(params) => {
                    if let Some(&slot) = slots.get(id) {
                        msgs.extend(params.into_iter().map(|(param, value)| Msg::SetParam { device: slot, param, value }));
                    }
                }
                Err(err) => self.doc.warnings.push(format!("state `{}` of a lane: {err:#}", state.name)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::time::Duration;

    use anyhow::Result;
    use paw_engine::backend::BackendChoice;
    use paw_engine::device::method::MISSING_FILES;
    use paw_engine::device::{
        Controller, Device, DeviceFactory, DeviceInfo, Instance, Io, MissingFiles, ParamInfo, Spawner, StartTest, Starting,
    };
    use paw_engine::{ProcessCtx, Registry};
    use serde_json::Value;

    use super::*;
    use crate::doorbell::Waiter;
    use crate::document::PartOpts;
    use crate::events::KernelEvent as E;
    use crate::jobs::Mode;
    use crate::session::render::{Missing, RenderOpts};

    struct Silent;

    impl Device for Silent {
        fn process(&mut self, _ctx: &ProcessCtx, _io: &mut Io) {}
        fn set_param(&mut self, _index: u32, _value: f32) {}
    }

    /// A device made apart whose start has its answer at once.
    struct Answered(Option<Result<Instance, LoadFailure>>);

    impl Starting for Answered {
        fn poll(&mut self) -> Option<Result<Instance, LoadFailure>> {
            self.0.take()
        }

        fn wait(&mut self, _limit: Duration) -> bool {
            self.0.is_some()
        }
    }

    /// The main side of a plugin that plays without some of its files, or
    /// with `false` does not answer when it is asked for them.
    struct Lacking(bool);

    impl Controller for Lacking {
        fn params(&self) -> Vec<ParamInfo> {
            Vec::new()
        }
        fn value(&self, _index: usize) -> Option<f64> {
            None
        }
        fn save_state(&mut self) -> Result<Option<Vec<u8>>> {
            Ok(None)
        }
        fn load_state(&mut self, _state: &[u8]) -> Result<()> {
            Ok(())
        }
        fn call(&mut self, method: &str, _data: &[u8]) -> Result<Vec<u8>> {
            anyhow::ensure!(method == "missing-files", "no method {method}");
            Ok(br#"{ "count": 2, "file": "/lib/x.wav", "why": "/lib/x.wav: No such file" }"#.to_vec())
        }
        fn missing_files(&mut self) -> Result<Option<MissingFiles>> {
            anyhow::ensure!(self.0, "it did not answer");
            Ok(MissingFiles::of_answer(&self.call(MISSING_FILES, &[])?))
        }
    }

    /// A plugin that the live engine makes at once and a span makes
    /// apart: the start gives `why` as its failure, or the device. With
    /// a count, only that many starts fail. With a bool, the device has a
    /// main side, [`Lacking`].
    struct Apart(DeviceInfo, Option<&'static str>, std::cell::Cell<Option<usize>>, Option<bool>);

    impl DeviceFactory for Apart {
        fn info(&self) -> &DeviceInfo {
            &self.0
        }
        fn create(&self, _sample_rate: f32, _max_block: usize) -> Result<Instance> {
            Ok(Instance { device: Box::new(Silent), controller: None })
        }
        fn starts_apart(&self) -> bool {
            true
        }
        fn start(&self, _: f32, _: usize, _: Option<Vec<u8>>, _: StartTest, jobs: &dyn Spawner) -> Option<Box<dyn Starting>> {
            let fails = match self.2.get() {
                Some(0) => false,
                Some(left) => {
                    self.2.set(Some(left - 1));
                    true
                }
                None => true,
            };
            let outcome = match self.1.filter(|_| fails) {
                Some(why) => Err(LoadFailure::broken(why)),
                None => Ok(Instance { device: Box::new(Silent), controller: self.3.map(|answers| Box::new(Lacking(answers)) as Box<dyn Controller>) }),
            };
            jobs.wake();
            Some(Box::new(Answered(Some(outcome))))
        }
    }

    /// Where a plugin fails to load: nowhere, in each start, or only in
    /// the session, so that its status is failed and the span makes it.
    #[derive(Clone, Copy)]
    enum Fails {
        No,
        Always(&'static str),
        InTheSession(&'static str),
        /// It loads, and lacks two of its files.
        ItsFiles,
        /// It loads, and does not answer the question for its files.
        ToAnswer,
    }

    /// Render one beat of a part with a plugin on it, turn by turn as the
    /// loop does, and give the event that ended the render.
    fn render_with(fails: Fails, missing: Missing) -> E {
        let mut registry = Registry::with_builtins();
        let (why, count) = match fails {
            Fails::No | Fails::ItsFiles | Fails::ToAnswer => (None, None),
            Fails::Always(why) => (Some(why), None),
            Fails::InTheSession(why) => (Some(why), Some(1)),
        };
        let name = if why.is_some() { "Broken" } else { "Sound" };
        let info = DeviceInfo { kind: "apart".into(), name: name.into(), ..Default::default() };
        let answers = match fails {
            Fails::ItsFiles => Some(true),
            Fails::ToAnswer => Some(false),
            _ => None,
        };
        registry.register(Rc::new(Apart(info, why, std::cell::Cell::new(count), answers)));
        let mut session = Session::for_test(BackendChoice::Step, registry);
        let waiter = Waiter::new().unwrap();
        session.set_doorbell(waiter.doorbell().clone(), Mode::Threads);
        let in_session = matches!(fails, Fails::InTheSession(_));
        session.set_load_apart(in_session);
        let part = session.doc.part_add(PartOpts { name: Some("Vln".into()), ..Default::default() }).unwrap();
        session.device_add(part, "apart", Default::default()).unwrap();
        session.flush();
        while in_session && session.loads.busy() {
            if !session.poll_loads() {
                waiter.wait(None).unwrap();
                waiter.doorbell().take();
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let opts = RenderOpts { end: Some(1.0), tail: 0.0, missing, ..Default::default() };
        session.render_start(&dir.path().join("mix.wav"), &opts).unwrap();
        session.doc.events.clear();
        while session.rendering() {
            if !session.render_poll() && session.render_agenda().tick.is_none() {
                waiter.wait(None).unwrap();
                waiter.doorbell().take();
            }
        }
        session.doc.events.iter().map(|e| e.event.clone()).find(|e| matches!(e, E::RenderDone(_) | E::RenderFailed(_))).expect("the render ended")
    }

    #[test]
    fn a_render_stops_or_tells_when_a_device_is_not_made_or_lacks_files() {
        type LeftOutOrError = std::result::Result<Vec<&'static str>, &'static str>;
        let stopped = "render not started: Broken on Vln did not load (it crashed): missing=skip renders without them";
        let lacks = "render not started: Sound on Vln plays without 2 of its files (/lib/x.wav: No such file): missing=skip renders without them";
        let plays = "Sound on Vln plays without 2 of its files (/lib/x.wav: No such file): the render plays the rest";
        let rows: [(&str, Fails, Missing, LeftOutOrError); 9] = [
            ("made", Fails::No, Missing::Stop, Ok(vec![])),
            ("failed and stop", Fails::Always("it crashed"), Missing::Stop, Err(stopped)),
            (
                "failed and skip",
                Fails::Always("it crashed"),
                Missing::Skip,
                Ok(vec!["Broken on Vln did not load (it crashed): the render leaves it out"]),
            ),
            ("failed in the session, its status failed", Fails::InTheSession("it crashed"), Missing::Stop, Err(stopped)),
            (
                "failed, and the work has no option",
                Fails::Always("it crashed"),
                Missing::Tell,
                Err("render not started: Broken on Vln did not load (it crashed)"),
            ),
            ("lacks files and stop", Fails::ItsFiles, Missing::Stop, Err(lacks)),
            ("lacks files and skip", Fails::ItsFiles, Missing::Skip, Ok(vec![plays])),
            (
                "does not answer",
                Fails::ToAnswer,
                Missing::Stop,
                Err("render not started: Sound on Vln did not load (it did not answer): missing=skip renders without them"),
            ),
            ("lacks files and tell", Fails::ItsFiles, Missing::Tell, Ok(vec![plays])),
        ];
        for (row, fails, missing, expected) in rows {
            match (render_with(fails, missing), expected) {
                (E::RenderDone(info), Ok(left_out)) => {
                    let said: Vec<&str> = info["left_out"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
                    assert_eq!(said, left_out, "{row}");
                }
                (E::RenderFailed(end), Err(message)) => {
                    assert_eq!(end.error.as_deref(), Some(message), "{row}");
                    let needs: Vec<(&str, &str, bool)> = end.needs.iter().map(|need| (need.what.as_str(), need.why.as_str(), need.plays)).collect();
                    let named = match fails {
                        Fails::ItsFiles => ("Sound on Vln", "plays without 2 of its files (/lib/x.wav: No such file)", true),
                        Fails::ToAnswer => ("Sound on Vln", "it did not answer", false),
                        _ => ("Broken on Vln", "it crashed", false),
                    };
                    assert_eq!(needs, [named], "{row}: the event names the need");
                    assert!(end.needs[0].device.is_some() && end.needs[0].part.is_some(), "{row}: with its address");
                }
                (ended, _) => panic!("{row}: the render ended with {ended:?}"),
            }
        }
    }
}
