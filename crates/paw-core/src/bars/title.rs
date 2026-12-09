//! The title bar of one row along the top of a docked window
//! (`paw.ui.titlebar`): the mark, a label, the name, the context, and the
//! state at the right end. The kernel owns where each piece goes: Lua
//! draws a title bar through `paw.api.ui_titlebar`, and the kernel draws
//! the title bar of the mixer itself on a move of the cursor.

use paw_scene::cells::{Rect, Style, fit, text_width};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::mixer::Surface;

/// What a title bar shows, as `paw.ui.titlebar` takes it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "TitleBar")]
pub(crate) struct TitleBar {
    /// The name of the window.
    #[serde(default)]
    pub name: Option<String>,
    /// A label before the name: its text and its highlight group.
    #[serde(default)]
    pub pill: Option<(String, String)>,
    /// The words after the name.
    #[serde(default)]
    pub context: Option<String>,
    /// The state at the right end.
    #[serde(default)]
    pub right: String,
    /// The columns kept free at the right end for the view's own items.
    #[serde(default)]
    pub reserve: i32,
    /// The window has the keys: the bar is in the colors of the focus.
    #[serde(default)]
    pub focused: bool,
    /// The glyph of the mark at the left end, and the glyph of a cut text.
    pub mark: String,
    pub ellipsis: String,
}

/// What a title bar draws: the group of its row, and its texts.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "TitleLayout")]
pub(crate) struct TitleLayout {
    pub plain: String,
    pub pieces: Vec<Piece>,
}

/// A text of the bar: its column, its text and its highlight group.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(rename = "TitlePiece")]
pub(crate) struct Piece {
    pub x: i32,
    pub text: String,
    pub group: String,
}

/// Where the pieces of a bar `width` columns wide go, in the order they
/// are written, after the bar is filled with spaces in the first group
/// that [`TitleBar::plain`] gives.
pub(crate) fn layout(bar: &TitleBar, width: i32) -> Vec<Piece> {
    let focused = bar.focused;
    let piece = |x: i32, text: String, group: &str| Piece { x, text, group: group.to_owned() };
    let mut pieces = vec![piece(0, bar.mark.clone(), if focused { "TitleBarMarkFocus" } else { "TitleBarMark" })];
    let mut x = 2;
    let right_w = text_width(&bar.right) + bar.reserve;
    let beside_right = if right_w > 0 { right_w + 2 } else { 0 };
    if let Some((text, group)) = &bar.pill {
        let text = format!(" {text} ");
        let w = text_width(&text);
        pieces.push(piece(x, text, group));
        x += w + 1;
    }
    if let Some(name) = &bar.name {
        let room = (width - x - beside_right).max(1);
        let name = if text_width(name) > room { fit(name, room, &bar.ellipsis) } else { name.clone() };
        let w = text_width(&name);
        pieces.push(piece(x, name, if focused { "TitleBarNameFocus" } else { "TitleBarName" }));
        x += w;
    }
    if let Some(context) = bar.context.as_deref().filter(|context| !context.is_empty()) {
        let room = width - x - 2 - beside_right;
        if room >= 4 {
            let text = if text_width(context) > room { fit(context, room, &bar.ellipsis) } else { context.to_owned() };
            let w = text_width(&text);
            pieces.push(piece(x + 2, text, bar.plain()));
            x += 2 + w;
        }
    }
    if !bar.right.is_empty() && width - right_w - 1 > x {
        pieces.push(piece(width - right_w - 1, bar.right.clone(), if focused { "TitleBarFocus" } else { "TitleBarFaint" }));
    }
    pieces
}

impl TitleBar {
    /// The group of the bar and of its context.
    pub(crate) fn plain(&self) -> &'static str {
        if self.focused { "TitleBarFocus" } else { "TitleBar" }
    }
}

/// Draw `bar` on the first row of the area `x, y`, `width` wide, of the
/// grid, inside `clip`, with the style of each highlight group.
pub(crate) fn draw<S: Surface>(surface: &mut S, styles: &dyn Fn(&str) -> Style, at: (i32, i32), width: i32, clip: Rect, bar: &TitleBar) {
    let (x, y) = at;
    let row = Rect { x, y, w: width.max(0), h: 1 };
    surface.fill(clip, row, Some(' '), styles(bar.plain()));
    for piece in layout(bar, width) {
        surface.text(clip, x + piece.x, y, &piece.text, styles(&piece.group));
    }
}

#[cfg(test)]
mod tests {
    use super::{Piece, TitleBar, layout};

    fn bar(name: &str, context: &str, right: &str, focused: bool) -> TitleBar {
        TitleBar {
            name: Some(name.to_owned()),
            context: (!context.is_empty()).then(|| context.to_owned()),
            right: right.to_owned(),
            focused,
            mark: "▌".to_owned(),
            ellipsis: "…".to_owned(),
            ..TitleBar::default()
        }
    }

    /// The pieces as `x:text:group` with the mark left out.
    fn shown(bar: &TitleBar, width: i32) -> Vec<String> {
        layout(bar, width).iter().skip(1).map(|Piece { x, text, group }| format!("{x}:{text}:{group}")).collect()
    }

    #[test]
    fn the_pieces_of_a_title_bar_go_where_the_runtime_put_them() {
        let pill = TitleBar { pill: Some(("Clip".to_owned(), "Plate".to_owned())), ..bar("Roll", "", "", false) };
        let reserved = TitleBar { reserve: 6, ..bar("Mixer", "3 strips", "", true) };
        let cases: [(&str, TitleBar, i32, &[&str]); 7] = [
            ("all fit", bar("Mixer", "3 strips", "Bass volume -6.0", true), 60, &["2:Mixer:TitleBarNameFocus", "9:3 strips:TitleBarFocus", "43:Bass volume -6.0:TitleBarFocus"]),
            ("no focus", bar("Mixer", "3 strips", "pan +0.00", false), 40, &["2:Mixer:TitleBarName", "9:3 strips:TitleBar", "30:pan +0.00:TitleBarFaint"]),
            ("the context has no room under four cells", bar("Mixer", "3 strips", "Bass volume -6.0", true), 30, &["2:Mixer:TitleBarNameFocus", "13:Bass volume -6.0:TitleBarFocus"]),
            ("the context is cut", bar("Mixer", "3 strips, 2 buses", "", true), 20, &["2:Mixer:TitleBarNameFocus", "9:3 strips, …:TitleBarFocus"]),
            ("the name is cut, the right does not fit", bar("A long name", "", "right side", false), 14, &["2:…:TitleBarName"]),
            ("a pill before the name", pill, 30, &["2: Clip :Plate", "9:Roll:TitleBarName"]),
            ("columns kept at the right end", reserved, 20, &["2:Mixer:TitleBarNameFocus"]),
        ];
        let wrong: Vec<String> = cases
            .iter()
            .filter_map(|(what, bar, width, want)| {
                let got = shown(bar, *width);
                (got != *want).then(|| format!("{what}: got {got:?}, want {want:?}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
