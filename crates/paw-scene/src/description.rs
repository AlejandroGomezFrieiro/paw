//! The description of a view: what its rows show, in which columns, with
//! which layers over them and which components in its status line. Lua
//! gives it once (`paw.view.define`) and extensions add columns to it
//! (`paw.view.extend`). The kernel keeps the last value and its painter
//! draws from it. A description holds data only, no function.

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
}

/// A description of a view. Its columns show from left to right, and its
/// layers draw over the rows in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ViewDescription {
    /// The source of the rows, by name: `parts`.
    pub rows: String,
    #[serde(default)]
    pub columns: Vec<Column>,
    /// The layers that draw over the rows, first to last: `grid`, `clips`,
    /// `selection`, `cursor`, `playhead`, `marks`.
    #[serde(default)]
    pub layers: Vec<String>,
    /// The components of the status line of the view, from left to right.
    #[serde(default)]
    pub status: Vec<String>,
}

impl ViewDescription {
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
    pub content: Content,
    pub size: Size,
    pub align: Align,
}

impl Column {
    /// The name that an extension places a column by: its field, or the
    /// name of its widget.
    pub fn name(&self) -> &str {
        self.content.name()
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
}

impl Content {
    fn name(&self) -> &str {
        match self {
            Content::Field { field, .. } => field,
            Content::Stripe => "stripe",
            Content::Chips { .. } => "chips",
            Content::Timeline { .. } => "timeline",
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
}

/// A column as Lua writes it: a `field` or a `widget`, and the keys that
/// each takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ViewColumn {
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
    fn content(&mut self) -> Result<Content, ContractError> {
        let content = match (self.field.take(), self.widget) {
            (Some(_), Some(_)) => return Err(ContractError::FieldAndWidget),
            (None, None) => return Err(ContractError::NoContent),
            (Some(field), None) => Content::Field { field, format: self.format.take() },
            (None, Some(Widget::Stripe)) => Content::Stripe,
            (None, Some(Widget::Chips)) => Content::Chips { items: self.items.take().ok_or(ContractError::NoChips)? },
            (None, Some(Widget::Timeline)) => Content::Timeline { lane: self.lane.take().ok_or(ContractError::NoLane)? },
        };
        let unused = [
            ("format", self.format.is_some(), "a `field`"),
            ("items", self.items.is_some(), "the widget `chips`"),
            ("lane", self.lane.is_some(), "the widget `timeline`"),
        ];
        if let Some((key, _, owner)) = unused.into_iter().find(|(_, given, _)| *given) {
            return Err(ContractError::KeyNotUsed { column: content.name().to_string(), key, owner });
        }
        Ok(content)
    }

    fn column(mut self) -> Result<(Column, Option<String>, Option<String>), ContractError> {
        let content = self.content()?;
        let name = || content.name().to_string();
        let size = match (self.width, self.flex) {
            (Some(_), Some(_)) => return Err(ContractError::WidthAndFlex { column: name() }),
            (Some(0), None) | (None, Some(0)) => return Err(ContractError::ZeroSize { column: name() }),
            (Some(width), None) => Size::Width(width),
            (None, Some(flex)) => Size::Flex(flex),
            (None, None) => Size::Fit,
        };
        let column = Column { content, size, align: self.align.unwrap_or_default() };
        Ok((column, self.after, self.before))
    }
}

crate::wire_schema!(Column, ViewColumn);
crate::wire_schema!(ColumnInsert, ViewColumn);

impl TryFrom<ViewColumn> for Column {
    type Error = ContractError;

    fn try_from(spec: ViewColumn) -> Result<Self, ContractError> {
        let (column, after, before) = spec.column()?;
        let placed = [("after", after.is_some()), ("before", before.is_some())];
        match placed.into_iter().find(|(_, given)| *given) {
            Some((key, _)) => Err(ContractError::PlacedInDefine { column: column.name().to_string(), key }),
            None => Ok(column),
        }
    }
}

impl TryFrom<ViewColumn> for ColumnInsert {
    type Error = ContractError;

    fn try_from(spec: ViewColumn) -> Result<Self, ContractError> {
        let (column, after, before) = spec.column()?;
        let place = match (after, before) {
            (Some(_), Some(_)) => return Err(ContractError::AfterAndBefore { column: column.name().to_string() }),
            (Some(anchor), None) => Place::After(anchor),
            (None, Some(anchor)) => Place::Before(anchor),
            (None, None) => Place::End,
        };
        Ok(ColumnInsert { column, place })
    }
}

impl From<Column> for ViewColumn {
    fn from(column: Column) -> Self {
        let mut spec = ViewColumn { align: (column.align != Align::Left).then_some(column.align), ..ViewColumn::default() };
        match column.content {
            Content::Field { field, format } => (spec.field, spec.format) = (Some(field), format),
            Content::Stripe => spec.widget = Some(Widget::Stripe),
            Content::Chips { items } => (spec.widget, spec.items) = (Some(Widget::Chips), Some(items)),
            Content::Timeline { lane } => (spec.widget, spec.lane) = (Some(Widget::Timeline), Some(lane)),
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
