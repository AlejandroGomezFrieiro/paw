//! The description of a view: what its rows show, in which columns, with
//! which layers over them and which components in its status line. Lua
//! gives it once (`paw.view.define`) and extensions add columns to it
//! (`paw.view.extend`). The kernel keeps the last value and its painter
//! draws from it. A description holds data only, no function.

use std::collections::BTreeMap;
use std::iter::Peekable;
use std::str::Chars;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a description, an extension or a mark is not correct. The text is
/// the message that the user sees.
#[derive(Clone, Debug, PartialEq, Error)]
pub enum ContractError {
    #[error("a column has `field` and `widget`: give one of them")]
    FieldAndWidget,
    #[error("a column has no `field` and no `widget`: give one of them")]
    NoContent,
    #[error("the column `{column}` has `{key}`, which only a column of {owner} takes")]
    KeyNotUsed { column: String, key: &'static str, owner: &'static str },
    #[error("the widget `chips` needs `items`, the names of its chips")]
    NoChips,
    #[error("the widget `timeline` needs `lane`, the name of what it shows")]
    NoLane,
    #[error("the column `{column}` has `width` and `flex`: give one of them")]
    WidthAndFlex { column: String },
    #[error("the column `{column}` has a width or a flex of 0")]
    ZeroSize { column: String },
    #[error("the column `{column}` has `after` and `before`: give one of them")]
    AfterAndBefore { column: String },
    #[error("the column `{column}` has `{key}`: only `paw.view.extend` places a column")]
    PlacedInDefine { column: String, key: &'static str },
    #[error("the view has two columns `{column}`")]
    DuplicateColumn { column: String },
    #[error("the view has the layer `{layer}` two times")]
    DuplicateLayer { layer: String },
    #[error("the view has no column `{column}` to place a column next to")]
    NoAnchor { column: String },
    #[error("a mark has {count} of `part`, `clip` and `from`: give one of them")]
    MarkTargets { count: usize },
    #[error("a mark has `to` and no `from`")]
    ToWithoutFrom,
    #[error("a mark ends at beat {to}, before its start at beat {from}")]
    EndBeforeStart { from: f64, to: f64 },
    #[error("a mark has a beat that is not a number: {beat}")]
    NotFinite { beat: f64 },
    #[error("the column `{column}` has the format `{format}`: give a format of one number, such as `%.1f` or `%3d`")]
    BadFormat { column: String, format: String },
}

/// A description of a view. Its columns show from left to right, and its
/// layers draw over the rows in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ViewDescription {
    pub rows: Rows,
    #[serde(default)]
    pub columns: Vec<Column>,
    /// The layers that draw over the rows, first to last: `grid`, `clips`,
    /// `selection`, `cursor`, `playhead`, `marks`. The layer `marks` is
    /// where the layers of `paw.view.set_marks` draw, in the order of
    /// their priority: a view without it takes no marks.
    #[serde(default)]
    pub layers: Vec<String>,
    /// The components of the status line of the view, from left to right.
    #[serde(default)]
    pub status: Vec<String>,
    /// The glyphs that the painter draws the rows with, by name, as the
    /// glyph set of `paw.opt.ascii` gives them: the glyphs of a head
    /// (`stripe`, `stripe_sel`, `meter_off`, `chain`, `out`, `send`,
    /// `ellipsis`), of the ground of a row (`bar`, `beat`, `scope_end`) and
    /// of a clip (`clip_start`, `step`, `tick`, `muted`, `link`, `full`,
    /// `upper`, `lower`, `peak`, and `eighths`: the eight blocks from the
    /// lowest, one after the other).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub glyphs: BTreeMap<String, String>,
    /// The colors (`#rrggbb`) that the rows with no color of their own
    /// take in turn, by the place of the row in the part list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hues: Vec<String>,
    /// The glyphs are the ASCII set of `paw.opt.ascii`: a waveform then
    /// draws with no half blocks and no cells in reverse.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ascii: bool,
    /// The scale of the height of a waveform (`paw.opt.wave_scale`).
    #[serde(default, skip_serializing_if = "WaveScale::is_linear")]
    pub wave_scale: WaveScale,
    /// The rows over and under the rows of a view of pitches, by name:
    /// `ruler`, `velocity`, a controller, `takes`, `legend`. A window shows
    /// those that its clip and its state ask for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<String>,
}

