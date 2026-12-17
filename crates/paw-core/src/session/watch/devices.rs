//! The state of the watch of the audio device and the MIDI ports: when to
//! look, the device that went away and how to open it again, and the ports
//! that went. The glue in `session/watch.rs` restarts the engine and tells
//! the events.

use std::collections::BTreeSet;
use std::time::Duration;

use paw_engine::backend::{self, BackendChoice, BackendOptions, StreamInfo, find_device};
use serde::Serialize;

use crate::clock::ScheduleTime;

/// How often the device and the MIDI ports are looked at.
const LOOK: Duration = Duration::from_millis(200);

/// The shortest time between two tries of a device that went.
const SHORTEST_PERIOD: Duration = Duration::from_millis(10);

pub(in crate::session) struct Watch {
    /// Reopen the device by itself once it is back.
    auto: bool,
    /// How often to look for it while it is gone.
    period: Duration,
    /// When the device and the ports were last looked at.
    last_look: ScheduleTime,
    gone: Option<Gone>,
    /// The MIDI ports there were at the last look, and those that went.
    ports: Option<BTreeSet<String>>,
    ports_gone: BTreeSet<String>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            auto: true,
            period: Duration::from_secs(3),
            last_look: ScheduleTime::ZERO,
            gone: None,
            ports: None,
            ports_gone: BTreeSet::new(),
        }
    }
}

/// A device that went away.
struct Gone {
    /// What it was opened with, to open it again the same way.
    wanted: BackendOptions,
    /// Its name, as told.
    name: String,
    /// When to look for it next, on the schedule clock.
    next_try: ScheduleTime,
    /// Why the last try to open it again failed, as the user was told.
    told: Option<String>,
}

/// The audio device that went away and is waited for (`engine_get().lost`).
#[derive(Clone, Copy, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "AudioLost")]
pub(crate) struct Lost<'a> {
    pub device: &'a str,
    /// Whether paw goes back to it by itself when it comes back.
    pub auto: bool,
}

/// What a try of the device that went found.
pub(in crate::session) enum Tried {
    /// No device went.
    NoneGone,
    /// The device is not there yet.
    NotBack,
    /// The device is there: what it was opened with, and its name.
    Back { wanted: BackendOptions, name: String },
}

/// The MIDI ports that went away and those that came back since the last
/// look.
#[derive(Default)]
pub(in crate::session) struct PortChanges {
    pub gone: Vec<String>,
    pub back: Vec<String>,
}

impl Watch {
    /// The next time on the schedule clock when the watch looks: the next
    /// look, or the next try of a device that went.
    pub(in crate::session) fn next_due(&self) -> ScheduleTime {
        let look = self.last_look + LOOK;
        self.gone.as_ref().map_or(look, |gone| look.min(gone.next_try))
    }

    /// Whether it is time to look at `now`: the look is then noted.
    pub(in crate::session) fn look(&mut self, now: ScheduleTime) -> bool {
        if now < self.last_look + LOOK {
            return false;
        }
        self.last_look = now;
        true
    }

    /// Whether a device went away and is waited for.
    pub(in crate::session) fn is_gone(&self) -> bool {
        self.gone.is_some()
    }

    /// The device that went is waited for no more: it is back, or another
    /// device was opened.
    pub(in crate::session) fn forget_gone(&mut self) {
        self.gone = None;
    }

    /// The device of `info` went away at `now`: wait for it, to open it
    /// again with `wanted`. Gives whether paw goes back to it by itself.
    pub(in crate::session) fn device_lost(&mut self, info: &StreamInfo, wanted: BackendOptions, now: ScheduleTime) -> bool {
        self.gone = Some(Gone { wanted, name: device_name(info), next_try: now + self.period, told: None });
        self.auto
    }

    /// The name of the device that went, when one went.
    pub(in crate::session) fn gone_name(&self) -> Option<&str> {
        self.gone.as_ref().map(|gone| gone.name.as_str())
    }

    /// Whether the user is to hear `why`, the reason a try of the device
    /// that went failed: once for each reason, not at each try.
    pub(in crate::session) fn is_news(&mut self, why: &str) -> bool {
        let Some(gone) = self.gone.as_mut() else { return false };
        if gone.told.as_deref() == Some(why) {
            return false;
        }
        gone.told = Some(why.to_owned());
        true
    }

    /// Whether the device that went is tried again by itself at `now`.
    pub(in crate::session) fn retry_due(&self, now: ScheduleTime) -> bool {
        self.gone.as_ref().is_some_and(|gone| self.auto && now >= gone.next_try)
    }

    /// Try the device that went at `now`: the next try is a period later.
    pub(in crate::session) fn try_again(&mut self, now: ScheduleTime) -> Tried {
        let Some(gone) = self.gone.as_mut() else {
            return Tried::NoneGone;
        };
        gone.next_try = now + self.period;
        if !device_back(&gone.wanted) {
            return Tried::NotBack;
        }
        Tried::Back { wanted: gone.wanted.clone(), name: gone.name.clone() }
    }

    /// Reopen the device by itself when it comes back, and how often to
    /// look for it, from `now`.
    pub(in crate::session) fn set(&mut self, auto: Option<bool>, period: Option<Duration>, now: ScheduleTime) {
        if let Some(auto) = auto {
            self.auto = auto;
        }
        if let Some(period) = period {
            self.period = period.max(SHORTEST_PERIOD);
            if let Some(gone) = self.gone.as_mut() {
                gone.next_try = gone.next_try.min(now + self.period);
            }
        }
    }

