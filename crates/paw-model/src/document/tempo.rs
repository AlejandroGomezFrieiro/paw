//! Editing the tempo map: tempo and signature points along the song.

use anyhow::{Result, bail};
use paw_types::{SigPoint, TempoMap, TempoPoint, tempo::NEAR};

use super::Document;

fn check_bpm(bpm: f64) -> Result<()> {
    if !(1.0..=999.0).contains(&bpm) {
        bail!("a tempo is between 1 and 999 BPM, not {bpm}");
    }
    Ok(())
}

fn check_beat(beat: f64) -> Result<()> {
    if !beat.is_finite() || !(0.0..=1e9).contains(&beat) {
        bail!("a tempo or signature change goes at a beat from 0 up, not {beat}");
    }
    Ok(())
}

fn check_sig(num: u32, den: u32) -> Result<()> {
    if !(1..=64).contains(&num) || !(1..=64).contains(&den) {
        bail!("a time signature is from 1/1 to 64/64, not {num}/{den}");
    }
    Ok(())
}

/// A point of the tempo map, found by its beat.
trait Point {
    fn beat(&self) -> f64;
}

impl Point for TempoPoint {
    fn beat(&self) -> f64 {
        self.beat
    }
}

impl Point for SigPoint {
    fn beat(&self) -> f64 {
        self.beat
    }
}

/// The place of the point at `beat`, to [`NEAR`]: each verb of a point
/// finds it with the same tolerance, so a point that a set changes is the
/// point that a remove takes out.
fn point_at<P: Point>(points: &[P], beat: f64) -> Option<usize> {
    points.iter().position(|p| (p.beat() - beat).abs() < NEAR)
}

/// Take out the `what` point at `beat`. The one at the start stays.
fn remove_point<P: Point>(points: &mut Vec<P>, beat: f64, what: &str) -> Result<()> {
    let Some(i) = point_at(points, beat) else {
        bail!("there is no {what} change at beat {beat}");
    };
    if i == 0 {
        bail!("the {what} at the start stays: set it instead");
    }
    points.remove(i);
    Ok(())
}

impl Document {
    /// Replace every tempo and signature point at once. Audio clips keep
    /// to time as their timebase says.
    pub fn tempo_set_points(&mut self, tempos: Vec<TempoPoint>, sigs: Vec<SigPoint>) -> Result<()> {
        for p in &tempos {
            check_beat(p.beat)?;
            check_bpm(p.bpm)?;
        }
        for p in &sigs {
            check_beat(p.beat)?;
            check_sig(p.num, p.den)?;
        }
        if tempos.is_empty() || sigs.is_empty() {
            bail!("a tempo map needs at least one tempo and one signature");
        }
        // The same map again changes nothing, and makes no undo step.
        if tempos == self.project.tempo_points() && sigs == self.project.sig_points() {
            return Ok(());
        }
        self.edit(|p| {
            p.retime(TempoMap::new(&tempos, &sigs));
            Ok(())
        })
    }

    /// Set the tempo from `beat` on, adding a point there or changing the
    /// one that is there. `ramp` left out keeps what the point had, or holds.
    pub fn tempo_set(&mut self, beat: f64, bpm: f64, ramp: Option<bool>) -> Result<()> {
        check_beat(beat)?;
        check_bpm(bpm)?;
        let mut tempos = self.project.tempo_points();
        let sigs = self.project.sig_points();
        match point_at(&tempos, beat).map(|i| &mut tempos[i]) {
            Some(p) => {
                p.bpm = bpm;
                p.ramp = ramp.unwrap_or(p.ramp);
            }
            None => tempos.push(TempoPoint {
                beat,
                bpm,
                ramp: ramp.unwrap_or(false),
            }),
        }
        self.tempo_set_points(tempos, sigs)
    }

    /// Remove the tempo point at `beat`. The one at the start stays.
    pub fn tempo_remove(&mut self, beat: f64) -> Result<()> {
        let mut tempos = self.project.tempo_points();
        remove_point(&mut tempos, beat, "tempo")?;
        let sigs = self.project.sig_points();
        self.tempo_set_points(tempos, sigs)
    }

    /// Start a bar of `num`/`den` at `beat`, or change the signature that
    /// starts there.
    pub fn signature_set(&mut self, beat: f64, num: u32, den: u32) -> Result<()> {
        check_beat(beat)?;
        check_sig(num, den)?;
        let tempos = self.project.tempo_points();
        let mut sigs = self.project.sig_points();
        match point_at(&sigs, beat).map(|i| &mut sigs[i]) {
            Some(p) => (p.num, p.den) = (num, den),
            None => sigs.push(SigPoint { beat, num, den }),
        }
        self.tempo_set_points(tempos, sigs)
    }

    /// Remove the signature change at `beat`. The one at the start stays.
    pub fn signature_remove(&mut self, beat: f64) -> Result<()> {
        let mut sigs = self.project.sig_points();
        remove_point(&mut sigs, beat, "signature")?;
        let tempos = self.project.tempo_points();
        self.tempo_set_points(tempos, sigs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_that_a_set_changes_is_the_point_that_a_remove_takes_out() {
        let near = 4.0 + 5e-7;
        let mut doc = Document::default();
        doc.tempo_set(4.0, 100.0, None).unwrap();
        doc.tempo_set(near, 150.0, None).unwrap();
        let beats = |doc: &Document| doc.project.tempo_points().iter().map(|p| (p.beat, p.bpm)).collect::<Vec<_>>();
        assert_eq!(beats(&doc), [(0.0, 120.0), (4.0, 150.0)], "the set changes the point at 4");
        doc.tempo_remove(near).unwrap();
        assert_eq!(beats(&doc), [(0.0, 120.0)]);
    }
}