/// How tall a waveform draws a sample: `linear` in its size, `db` in
/// decibels from -48, so that quiet sound shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum WaveScale {
    #[default]
    Linear,
    Db,
}

impl WaveScale {
    fn is_linear(&self) -> bool {
        *self == WaveScale::Linear
    }
}

/// What the rows of a view are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema), schemars(rename = "ViewRows"))]
#[serde(rename_all = "lowercase")]
pub enum Rows {
    /// A row for each part of the project.
    Parts,
    /// A row for each pitch, from the highest down, with the folds of the
    /// window (the piano roll).
    Pitches,
    /// The sound of one audio clip along time, in bands over a two-sided
    /// waveform (the audio clip view).
    Wave,
}

impl ViewDescription {
    /// Whether the view has the layer `name`.
    pub fn has_layer(&self, name: &str) -> bool {
        self.layers.iter().any(|layer| layer == name)
    }


    /// Refuse two columns with one name and a layer named two times.
    ///
    /// # Errors
    ///
    /// The first duplicate column or layer.
    pub fn check(&self) -> Result<(), ContractError> {
        for (i, column) in self.columns.iter().enumerate() {
            let name = column.name();
            if self.columns[..i].iter().any(|before| before.name() == name) {
                return Err(ContractError::DuplicateColumn { column: name.to_string() });
            }
        }
        for (i, layer) in self.layers.iter().enumerate() {
            if self.layers[..i].contains(layer) {
                return Err(ContractError::DuplicateLayer { layer: layer.clone() });
            }
        }
        Ok(())
    }

    /// Add the columns of an extension at their places. The description
    /// does not change when an insert fails.
    ///
    /// # Errors
    ///
    /// A column that names no column of the view as its anchor, or a column
    /// with the name of a column that the view has.
    pub fn extend(&mut self, extension: &ViewExtension) -> Result<(), ContractError> {
        let mut columns = self.columns.clone();
        for insert in &extension.columns {
            let name = insert.column.name();
            if columns.iter().any(|column| column.name() == name) {
                return Err(ContractError::DuplicateColumn { column: name.to_string() });
            }
            let at = match &insert.place {
                Place::End => columns.len(),
                Place::After(anchor) => position(&columns, anchor)? + 1,
                Place::Before(anchor) => position(&columns, anchor)?,
            };
            columns.insert(at, insert.column.clone());
        }
        self.columns = columns;
        Ok(())
    }
}

fn position(columns: &[Column], anchor: &str) -> Result<usize, ContractError> {
    columns
        .iter()
        .position(|column| column.name() == anchor)
        .ok_or_else(|| ContractError::NoAnchor { column: anchor.to_string() })
}

/// What `paw.view.extend` adds to a view.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ViewExtension {
    /// Each column with its place: `after` or `before` a column of the
    /// view, else at the end.
    #[serde(default)]
    pub columns: Vec<ColumnInsert>,
}

/// One column of a view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ViewColumn", into = "ViewColumn")]
pub struct Column {
    /// The name of the column, when it is not the name of its content.
    pub name: Option<String>,
    pub content: Content,
    pub size: Size,
    pub align: Align,
}

impl Column {
    /// The name that an extension places a column by: its own name, else
    /// its field or the name of its widget.
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or_else(|| self.content.name())
    }
}

/// A column of an extension and its place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ViewColumn", into = "ViewColumn")]
pub struct ColumnInsert {
    pub column: Column,
    pub place: Place,
}

/// Where an extension puts a column: next to a column of the view, by its
/// name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    End,
    After(String),
    Before(String),
}

/// What a column shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// The value of a field of the row as text, with a format of
    /// `string.format` for a number.
    Field { field: String, format: Option<String> },
    /// The color of the row.
    Stripe,
    /// One sign for each named state of the row that is on.
    Chips { items: Vec<String> },
    /// Time from left to right, with what the lane holds.
    Timeline { lane: String },
    /// The keys of a keyboard on its side, one for each row of pitch.
    Keys,
    /// The strip of the head of the row, as a column of the mixer.
    Strip,
    /// The level meters of the head of the row.
    Meter,
}

