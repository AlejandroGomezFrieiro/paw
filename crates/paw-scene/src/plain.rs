//! Plain ASCII cells: the one place that holds `paw.opt.ascii` for the cells
//! of a frame. While it is on, each cell that a frame writes holds a
//! character at most `~`, whoever drew it: the glyphs of `paw.draw.g`, text
//! that a view writes with a literal, and the Rust painter. The glyph set of
//! `paw.draw.g` stays the choice of a good look, and this fold is what
//! makes the rule hold for a glyph that skipped it.

use std::sync::atomic::{AtomicBool, Ordering};

use unicode_normalization::UnicodeNormalization;

static ASCII: AtomicBool = AtomicBool::new(false);

/// Turn the plain ASCII cells on or off.
pub fn set_ascii(on: bool) {
    ASCII.store(on, Ordering::Relaxed);
}

/// Whether the cells are plain ASCII now.
pub fn ascii() -> bool {
    ASCII.load(Ordering::Relaxed)
}

/// The ASCII character that stands for `ch`, by what `ch` draws. A letter
/// with a mark gives its base letter, a line gives `-` or `|`, a corner or
/// a crossing gives `+`, and a character with no stand-in gives `?`.
pub fn plain(ch: char) -> char {
    if ch.is_ascii() {
        return ch;
    }
    let code = u32::from(ch);
    match code {
        0x2500..=0x257f => line(code),
        0x2580..=0x259f => block(code),
        0x25a0..=0x25ff => shape(code),
        0x2190..=0x21ff => arrow(code),
        0x2800 => ' ',
        0x2801..=0x28ff => ':',
        _ => symbol(ch),
    }
}

/// The characters that a cell run writes for `ch`: `ch` itself, or with
/// `ascii` one stand-in for each column that `ch` takes, so that the
/// columns after it do not move. A character of no width gives none.
pub fn stand_ins(ch: char, ascii: bool) -> impl Iterator<Item = char> {
    let count = if ascii { unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0) } else { 1 };
    std::iter::repeat_n(if ascii { plain(ch) } else { ch }, count)
}

fn line(code: u32) -> char {
    match code {
        0x2500 | 0x2501 | 0x2504 | 0x2505 | 0x2508 | 0x2509 | 0x254c | 0x254d => '-',
        0x2502 | 0x2503 | 0x2506 | 0x2507 | 0x250a | 0x250b | 0x254e | 0x254f | 0x2551 => '|',
        0x2550 => '=',
        0x2571 => '/',
        0x2572 => '\\',
        0x2573 => 'X',
        0x2574..=0x257f => {
            if code.is_multiple_of(2) {
                '-'
            } else {
                '|'
            }
        }
        _ => '+',
    }
}

fn block(code: u32) -> char {
    match code {
        0x2580 | 0x2594 => '\'',
        0x2581..=0x2582 | 0x2591 => '.',
        0x2583 | 0x2584 => '-',
        0x2585 | 0x2586 => '=',
        0x2587 | 0x2588 | 0x2593 => '#',
        0x2589..=0x2590 | 0x2595 => '|',
        _ => ':',
    }
}

fn shape(code: u32) -> char {
    match code {
        0x25b2..=0x25b5 => '^',
        0x25b6..=0x25bb => '>',
        0x25bc..=0x25bf => 'v',
        0x25c0..=0x25c5 => '<',
        0x25a1 | 0x25a2 | 0x25a3 | 0x25ab | 0x25c7 | 0x25cb | 0x25cc | 0x25e6 => 'o',
        _ => '*',
    }
}

fn arrow(code: u32) -> char {
    match code {
        0x2190 => '<',
        0x2191 | 0x2196 | 0x2197 => '^',
        0x2193 | 0x2198 | 0x2199 => 'v',
        0x2194 => '-',
        0x2195 => '|',
        _ => '>',
    }
}

fn symbol(ch: char) -> char {
    match ch {
        '\u{a0}' | '\u{2002}'..='\u{200a}' | '\u{3000}' => ' ',
        '\u{b7}' | '\u{2219}' | '\u{22c5}' => '.',
        '\u{2022}' | '\u{2023}' => '*',
        '\u{2026}' | '\u{223f}' => '~',
        '\u{2039}' | '\u{ab}' => '<',
        '\u{203a}' | '\u{bb}' => '>',
        '\u{d7}' | '\u{2717}' | '\u{2718}' => 'x',
        '\u{2713}' | '\u{2714}' => 'v',
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        '\u{2018}' | '\u{2019}' => '\'',
        '\u{201c}' | '\u{201d}' => '"',
        '\u{2044}' => '/',
        '\u{a6}' => '|',
        '\u{b0}' => 'o',
        '\u{b1}' => '+',
        '\u{266a}'..='\u{266c}' => 'n',
        '\u{266d}' => 'b',
        '\u{266f}' | '\u{29c9}' => '#',
        '\u{221e}' => '8',
        '\u{2205}' => '0',
        _ => ch.to_string().nfd().find(char::is_ascii).unwrap_or('?'),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_view_draws_gets_a_stand_in_by_its_shape() {
        let cases = [
            ('\u{2500}', '-'),
            ('\u{2502}', '|'),
            ('\u{256d}', '+'),
            ('\u{258f}', '|'),
            ('\u{258c}', '|'),
            ('\u{25c6}', '*'),
            ('\u{25b6}', '>'),
            ('\u{21b3}', '>'),
            ('\u{2039}', '<'),
            ('\u{203a}', '>'),
            ('\u{2022}', '*'),
            ('\u{b7}', '.'),
            ('\u{e9}', 'e'),
            ('\u{4e16}', '?'),
            ('a', 'a'),
        ];
        for (drawn, stand_in) in cases {
            assert_eq!(plain(drawn), stand_in, "U+{:04X}", u32::from(drawn));
        }
    }

    #[test]
    fn a_character_gives_a_stand_in_for_each_column_it_takes() {
        let cases = [('\u{4e16}', true, "??"), ('a', true, "a"), ('\u{301}', true, ""), ('\u{4e16}', false, "\u{4e16}"), ('\u{2500}', true, "-")];
        for (ch, ascii, want) in cases {
            assert_eq!(stand_ins(ch, ascii).collect::<String>(), want, "U+{:04X} ascii {ascii}", u32::from(ch));
        }
    }

    #[test]
    fn no_character_of_the_blocks_that_paw_draws_stays_outside_ascii() {
        for code in (0x2190..=0x21ff).chain(0x2500..=0x25ff).chain(0x2800..=0x28ff) {
            let ch = char::from_u32(code).expect("a character of these blocks");
            assert!(plain(ch).is_ascii(), "U+{code:04X}");
        }
    }
}
