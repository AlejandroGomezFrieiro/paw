//! A model of a terminal that shows images by the kitty graphics protocol.
//! It reads the bytes that paw writes and keeps what such a terminal keeps:
//! the images by id, and their placements by image and placement id. A test
//! then compares what shows, and not the bytes.
//!
//! It is strict where a real terminal is silent: a placement of an image
//! that the terminal does not hold is a failure.

use std::collections::BTreeMap;

/// One placement as the screen shows it. `pixels` tells the image apart by
/// its size and the data that came for it, so two ids of the same pixels
/// show the same.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Shown {
    /// The cell of its top left corner, from 0.
    pub at: (u16, u16),
    /// How far into that cell, in pixels.
    pub offset: (u16, u16),
    /// The part of the image shown: x, y, width, height.
    pub src: [u32; 4],
    pub z: i32,
    pub pixels: String,
}

#[derive(Clone, Copy)]
struct Placement {
    at: (u16, u16),
    offset: (u16, u16),
    src: [u32; 4],
    z: i32,
}

/// What a terminal holds. Its cells are `cell` pixels in size.
pub struct Kitty {
    cell: (u16, u16),
    cursor: (u16, u16),
    images: BTreeMap<u32, String>,
    placements: BTreeMap<(u32, u32), Placement>,
    /// The image whose data comes in more chunks.
    receiving: Option<u32>,
    /// How many images came, since the start.
    pub transmitted: usize,
}

impl Kitty {
    pub fn new(cell: (u16, u16)) -> Self {
        Self { cell, cursor: (0, 0), images: BTreeMap::new(), placements: BTreeMap::new(), receiving: None, transmitted: 0 }
    }

    /// Read what a program wrote: the moves of the cursor and the graphics
    /// commands. Other bytes do not change the images.
    pub fn read(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let mut rest = text.as_ref();
        while let Some(at) = rest.find('\x1b') {
            rest = &rest[at + 1..];
            if let Some(command) = rest.strip_prefix("_G") {
                let end = command.find("\x1b\\").expect("a graphics command ends with ST");
                self.command(&command[..end]);
                rest = &command[end + 2..];
            } else if let Some(csi) = rest.strip_prefix('[') {
                let end = csi.find(|c: char| ('@'..='~').contains(&c)).expect("a CSI sequence ends");
                if csi[end..].starts_with('H') {
                    let (row, col) = csi[..end].split_once(';').unwrap_or(("1", "1"));
                    self.cursor = (number::<u16>(col) - 1, number::<u16>(row) - 1);
                }
                rest = &csi[end + 1..];
            }
        }
    }

    fn command(&mut self, command: &str) {
        let (keys, payload) = command.split_once(';').unwrap_or((command, ""));
        let keys: BTreeMap<&str, &str> = keys.split(',').filter_map(|pair| pair.split_once('=')).collect();
        let key = |name: &str| keys.get(name).map_or(0, |value| number::<u32>(value));
        let key16 = |name: &str| keys.get(name).map_or(0, |value| number::<u16>(value));
        match keys.get("a").copied() {
            Some("t") => {
                let id = key("i");
                self.transmitted += 1;
                self.images.insert(id, format!("{}x{} {payload}", key("s"), key("v")));
                self.receiving = (key("m") == 1).then_some(id);
            }
            None => {
                let id = self.receiving.expect("a chunk follows the start of an image");
                self.images.get_mut(&id).expect("the image of the chunk").push_str(payload);
                self.receiving = (key("m") == 1).then_some(id);
            }
            Some("p") => {
                let z = keys.get("z").map_or(0, |value| number::<i32>(value));
                let offset = (key16("X"), key16("Y"));
                let place = Placement { at: self.cursor, offset, src: [key("x"), key("y"), key("w"), key("h")], z };
                self.placements.insert((key("i"), key("p")), place);
            }
            Some("d") => match keys.get("d").copied() {
                Some("i") => {
                    self.placements.remove(&(key("i"), key("p")));
                }
                Some("I") => {
                    let id = key("i");
                    self.images.remove(&id);
                    self.placements.retain(|(image, _), _| *image != id);
                }
                Some("A") => {
                    self.images.clear();
                    self.placements.clear();
                }
                other => panic!("a delete of an unknown kind {other:?}"),
            },
            Some("q") => {}
            Some(other) => panic!("an unknown graphics action {other:?}"),
        }
    }

    /// Take away the placements over a cell that `written` names, as a
    /// terminal that drops an image from cells written over does (WezTerm).
    pub fn write_cells(&mut self, written: impl Fn(u16, u16) -> bool) {
        let (cw, ch) = (u32::from(self.cell.0), u32::from(self.cell.1));
        self.placements.retain(|_, place| {
            let cols = (u32::from(place.offset.0) + place.src[2]).div_ceil(cw);
            let rows = (u32::from(place.offset.1) + place.src[3]).div_ceil(ch);
            !(0..rows).any(|r| (0..cols).any(|c| written(place.at.0 + cell(c), place.at.1 + cell(r))))
        });
    }

    /// What shows, in order.
    pub fn shown(&self) -> Vec<Shown> {
        let mut shown: Vec<Shown> = self
            .placements
            .iter()
            .map(|((image, _), place)| Shown {
                at: place.at,
                offset: place.offset,
                src: place.src,
                z: place.z,
                pixels: self.images.get(image).unwrap_or_else(|| panic!("a placement of image {image}, which the terminal does not hold")).clone(),
            })
            .collect();
        shown.sort();
        shown
    }
}

fn cell(count: u32) -> u16 {
    u16::try_from(count).expect("a count of cells fits a terminal")
}

fn number<T: std::str::FromStr>(text: &str) -> T {
    text.parse().unwrap_or_else(|_| panic!("a number in a command: {text:?}"))
}