impl Content {
    fn name(&self) -> &str {
        match self {
            Content::Field { field, .. } => field,
            Content::Stripe => "stripe",
            Content::Chips { .. } => "chips",
            Content::Timeline { .. } => "timeline",
            Content::Keys => "keys",
            Content::Strip => "strip",
            Content::Meter => "meter",
        }
    }
}

/// How wide a column is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    /// As wide as its widest value.
    #[default]
    Fit,
    /// A number of cells.
    Width(u16),
    /// A share of the cells that the other columns leave.
    Flex(u16),
}

/// Where a value sits in its column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema), schemars(rename = "ColumnAlign"))]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// A widget of a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema), schemars(rename = "ColumnWidget"))]
#[serde(rename_all = "lowercase")]
pub enum Widget {
    /// The color of the row.
    Stripe,
    /// One sign for each state in `items` that is on.
    Chips,
    /// Time from left to right, with what `lane` holds.
    Timeline,
    /// The keys of a keyboard on its side, one for each row of pitch.
    Keys,
    /// The strip of the head of the row in a column of the mixer: its
    /// name, its devices and sends, the fader, the pan and the switches.
    Strip,
    /// The level meters of the head of the row and the loudest level of
    /// late, beside its fader.
    Meter,
}

/// A column as Lua writes it: a `field` or a `widget`, and the keys that
/// each takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ViewColumn {
    /// The name of the column for `after` and `before`: its field or its
    /// widget when not given. Two columns of one widget need names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The field of the row that the column shows as text: `name`,
    /// `volume`, `meta.lyrics`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// The widget that the column shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget: Option<Widget>,
    /// The format of a number of a `field`: `%.1f`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// The states of the widget `chips`: `mute`, `solo`, `armed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<String>>,
    /// What the widget `timeline` shows: `clips`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<String>,
    /// The width in cells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u16>,
    /// A share of the cells that the other columns leave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    /// In `paw.view.extend`: the column to put this column after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// In `paw.view.extend`: the column to put this column before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

impl ViewColumn {
    /// The content of the column: its `field` or `widget` and the keys of
    /// that kind, which it takes out of the wire form.
    fn take_content(&mut self) -> Result<Content, ContractError> {
        let content = match (self.field.take(), self.widget) {
            (Some(_), Some(_)) => return Err(ContractError::FieldAndWidget),
            (None, None) => return Err(ContractError::NoContent),
            (Some(field), None) => {
                let format = self.format.take();
                if let Some(format) = format.as_deref().filter(|format| !is_number_format(format)) {
                    let column = self.name.clone().unwrap_or_else(|| field.clone());
                    return Err(ContractError::BadFormat { column, format: format.to_string() });
                }
                Content::Field { field, format }
            }
            (None, Some(Widget::Stripe)) => Content::Stripe,
            (None, Some(Widget::Chips)) => Content::Chips { items: self.items.take().ok_or(ContractError::NoChips)? },
            (None, Some(Widget::Timeline)) => Content::Timeline { lane: self.lane.take().ok_or(ContractError::NoLane)? },
            (None, Some(Widget::Keys)) => Content::Keys,
            (None, Some(Widget::Strip)) => Content::Strip,
            (None, Some(Widget::Meter)) => Content::Meter,
        };
        let unused = [
            ("format", self.format.is_some(), "a `field`"),
            ("items", self.items.is_some(), "the widget `chips`"),
            ("lane", self.lane.is_some(), "the widget `timeline`"),
        ];
        if let Some((key, _, owner)) = unused.into_iter().find(|(_, given, _)| *given) {
            let column = self.name.clone().unwrap_or_else(|| content.name().to_string());
            return Err(ContractError::KeyNotUsed { column, key, owner });
        }
        Ok(content)
    }

