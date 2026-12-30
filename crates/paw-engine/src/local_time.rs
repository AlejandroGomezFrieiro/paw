//! A part's own time: where a subproject's part plays in the song, and
//! the transport that the devices on it see.

use paw_types::{TempoMap, tempo::EPS};

use crate::device::ProcessCtx;

/// Where a part's own time is in the song: from `from` up to `to` (song
/// beats), its beat 0 is the song's beat `zero`. A subproject's part has
/// one place for each block of the subproject.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub from: f64,
    pub to: f64,
    pub zero: f64,
}

/// How a part counts its time in one of its places.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaceMap {
    /// The song's tempo and meter: its beats are the song's, moved.
    Song,
    /// The song's tempo with this meter, in the part's own beats.
    Meter(TempoMap),
    /// This tempo and meter: its position is the beat of the map at its
    /// seconds from the place's beat 0, not a shift of the song's beat.
    Own(TempoMap),
}

/// A part's own time, which the devices on it see in their transport: a
/// subproject's bars, bar 1 at the start of the block that plays, with the
/// song's tempo there or its own. Made on the main thread; reading it on
/// the audio thread allocates nothing.
#[derive(Clone, Debug)]
pub struct LocalTime {
    /// By `from`.
    places: Box<[(Place, PlaceMap)]>,
}

impl LocalTime {
    /// A part's time from its places, in any order, each with its map.
    pub fn new(mut places: Vec<(Place, PlaceMap)>) -> Self {
        places.sort_by(|(a, _), (b, _)| a.from.total_cmp(&b.from));
        Self { places: places.into() }
    }

    /// The place that the song's beat is in: the last that starts at or
    /// before it, else the first.
    fn place_at(&self, beat: f64) -> Option<&(Place, PlaceMap)> {
        let after = self.places.partition_point(|(p, _)| p.from <= beat + EPS);
        self.places.get(after.saturating_sub(1))
    }

    /// What a device on the part sees of a block that the song sees as
    /// `song`, with the song's map `map`: the same tempo, and its position,
    /// seconds and bars counted from the place's beat 0.
    pub fn context(&self, song: &ProcessCtx, map: &TempoMap) -> ProcessCtx {
        let Some((place, counts)) = self.place_at(song.position) else {
            return *song;
        };
        let seconds = song.seconds - map.seconds(place.zero);
        let (position, tempo) = match counts {
            PlaceMap::Own(own) => {
                let position = own.beat(seconds);
                (position, own.tempo(position))
            }
            PlaceMap::Song | PlaceMap::Meter(_) => (song.position - place.zero, song.tempo),
        };
        let (sig_num, sig_den, bar, bar_start) = match counts {
            PlaceMap::Meter(own) | PlaceMap::Own(own) => {
                let (num, den) = own.signature(position);
                let bar = own.bar_of(position);
                (num, den, bar, own.bar_start(bar))
            }
            PlaceMap::Song => {
                let first = map.bar_of(place.zero);
                (song.sig_num, song.sig_den, song.bar - first, song.bar_start - place.zero)
            }
        };
        ProcessCtx {
            tempo,
            position,
            seconds,
            bar,
            bar_start,
            sig_num,
            sig_den,
            ..*song
        }
    }
}
