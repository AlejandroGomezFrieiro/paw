use std::collections::BTreeMap;

use paw_scene::description::{Rows, ViewDescription, WaveScale};

use super::*;

/// A look whose glyphs are digits and letters, so that a line of text
/// shows each cell.
fn look() -> WaveLook {
    let glyphs = [("eighths", "12345678"), ("fade_flat", "="), ("slice", "v"), ("outside", "~"), ("zero", "_")];
    let glyphs: BTreeMap<String, String> = glyphs.into_iter().map(|(name, glyph)| (name.to_owned(), glyph.to_owned())).collect();
    let description = ViewDescription { rows: Rows::Wave, columns: Vec::new(), layers: Vec::new(), status: Vec::new(), glyphs, hues: Vec::new(), ascii: false, wave_scale: WaveScale::Linear, bands: Vec::new() };
    WaveLook::of(&description).expect("a look")
}

fn clip(low: f32, high: f32) -> Sound {
    Sound::Clip { low, high }
}

/// The glyphs of each row, and the cells in reverse as `r` in a second
/// text of each row.
fn text(cells: &[Vec<Cell<'_>>]) -> Vec<String> {
    cells.iter().map(|line| line.iter().map(|cell| if cell.flip { format!("[{}]", cell.glyph) } else { cell.glyph.to_owned() }).collect()).collect()
}

#[test]
fn a_two_sided_body_draws_each_half_about_the_line_of_zero() {
    let columns = [clip(0.0, 0.0), clip(-1.0, 1.0), clip(-0.5, 0.5), clip(-0.3, 0.3), Sound::Outside, Sound::Hidden { low: -0.5, high: 0.5 }];
    let look = look();
    let (cells, cut) = Body { columns: &columns, rows: 4, amp: 1.0, shape: WaveShape::Bipolar }.cells(&look);
    assert_eq!(text(&cells), [" 8    ", "_885~8", " 88[3] 8", " 8    "], "the rows of the body");
    assert!(!cut, "no peak is cut at a zoom of 1");
    assert_eq!(cells[1][5].ink, Ink::Hidden, "the sound outside the clip is hidden");
}

#[test]
fn a_zoom_of_the_amplitude_cuts_the_peaks_on_the_top_and_the_bottom_row() {
    let columns = [clip(-0.4, 0.5), clip(-0.1, 0.1)];
    let look = look();
    let (cells, cut) = Body { columns: &columns, rows: 4, amp: 4.0, shape: WaveShape::Bipolar }.cells(&look);
    assert!(cut, "a peak over full scale is cut");
    let inks: Vec<Ink> = cells.iter().map(|line| line[0].ink).collect();
    assert_eq!(inks, [Ink::Cut, Ink::Wave, Ink::Wave, Ink::Cut], "the ink of the first column");
    assert_eq!(text(&cells)[1..3], ["86".to_owned(), "8[2]".to_owned()], "the quiet column grows four times");
}

#[test]
fn the_level_shape_draws_decibels_from_the_bottom() {
    let half = 10f32.powf(-24.0 / 20.0);
    let columns = [clip(-1.0, 1.0), clip(-half, half), clip(0.0, 0.0)];
    let look = look();
    let (cells, _) = Body { columns: &columns, rows: 4, amp: 1.0, shape: WaveShape::Level }.cells(&look);
    assert_eq!(text(&cells), ["8  ", "8  ", "88 ", "88 "], "full scale fills the body and -24 dB half of it");
}

#[test]
fn the_band_of_fades_rises_over_the_fade_in_and_falls_over_the_fade_out() {
    let columns: Vec<Option<(f64, f64)>> = (0..8).map(|at| Some((f64::from(at) * 0.5, f64::from(at + 1) * 0.5))).chain([None]).collect();
    let look = look();
    let band = fade_cells(&columns, 4.0, 1.0, 2.0, &look);
    let line: String = band.iter().map(|cell| cell.glyph).collect();
    assert_eq!(line, "26==7531 ", "the fades of a clip of 4 beats, in over 1 and out over 2");
}

#[test]
fn a_cell_in_reverse_swaps_again_under_the_cursor_and_the_selection() {
    let wave = Cell { glyph: "3", ink: Ink::Wave, flip: false };
    let flipped = Cell { flip: true, ..wave };
    let rows = [(None, "AudioWave", "AudioWaveFlip"), (Some(Over::Cursor), "AudioCursor", "AudioCursorFlip"), (Some(Over::Edge), "AudioCursorEdge", "AudioCursorEdgeFlip"), (Some(Over::Visual), "AudioVisual", "AudioVisualFlip")];
    for (over, plain, flip) in rows {
        assert_eq!((group(wave, over), group(flipped, over)), (plain, flip), "the groups under {over:?}");
    }
}

#[test]
fn runs_join_the_cells_of_one_group() {
    let look = look();
    let line = slice_cells(6, &[SliceMark { x: 1, quiet: false }, SliceMark { x: 2, quiet: true }, SliceMark { x: 9, quiet: false }], &look);
    let got = runs(&line, |x| (x == 4).then_some(Over::Cursor));
    let want = [("Normal", 0, " "), ("AudioSlice", 1, "v"), ("AudioSliceQuiet", 2, "v"), ("Normal", 3, " "), ("AudioCursor", 4, " "), ("Normal", 5, " ")];
    let got: Vec<(&str, i32, &str)> = got.iter().map(|run| (run.group, run.x, run.text.as_str())).collect();
    assert_eq!(got, want, "the runs of a band of slices");
}
