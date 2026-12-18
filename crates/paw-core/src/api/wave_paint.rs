//! `paw.api`: the painter of the audio clip view
//! (`crate::painter::WaveBody`). A window of the view gives its layout, and
//! the kernel draws the band of fades, the band of slices and the body on
//! the grid and in the scene, so that a scene client gets the cells of the
//! terminal.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::grid::Rect;
use crate::model::{ClipContent, Id};
use crate::painter::{SliceMark, WaveBody, WaveLook, WaveOver, WaveRun, WaveShape, WaveSound, fade_cells, slice_cells, wave_runs};

use super::Shared;
use super::painter::PaintRect;
use super::typed::Data;

/// A stretch of columns, from the left edge of the time of the window.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[schemars(rename = "WaveColumns")]
pub(crate) struct Columns {
    x: i32,
    w: i32,
}

impl Columns {
    fn holds(self, x: i32) -> bool {
        x >= self.x && x < self.x + self.w
    }
}

/// A window of the audio clip view as the view lays it out: the clip, the
/// first column and the width of its time, the lines of its bands (none
/// when the window does not show one), the first line and the rows of its
/// body, and the cells that it may draw on. `left` is the beat of the clip
/// (0 is its start) at the left edge, and `zoom` the columns of a beat.
/// `amp` makes the wave taller, from 1 to 64. With `whole`, the body also
/// shows the sound of the file outside the clip, dim. The band of slices
/// marks the start of each slice of the clip at `sensitivity`
/// (`clip_slices`).
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "WavePaint")]
pub(crate) struct WavePaint {
    id: Id,
    x: i32,
    width: i32,
    #[serde(default)]
    fades: Option<i32>,
    #[serde(default)]
    slices: Option<i32>,
    body: i32,
    rows: i32,
    clip: PaintRect,
    left: f64,
    zoom: f64,
    #[serde(default)]
    amp: Amp,
    #[serde(default)]
    shape: WaveShape,
    #[serde(default)]
    whole: bool,
    #[serde(default)]
    sensitivity: Option<f64>,
    #[serde(default)]
    cursor: Option<Columns>,
    #[serde(default)]
    visual: Option<Columns>,
}

/// How many times taller the wave draws: 1 (its true height) to 64.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(transparent)]
pub(crate) struct Amp(f64);

impl Default for Amp {
    fn default() -> Self {
        Self(1.0)
    }
}

impl Amp {
    fn times(self) -> f64 {
        self.0.clamp(1.0, 64.0)
    }
}

/// What the painter gives the view: why it drew nothing, and whether the
/// zoom of the amplitude cut a peak in sight.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "WavePainted")]
pub(crate) struct WavePainted {
    #[serde(skip_serializing_if = "Option::is_none")]
    declined: Option<String>,
    cut: bool,
}

impl WavePainted {
    fn declined(reason: &str) -> Self {
        Self { declined: Some(reason.to_owned()), cut: false }
    }
}

/// The clip as the painter reads it: its length, its fades, and the
/// stretch of beats of the clip that each column shows.
struct Shown {
    length: f64,
    fade_in: f64,
    fade_out: f64,
    beats: Vec<(f64, f64)>,
}

impl Shown {
    /// The stretch of the clip that column `at` shows, or None outside it.
    fn in_clip(&self, at: usize) -> Option<(f64, f64)> {
        let (from, to) = self.beats[at];
        (to > 0.0 && from < self.length).then(|| (from.max(0.0), to.min(self.length)))
    }
}

/// The sound of each column: the peaks of the clip, and of its file
/// outside the clip with `hidden`.
fn sounds(shown: &Shown, peaks: &[[f32; 3]], hidden: Option<&[[f32; 3]]>) -> Vec<WaveSound> {
    (0..shown.beats.len())
        .map(|at| match (shown.in_clip(at), peaks.get(at), hidden.and_then(|hidden| hidden.get(at))) {
            (Some(_), Some(&[low, high, _]), _) => WaveSound::Clip { low, high },
            (None, _, Some(&[low, high, _])) if high - low > 1e-4 || high.abs() > 1e-4 => WaveSound::Hidden { low, high },
            _ => WaveSound::Outside,
        })
        .collect()
}

