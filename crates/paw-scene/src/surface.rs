//! A surface: what a view draws itself when a description cannot give it
//! (the staff of a score, the pitch curves of a singer). It is a fragment
//! of a scene, with a box for each object that a cursor or a pointer can
//! reach. The kernel keeps the surface, and scrolls it, cuts it to the
//! window and draws the cursor and the selection over it. The code of the
//! view makes a surface again only when its data changes.

use serde::{Deserialize, Serialize};

use crate::{Node, Plane, Units};

/// The drawing of a surface and its boxes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Surface {
    /// The size in cell units.
    pub size: [f32; 2],
    /// The axes of the view when the surface uses its plane: then the
    /// rectangles of the nodes and the boxes are in the domain of the
    /// plane (beats along x, and pitch or rows along y).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane: Option<Plane>,
    /// The keys of the nodes at the top, in the order of drawing.
    #[serde(default)]
    pub root: Vec<String>,
    /// The nodes of the drawing, each with the keys of its kids.
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub boxes: Vec<SurfaceBox>,
}

/// An object of a surface that a cursor or a pointer can reach: a note
/// head, a measure, a handle of a curve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SurfaceBox {
    /// The id of the object, which the view knows it by.
    pub id: u64,
    /// The kind of the object: the motions over boxes go to the next box
    /// of a kind (`note`, `rest`, `measure`).
    pub kind: String,
    /// Where the box is, in the space of the surface.
    pub rect: Units,
    /// The beat of the object, for the motions to a beat and the playhead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beat: Option<f64>,
    /// The row of the object (a line of a staff, a pitch), for the motions
    /// up and down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<f64>,
}