    /// The device that went away and is waited for, if one has.
    pub(in crate::session) fn lost(&self) -> Option<Lost<'_>> {
        self.gone.as_ref().map(|gone| Lost { device: &gone.name, auto: self.auto })
    }

    /// Compare the MIDI ports of this look, `now`, with those of the last
    /// look. Without the audio device the ports are closed, not gone: the
    /// comparison starts again once it is back.
    pub(in crate::session) fn ports(&mut self, now: impl FnOnce() -> BTreeSet<String>) -> PortChanges {
        if self.gone.is_some() {
            self.ports = None;
            return PortChanges::default();
        }
        let now = now();
        let Some(before) = self.ports.replace(now.clone()) else {
            return PortChanges::default();
        };
        let gone: Vec<String> = before.difference(&now).cloned().collect();
        self.ports_gone.extend(gone.iter().cloned());
        let back: Vec<String> = now.iter().filter(|p| self.ports_gone.contains(*p)).cloned().collect();
        for port in &back {
            self.ports_gone.remove(port);
        }
        PortChanges { gone, back }
    }
}

/// The name of the device of `info`, as told: the output, and the input
/// when it is another device.
fn device_name(info: &StreamInfo) -> String {
    if info.input_device != "none" && info.input_device != info.device {
        format!("{} / {}", info.device, info.input_device)
    } else {
        info.device.clone()
    }
}

/// How to open the device of `info` again as it ran: the same rate and
/// block, the same devices, from what `backend` asked for.
pub(in crate::session) fn wanted_again(backend: &BackendOptions, info: &StreamInfo) -> BackendOptions {
    let mut wanted = backend.clone();
    wanted.sample_rate = Some(info.sample_rate);
    if wanted.buffer_size.is_none() && info.buffer_size > 0 {
        wanted.buffer_size = Some(info.buffer_size);
    }
    if wanted.output_device.is_none() && !info.device_id.is_empty() {
        wanted.output_device = Some(info.device_id.clone());
    }
    if wanted.input_device.is_none() && !info.input_device_id.is_empty() {
        wanted.input_device = Some(info.input_device_id.clone());
    }
    wanted
}

/// The null backend at `rate` with the block of `buffer_size`: the engine
/// goes on without sound.
pub(in crate::session) fn without_sound(rate: u32, buffer_size: Option<u32>) -> BackendOptions {
    BackendOptions {
        backend: BackendChoice::Null,
        sample_rate: Some(rate),
        buffer_size,
        input: false,
        ..BackendOptions::default()
    }
}

/// Whether the device that went is there again.
fn device_back(wanted: &BackendOptions) -> bool {
    let Ok(list) = backend::list_devices(wanted) else {
        return false;
    };
    if list.backend == BackendChoice::Null && !wanted.backend.is_null() {
        return false;
    }
    match wanted.output_device.as_deref() {
        Some(name) => find_device(&list.outputs, name).is_some(),
        None => !list.outputs.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(device: &str, input_device: &str) -> StreamInfo {
        StreamInfo {
            backend: BackendChoice::Null,
            device: device.into(),
            device_id: String::new(),
            sample_rate: 48_000,
            buffer_size: 0,
            input_device: input_device.into(),
            input_device_id: String::new(),
            input_channels: 0,
            warning: None,
        }
    }

    fn ports(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn without_the_audio_device_the_ports_are_closed_not_gone() {
        let mut watch = Watch::default();
        watch.ports(|| ports(&["keys"]));
        watch.device_lost(&info("card", "none"), BackendOptions::default(), ScheduleTime::ZERO);
        let closed = watch.ports(|| ports(&[]));
        assert!(closed.gone.is_empty(), "no port is told gone while the device is");
        watch.forget_gone();
        let again = watch.ports(|| ports(&[]));
        assert!(again.gone.is_empty(), "the comparison starts again once the device is back");
    }

    #[test]
    fn a_shorter_period_brings_the_next_try_nearer() {
        let mut watch = Watch::default();
        assert!(watch.device_lost(&info("card", "mic"), BackendOptions::default(), ScheduleTime::ZERO), "auto by default");
        assert_eq!(watch.gone_name(), Some("card / mic"));
        let later = ScheduleTime::ZERO + Duration::from_secs(1);
        assert!(!watch.retry_due(later), "the first try is a period of 3 s later");
        watch.set(None, Some(Duration::from_millis(1)), ScheduleTime::ZERO);
        assert!(watch.retry_due(later), "the period is at least 10 ms, and the try moves nearer");
        watch.set(Some(false), None, ScheduleTime::ZERO);
        assert!(!watch.retry_due(later), "without auto no try is due");
    }

    /// The user hears each reason that a try of the device that went failed
    /// once, not at each try, and again after the device is lost again.
    #[test]
    fn the_reason_of_a_failed_try_is_news_once() {
        let mut watch = Watch::default();
        assert!(!watch.is_news("busy"), "no device went: nothing to tell");
        watch.device_lost(&info("card", "mic"), BackendOptions::default(), ScheduleTime::ZERO);
        let told: Vec<bool> = ["busy", "busy", "gone", "busy"].into_iter().map(|why| watch.is_news(why)).collect();
        assert_eq!(told, [true, false, true, true], "each new reason is told");
        watch.device_lost(&info("card", "mic"), BackendOptions::default(), ScheduleTime::ZERO);
        assert!(watch.is_news("busy"), "a device lost again starts again");
    }
}