    fn into_insert(mut self) -> Result<ColumnInsert, ContractError> {
        let content = self.take_content()?;
        let column_name = self.name.take();
        let name = || column_name.clone().unwrap_or_else(|| content.name().to_string());
        let size = match (self.width, self.flex) {
            (Some(_), Some(_)) => return Err(ContractError::WidthAndFlex { column: name() }),
            (Some(0), None) | (None, Some(0)) => return Err(ContractError::ZeroSize { column: name() }),
            (Some(width), None) => Size::Width(width),
            (None, Some(flex)) => Size::Flex(flex),
            (None, None) => Size::Fit,
        };
        let place = match (self.after, self.before) {
            (Some(_), Some(_)) => return Err(ContractError::AfterAndBefore { column: name() }),
            (Some(anchor), None) => Place::After(anchor),
            (None, Some(anchor)) => Place::Before(anchor),
            (None, None) => Place::End,
        };
        let column = Column { name: column_name, content, size, align: self.align.unwrap_or_default() };
        Ok(ColumnInsert { column, place })
    }
}

/// Whether `format` is a format of `string.format` for one number: one
/// `%d`, `%i`, `%o`, `%u`, `%x`, `%X`, `%e`, `%E`, `%f`, `%g` or `%G`
/// with flags, a width and a precision of at most two digits, and `%%`.
fn is_number_format(format: &str) -> bool {
    let mut chars = format.chars().peekable();
    let mut numbers = 0;
    while let Some(c) = chars.next() {
        if c != '%' || chars.next_if_eq(&'%').is_some() {
            continue;
        }
        while chars.next_if(|c| "-+ #0".contains(*c)).is_some() {}
        if !short_number(&mut chars) || (chars.next_if_eq(&'.').is_some() && !short_number(&mut chars)) {
            return false;
        }
        match chars.next() {
            Some('d' | 'i' | 'o' | 'u' | 'x' | 'X' | 'e' | 'E' | 'f' | 'g' | 'G') => numbers += 1,
            _ => return false,
        }
    }
    numbers == 1
}

/// Take the digits at the start of `chars`, and whether they are at most
/// two, as `string.format` takes in a width or a precision.
fn short_number(chars: &mut Peekable<Chars>) -> bool {
    (0..3).take_while(|_| chars.next_if(char::is_ascii_digit).is_some()).count() <= 2
}

crate::wire_schema!(Column, ViewColumn);
crate::wire_schema!(ColumnInsert, ViewColumn);

impl TryFrom<ViewColumn> for Column {
    type Error = ContractError;

    fn try_from(spec: ViewColumn) -> Result<Self, ContractError> {
        let ColumnInsert { column, place } = spec.into_insert()?;
        let key = match place {
            Place::End => return Ok(column),
            Place::After(_) => "after",
            Place::Before(_) => "before",
        };
        Err(ContractError::PlacedInDefine { column: column.name().to_string(), key })
    }
}

impl TryFrom<ViewColumn> for ColumnInsert {
    type Error = ContractError;

    fn try_from(spec: ViewColumn) -> Result<Self, ContractError> {
        spec.into_insert()
    }
}

impl From<Column> for ViewColumn {
    fn from(column: Column) -> Self {
        let mut spec = ViewColumn { name: column.name, align: (column.align != Align::Left).then_some(column.align), ..ViewColumn::default() };
        match column.content {
            Content::Field { field, format } => (spec.field, spec.format) = (Some(field), format),
            Content::Stripe => spec.widget = Some(Widget::Stripe),
            Content::Chips { items } => (spec.widget, spec.items) = (Some(Widget::Chips), Some(items)),
            Content::Timeline { lane } => (spec.widget, spec.lane) = (Some(Widget::Timeline), Some(lane)),
            Content::Keys => spec.widget = Some(Widget::Keys),
            Content::Strip => spec.widget = Some(Widget::Strip),
            Content::Meter => spec.widget = Some(Widget::Meter),
        }
        match column.size {
            Size::Fit => {}
            Size::Width(width) => spec.width = Some(width),
            Size::Flex(flex) => spec.flex = Some(flex),
        }
        spec
    }
}

impl From<ColumnInsert> for ViewColumn {
    fn from(insert: ColumnInsert) -> Self {
        let mut spec = ViewColumn::from(insert.column);
        match insert.place {
            Place::End => {}
            Place::After(anchor) => spec.after = Some(anchor),
            Place::Before(anchor) => spec.before = Some(anchor),
        }
        spec
    }
}
