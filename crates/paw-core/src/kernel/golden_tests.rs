//! The golden screens of the arrange view that the painter of the kernel
//! draws: one case for each row of the matrix of edge cases of the row
//! map (`src/painter/golden/cases.lua`), each in a new kernel with the
//! runtime. Each frame is compared with `src/painter/golden/<case>.txt`,
//! in the text of the golden screens of the Lua suite
//! (`tests/tools/golden.lua`). `PAW_BLESS=1` writes a file that is missing
//! or different.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use paw_scene::cells::{BOLD, Cell, Color, DIM, ITALIC, REVERSE, STRIKE, UNDERLINE};

use super::Kernel;
use super::turn_tests::scratch_opts;
use crate::grid::Grid;

const CASES: &str = include_str!("../painter/golden/cases.lua");

/// Make the song of the case `index` of [`CASES`] in a new kernel, draw
/// one whole frame of its size, and give the name of the case, the count
/// of the cases and the frame. The case fails when
/// the painter of the kernel declines a window of the arrange view.
fn frame(index: usize) -> (String, usize, Grid) {
    let home = tempfile::tempdir().unwrap();
    let mut kernel = Kernel::new(scratch_opts(&home)).unwrap();
    kernel.boot().unwrap();
    let draw = "local source, index = ...
        local case = assert(load(source, '=cases.lua'))()[tonumber(index)]
        paw.opt.termcolors = 'true'
        case.setup()
        paw.flush()
        paw.api.settle()
        paw.api.ui_frame_snapshot(case.width, case.height)
        for _, win in ipairs(require('paw.layout').windows(paw.ui.layout)) do
          local shown = win.view == 'arrange' and paw.ui.instance_of(win)
          if shown and not shown.kernel_follows then
            error(case.name .. ': the painter of the kernel does not draw the window: ' .. tostring(shown.kernel_declined))
          end
        end
        _G.golden_case, _G.golden_count = case.name, #assert(load(source, '=cases.lua'))()";
    kernel.eval(draw, &[CASES, &(index + 1).to_string()]).unwrap();
    let name: String = kernel.lua.globals().get("golden_case").unwrap();
    let count: usize = kernel.lua.globals().get("golden_count").unwrap();
    let grid = kernel.shared.screen.snapshot.borrow_mut().take().expect("a whole frame");
    (name, count, grid)
}

/// The words of a color in a highlight group: `#rrggbb`, the number of
/// an indexed color, or `default`.
fn colour_words(colour: Color) -> String {
    match colour {
        Color::Default => "default".into(),
        Color::Indexed(n) => n.to_string(),
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
    }
}

/// The words of the style of `cell`, as the legend of a golden screen
/// gives them.
fn style_words(cell: &Cell) -> String {
    let mut words = format!("fg={} bg={}", colour_words(cell.fg), colour_words(cell.bg));
    let names = [(BOLD, "bold"), (DIM, "dim"), (ITALIC, "italic"), (UNDERLINE, "underline"), (REVERSE, "reverse"), (STRIKE, "strike")];
    for (bit, name) in names {
        if cell.attrs & bit != 0 {
            words.push(' ');
            words.push_str(name);
        }
    }
    words
}

/// The golden text of `grid`: each row as runs of one style, a run of a
/// style other than the most frequent one as `{id:text}`, then the legend
/// of the styles after a line `--`.
fn golden_text(grid: &Grid) -> String {
    let rows: Vec<Vec<(char, String)>> =
        grid.cells.chunks(usize::from(grid.width)).map(|row| row.iter().filter(|cell| cell.ch != '\0').map(|cell| (cell.ch, style_words(cell))).collect()).collect();
    let mut order: Vec<&str> = Vec::new();
    let mut count: HashMap<&str, usize> = HashMap::new();
    for (_, style) in rows.iter().flatten() {
        let seen = count.entry(style).or_insert(0);
        if *seen == 0 {
            order.push(style);
        }
        *seen += 1;
    }
    let base = order.iter().copied().fold(order[0], |base, style| if count[style] > count[base] { style } else { base });
    let mut ids: HashMap<&str, usize> = HashMap::from([(base, 0)]);
    let mut legend = format!("--\n0: {base}\n");
    for style in &order {
        if !ids.contains_key(style) {
            let id = ids.len();
            ids.insert(style, id);
            writeln!(legend, "{id}: {style}").unwrap();
        }
    }
    let mut out = String::new();
    for row in &rows {
        let mut line = String::new();
        for run in row.chunk_by(|a, b| a.1 == b.1) {
            let text: String = run.iter().map(|cell| cell.0).collect();
            match ids[run[0].1.as_str()] {
                0 => line.push_str(&text),
                id => write!(line, "{{{id}:{text}}}").unwrap(),
            }
        }
        out.push_str(line.trim_end_matches(' '));
        out.push('\n');
    }
    out + &legend
}

#[test]
fn the_painter_of_the_kernel_draws_each_edge_case_of_the_arrange_view_as_its_golden_screen() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/painter/golden");
    let bless = std::env::var_os("PAW_BLESS").is_some_and(|value| value == "1");
    let (mut failed, mut used) = (Vec::new(), Vec::new());
    let mut index = 0;
    loop {
        let (name, count, grid) = frame(index);
        index += 1;
        let path = folder.join(format!("{name}.txt"));
        used.push(path.clone());
        let drawn = golden_text(&grid);
        let kept = std::fs::read_to_string(&path).unwrap_or_default();
        if drawn != kept && bless {
            std::fs::write(&path, &drawn).unwrap();
        } else if drawn != kept {
            failed.push(format!("{name}: the frame is not {}:\n{drawn}", path.display()));
        }
        if index == count {
            break;
        }
    }
    for entry in std::fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "txt") && !used.contains(&path) {
            failed.push(format!("{}: no case draws it", path.display()));
        }
    }
    assert!(failed.is_empty(), "{}\nPAW_BLESS=1 writes the files again", failed.join("\n"));
}
