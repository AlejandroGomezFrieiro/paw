//! The words of what a render left out or played in another way: one
//! message for each device or part, at the end of the render.

/// The seconds of `settle=` that a message advises for a busy plugin.
pub(super) const LONG_SETTLE: f64 = 30.0;

/// What a render makes: it tells what the user does to make it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Makes {
    /// A file that the user asked for.
    File,
    /// The file of a freeze. The bake cache keeps it: a freeze of the same
    /// part gives the same file again.
    Freeze,
    /// The sound of a glued clip.
    Glue,
}

impl Makes {
    fn sound(self) -> &'static str {
        match self {
            Self::File => "the file",
            Self::Freeze => "the frozen sound",
            Self::Glue => "the glued clip",
        }
    }
}

/// The words of a device `name` that was still busy when a measurement
/// went on.
pub(super) fn late_measured(name: &str) -> String {
    format!("{name} was still busy when the measurement went on")
}

/// The words of the device `name` that was still busy when the render that
/// `makes` something went on. `in_vain` holds the longest wait in seconds
/// that did not help: a longer wait is then not advised.
pub(super) fn late(name: &str, makes: Makes, in_vain: Option<f64>) -> String {
    let advice = match (makes, in_vain) {
        (Makes::File, None) => format!("export again with settle={LONG_SETTLE} to wait longer for it"),
        (Makes::File, Some(seconds)) => format!("a wait of {seconds} s did not help, so listen to the file"),
        (Makes::Freeze, _) => "listen to it, and :unfreeze plays the devices again".to_owned(),
        (Makes::Glue, _) => "listen to it, and u brings the clips back to glue them again".to_owned(),
    };
    format!("{name} was still busy when the render went on without it, so {} may miss some of its sound: {advice}", makes.sound())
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

/// The words of the device `name` that stopped in a render that `makes`
/// something, for the reason `why`.
pub(super) fn stopped(name: &str, why: &str, makes: Makes) -> String {
    let advice = match makes {
        Makes::File => "export again, and paw starts it again for the new file",
        Makes::Freeze => ":unfreeze plays the devices again",
        Makes::Glue => "u brings the clips back, and paw starts it again when you glue them",
    };
    format!("{name} stopped during the render ({why}), so {} lacks it from there on: {advice}", makes.sound())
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

    #[test]
    fn the_advice_for_a_plugin_that_a_render_missed_is_what_makes_its_sound_again() {
        for (makes, sound, advice) in [
            (Makes::File, "the file", "export again"),
            (Makes::Freeze, "the frozen sound", ":unfreeze plays"),
            (Makes::Glue, "the glued clip", "u brings the clips back"),
        ] {
            for words in [late("Kit on Drums", makes, None), stopped("Kit on Drums", "it crashed", makes)] {
                assert!(words.contains(sound) && words.contains(advice), "{makes:?}: {words}");
            }
        }
    }
}
