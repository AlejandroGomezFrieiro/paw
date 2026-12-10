//! The actions over the boxes of a surface (`crate::surfaces`) that the
//! kernel runs for a key with no call into Lua: the motions of the cursor
//! (`box.*`), the scroll (`surface.scroll`), the `info` of a box and the
//! clear of the selection and the hover. No action edits.

use paw_scene::surface::{Motion, Only};

/// An action over the boxes of a surface, by the line of its command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BoxAction {
    /// A motion of the cursor to another stop.
    Motion(Motion),
    /// `surface.scroll`: `by=N` rows, `across=N` columns and `page=F`
    /// pages down. The cursor stays on its box.
    Scroll { rows: f64, columns: f64, pages: f64 },
    /// `box.info`: the `info` of the box of the cursor as a message.
    Info,
    /// `surface.clear`: no selection and no hover.
    Clear,
}

/// The value of the argument `name=` of the words `words`.
fn arg<'a>(words: &[&'a str], name: &str) -> Option<&'a str> {
    words.iter().find_map(|word| word.strip_prefix(name)?.strip_prefix('='))
}

/// A finite number of the argument `name=`, or 0 with none.
fn number(words: &[&str], name: &str) -> Option<f64> {
    arg(words, name).map_or(Some(0.0), |text| text.parse::<f64>().ok().filter(|n| n.is_finite()))
}

impl BoxAction {
    /// The action of the command line `line`, if the kernel has it. Each
    /// motion takes `kind=`, and `box.follow`, `box.back` and the path
    /// motions take `link=` and `before=`.
    pub(crate) fn named(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        let words: Vec<&str> = words.collect();
        let known = |allowed: &[&str]| words.iter().all(|word| allowed.iter().any(|name| word.split_once('=').is_some_and(|(key, _)| key == *name)));
        let motion = |motion: Motion, links: bool| {
            let allowed: &[&str] = if links { &["kind", "link", "before"] } else { &["kind"] };
            known(allowed).then_some(Self::Motion(motion))
        };
        match name {
            "box.next" => motion(Motion::Next, false),
            "box.prev" => motion(Motion::Prev, false),
            "box.down" => motion(Motion::Down, false),
            "box.up" => motion(Motion::Up, false),
            "box.right" => motion(Motion::Right, false),
            "box.left" => motion(Motion::Left, false),
            "box.first" => motion(Motion::First, false),
            "box.last" => motion(Motion::Last, false),
            "box.line_start" => motion(Motion::LineStart, false),
            "box.line_end" => motion(Motion::LineEnd, false),
            "box.follow" => motion(Motion::Follow, true),
            "box.back" => motion(Motion::Back, true),
            "box.path_start" => motion(Motion::PathStart, true),
            "box.path_end" => motion(Motion::PathEnd, true),
            "box.at" => {
                let beat = arg(&words, "beat")?.parse::<f64>().ok().filter(|beat| beat.is_finite())?;
                known(&["beat", "kind"]).then_some(Self::Motion(Motion::At(beat)))
            }
            "box.info" if words.is_empty() => Some(Self::Info),
            "surface.clear" if words.is_empty() => Some(Self::Clear),
            "surface.scroll" if known(&["by", "across", "page"]) && !words.is_empty() => {
                Some(Self::Scroll { rows: number(&words, "by")?, columns: number(&words, "across")?, pages: number(&words, "page")? })
            }
            _ => None,
        }
    }
}

/// The boxes and the links that the motion of the command line `line`
/// takes (`kind=`, `link=`, `before=`).
pub(crate) fn only(line: &str) -> Only<'_> {
    let words: Vec<&str> = line.split_whitespace().skip(1).collect();
    Only { kind: arg(&words, "kind"), link: arg(&words, "link"), before: arg(&words, "before") }
}
