use std::path::Path;

use serde_json::json;

use super::*;

/// A file whose sound is a click at each whole second, and the reads of it.
#[derive(Default)]
struct Clicks {
    reads: Vec<usize>,
}

impl Media for Clicks {
    fn peaks(&mut self, _: &Path, offset: f64, seconds: f64, count: usize) -> Vec<[f32; 3]> {
        self.reads.push(count);
        let width = seconds / points(count);
        (0..count)
            .map(|i| {
                let from = offset + points(i) * width;
                let click = (from.ceil() - from) < width || from.fract() == 0.0;
                if click { [-1.0, 1.0, 0.5] } else { SILENT }
            })
            .collect()
    }
}

/// A take of a clip of four beats at beat 0 that plays its file from 0,
/// looped over `looped` when given, with a take from 0 in the same file.
fn reading(looped: Option<(f64, f64)>) -> Reading<'static> {
    Reading {
        time: serde_json::from_value(json!({ "kind": "audio", "start": 0.0, "offset": 0.0 })).expect("a clip time"),
        clip_offset: 0.0,
        length: 4.0,
        looped,
        file: Path::new("clicks.wav"),
        offset: 0.0,
        gain: 0.0,
    }
}

/// Half a second a beat up to beat 1, then a second a beat.
fn slower_after_beat_1(beats: f64, at: f64) -> f64 {
    let seconds_at = |beat: f64| if beat <= 1.0 { beat / 2.0 } else { 0.5 + (beat - 1.0) };
    seconds_at(at + beats) - seconds_at(at)
}

/// Half a second a beat.
fn at_120(beats: f64, _: f64) -> f64 {
    beats / 2.0
}

#[test]
fn a_take_under_a_tempo_change_reads_its_file_a_few_times_not_once_for_each_point() {
    let reading = reading(None);
    let mut clicks = Clicks::default();
    let peaks = TakeWave { reading: &reading, seconds: &slower_after_beat_1, media: &mut clicks }.peaks(200, (0.0, 4.0));
    assert_eq!(peaks.len(), 200, "a point each");
    assert!(clicks.reads.len() <= 12, "reads of the file: {}", clicks.reads.len());
    let loud: Vec<usize> = (0..200).filter(|&i| peaks[i][1] > 0.5).collect();
    assert_eq!(loud, [0, 75, 125, 175], "the clicks at 0 s, then at 1, 2 and 3 s from beat 1.5, after the tempo halves at beat 1");
}

#[test]
fn the_repeat_of_a_looped_take_has_the_resolution_of_the_window_that_is_drawn() {
    let reading = reading(Some((0.0, 2.0)));
    let mut clicks = Clicks::default();
    for span in [(0.0, 4.0), (0.0, 1.0)] {
        TakeWave { reading: &reading, seconds: &at_120, media: &mut clicks }.peaks(8, span);
    }
    assert_eq!(clicks.reads, [4, 16], "points of the repeat for the whole clip, then for one beat of it");
}

#[test]
fn each_point_of_a_looped_take_shows_the_place_of_the_repeat_that_plays_at_its_middle() {
    let reading = reading(Some((0.625, 2.0)));
    let mut clicks = Clicks::default();
    let peaks = TakeWave { reading: &reading, seconds: &at_120, media: &mut clicks }.peaks(8, (0.0, 4.0));
    let loud: Vec<usize> = (0..8).filter(|&i| peaks[i][1] > 0.5).collect();
    assert_eq!(loud, [3, 7], "the click of the repeat that starts 0.3125 s into the file, in the fourth quarter of each second");
}

fn clip_time(offset: f64) -> ClipTime {
    serde_json::from_value(json!({ "kind": "audio", "start": 0.0, "offset": offset })).expect("a clip time")
}

fn loud_points(reading: &Reading<'_>, n: usize, span: (f64, f64)) -> Vec<usize> {
    let mut clicks = Clicks::default();
    let peaks = TakeWave { reading, seconds: &at_120, media: &mut clicks }.peaks(n, span);
    assert_eq!(peaks.len(), n, "a point each");
    (0..n).filter(|&i| peaks[i][1] > 0.5).collect()
}

#[test]
fn the_clicks_of_a_take_land_in_the_points_of_their_beats() {
    let plain = || reading(None);
    let looped = |start| reading(Some((start, 2.0)));
    type Row = (&'static str, Reading<'static>, (f64, f64), &'static [usize]);
    let rows: Vec<Row> = vec![
        ("the whole clip", plain(), (0.0, 4.0), &[0, 4]),
        ("a window that starts before the clip", plain(), (-1.0, 3.0), &[2, 6]),
        ("a window that ends past the clip", plain(), (2.0, 6.0), &[0]),
        ("a clip offset that the take does not have", Reading { time: clip_time(0.25), clip_offset: 0.25, ..plain() }, (0.0, 4.0), &[0, 4]),
        ("a take that starts later in its file", Reading { offset: 0.5, ..plain() }, (0.0, 4.0), &[2, 6]),
        ("a take that starts before its file", Reading { offset: -0.5, ..plain() }, (0.0, 4.0), &[2, 6]),
        ("a loop that starts inside its file, in a point before the repeat starts", looped(0.5), (0.0, 4.0), &[0, 4]),
        ("a looped take in a window that starts before the clip", looped(0.0), (-2.0, 2.0), &[4]),
        ("a looped take in a window that ends past the clip", looped(0.0), (2.0, 6.0), &[0]),
    ];
    for (what, reading, span, want) in rows {
        assert_eq!(loud_points(&reading, 8, span), want, "{what}");
    }
}

#[test]
fn the_gain_of_a_take_is_in_decibels() {
    let reading = Reading { gain: 6.0, ..reading(None) };
    let mut clicks = Clicks::default();
    let peaks = TakeWave { reading: &reading, seconds: &at_120, media: &mut clicks }.peaks(8, (0.0, 4.0));
    assert!((peaks[0][1] - 1.995_262_3).abs() < 1e-6, "6 dB: {:?}", peaks[0]);
    assert!((peaks[0][0] + 1.995_262_3).abs() < 1e-6, "6 dB on the minimum: {:?}", peaks[0]);
}