/// Draw `runs` on the line `y` from the column `x`, on the grid and in
/// the scene, cut to `clip`.
fn draw(sh: &Shared, runs: &[WaveRun], x: i32, y: i32, clip: Rect) {
    let highlights = sh.screen.highlights.borrow();
    let mut grid = sh.screen.grid.borrow_mut();
    let mut scenes = sh.scenes.borrow_mut();
    for run in runs {
        let style = highlights.get(run.group);
        scenes.text(clip, x + run.x, y, &run.text, style);
        grid.text(clip, x + run.x, y, &run.text, style);
    }
}

fn paint(sh: &Shared, paint: &WavePaint) -> WavePainted {
    let views = sh.views.borrow();
    let Some(look) = views.get("audioclip").and_then(|(description, _)| WaveLook::of(description).ok()) else {
        return WavePainted::declined("the view gives no glyphs");
    };
    drop(views);
    let width = paint.width.max(0);
    let count = crate::cast::count(width);
    if count == 0 || paint.zoom <= 0.0 {
        return WavePainted::declined("the window has no columns");
    }
    let mut session = sh.session.borrow_mut();
    let Some(clip) = session.doc.project.clip(paint.id) else {
        return WavePainted::declined("no such clip");
    };
    if !matches!(clip.content, ClipContent::Audio { .. }) {
        return WavePainted::declined("not an audio clip");
    }
    let beat = |x: i32| paint.left + f64::from(x) / paint.zoom;
    let shown = Shown { length: clip.length, fade_in: clip.fade_in, fade_out: clip.fade_out, beats: (0..width).map(|x| (beat(x), beat(x + 1))).collect() };
    let (left, right) = (beat(0), beat(width));
    let peaks = match session.clip_peaks(paint.id, count, Some(left), Some(right)) {
        Ok(peaks) => peaks,
        Err(error) => return WavePainted::declined(&error.to_string()),
    };
    let hidden = if paint.whole { session.hidden_peaks(paint.id, count, left, right).ok().flatten() } else { None };
    let sensitivity = paint.sensitivity.unwrap_or(paw_measure::DEFAULT_SENSITIVITY);
    let slices = if paint.slices.is_some() { session.clip_slices(paint.id, sensitivity).map(|s| s.slices).unwrap_or_default() } else { Vec::new() };
    drop(session);
    let mut starts = slices.iter().filter(|slice| slice.from >= left).peekable();
    let mut marks: Vec<SliceMark> = Vec::new();
    for x in 0..width {
        while let Some(slice) = starts.next_if(|slice| slice.from < beat(x + 1)) {
            marks.push(SliceMark { x, quiet: slice.quiet && marks.last().is_none_or(|mark| mark.x != x || mark.quiet) });
        }
    }
    let columns = sounds(&shown, &peaks, hidden.as_deref());
    let clip_area = Rect::from(paint.clip);
    if let Some(y) = paint.fades {
        let stretches: Vec<Option<(f64, f64)>> = (0..count).map(|at| shown.in_clip(at)).collect();
        let band = fade_cells(&stretches, shown.length, shown.fade_in, shown.fade_out, &look);
        draw(sh, &wave_runs(&band, |_| None), paint.x, y, clip_area);
    }
    if let Some(y) = paint.slices {
        let band = slice_cells(width, &marks, &look);
        draw(sh, &wave_runs(&band, |_| None), paint.x, y, clip_area);
    }
    let (cells, cut) = WaveBody { columns: &columns, rows: paint.rows, amp: paint.amp.times(), shape: paint.shape }.cells(&look);
    let over = |x: i32| match (paint.cursor, paint.visual) {
        (Some(cursor), _) if x == cursor.x => Some(WaveOver::Edge),
        (Some(cursor), _) if cursor.holds(x) => Some(WaveOver::Cursor),
        (_, Some(visual)) if visual.holds(x) => Some(WaveOver::Visual),
        _ => None,
    };
    for (y, line) in (paint.body..).zip(&cells) {
        draw(sh, &wave_runs(line, over), paint.x, y, clip_area);
    }
    WavePainted { declined: None, cut }
}

functions! {
    /// Draw the band of fades, the band of slices and the waveform of a
    /// window of the audio clip view from its layout, its description and
    /// the peaks of the clip, with the cursor block and the range of visual
    /// mode over the waveform. It writes the same cells to the screen and
    /// to the scene. Gives whether the zoom of the amplitude cut a peak, or
    /// why it drew nothing (`declined`).
    fn wave_paint(_, sh, window: Data<WavePaint>) -> WavePainted {
        Ok(paint(&sh, &window.0))
    }
}
