//! The words of what a render left out or played in another way: one
//! message for each device or part, at the end of the render.

use super::Work;

/// The seconds of `settle=` that a message advises for a busy plugin.
pub(super) const LONG_SETTLE: f64 = 30.0;

/// The words of the device `name` that was still busy when the `work` went
/// on. `in_vain` holds the longest wait in seconds that did not help: a
/// longer wait is then not advised.
pub(super) fn late(name: &str, work: Work, in_vain: Option<f64>) -> String {
    let render = format!("{name} was still busy when the render went on without it, so the file may miss some of its sound");
    match (work, in_vain) {
        (Work::Measure, _) => format!("{name} was still busy when the measurement went on"),
        (Work::Render, None) => format!("{render}: export again with settle={LONG_SETTLE} to wait longer for it"),
        (Work::Render, Some(seconds)) => format!("{render}: a wait of {seconds} s did not help, so listen to the file"),
    }
}

/// The words of a `part` that sounds different from the render before of
/// the same time. One of `devices` made the difference.
pub(super) fn unrepeated(part: &str, devices: &[String]) -> String {
    let cause = match devices {
        [device] => device.clone(),
        _ => format!("one of {}", devices.join(", ")),
    };
    format!(
        "{part} sounds different from the render before of the same time with no edit between them: {cause} plays at random, was not ready, or read a file that changed"
    )
}

/// The words of the device `name` that stopped in a render, for the reason
/// `why`.
pub(super) fn stopped(name: &str, why: &str) -> String {
    format!("{name} stopped during the render ({why}), so the file lacks it from there on: export again, and paw starts it again for the new file")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_plugin_of_several_made_a_part_sound_different() {
        let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        for (devices, cause) in [(names(&["Kit"]), ": Kit plays"), (names(&["Kit", "Room"]), ": one of Kit, Room plays")] {
            let words = unrepeated("Drums", &devices);
            assert!(words.contains(cause), "{words}");
        }
    }
}
