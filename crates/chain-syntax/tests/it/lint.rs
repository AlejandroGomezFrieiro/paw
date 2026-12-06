//! The lints: each one fires on a text that is often a mistake and stays
//! quiet on the text that says the same thing right, and its fix gives the
//! right text. `-- allow` turns a lint off.

use chain_syntax::{Diagnostic, lint_text};

/// The diagnostics of `text` under the example schema and context, as
/// `line:column: severity code: message`.
fn lints(text: &str) -> Vec<Diagnostic> {
    lint_text(text, &crate::schema(), Some(&crate::context())).diagnostics
}

/// The codes of the diagnostics of `text`, with their lines.
fn codes(text: &str) -> Vec<(String, u32)> {
    lints(text)
        .iter()
        .map(|diagnostic| (diagnostic.code.as_str().to_owned(), diagnostic.span.line))
        .collect()
}

/// Checks that `text` gives the lint `code` on `line`, that the text after
/// its fix is `fixed` (None: the lint has no fix), and that each text of
/// `quiet` gives no diagnostic at all.
fn check(code: &str, text: &str, line: u32, fixed: Option<&str>, quiet: &[&str]) {
    let found = lints(text);
    let hit = found
        .iter()
        .find(|diagnostic| diagnostic.code.as_str() == code)
        .unwrap_or_else(|| panic!("{code} fires on\n{text}\nbut the diagnostics are {found:?}"));
    assert_eq!(hit.span.line, line, "the line of {code}");
    assert_eq!(hit.fix.as_ref().map(|fix| fix.apply(text)).as_deref(), fixed, "the fix of {code}");
    for quiet in quiet {
        assert_eq!(codes(quiet), [], "{code} stays quiet on\n{quiet}");
    }
}

/// A lint: its code, a text that is often a mistake, the line where the
/// lint fires, the text after its fix (`None`: the lint has no fix), and
/// texts that say the same thing right.
type Case = (&'static str, &'static str, u32, Option<&'static str>, &'static [&'static str]);

#[test]
fn each_lint_fires_on_its_mistake_its_fix_gives_the_right_text_and_it_stays_quiet_on_that() {
    let cases: &[Case] = &[
        (
            "L001",
            "chain 1\nlayer #1\n  | Only\n    eq #2 hp=90Hz\n    -- keep\n    compressor #3 ratio=3\n",
            2,
            Some("chain 1\nrack #1\n  eq #2 hp=90Hz\n  -- keep\n  compressor #3 ratio=3\n"),
            &["chain 1\nrack #1\n  eq #2 hp=90Hz\n"],
        ),
        (
            "L002",
            "chain 1\neq #1 hp=90Hz\nlayer #2\n  | A\n  | B\ncompressor #3 ratio=3\n",
            3,
            Some("chain 1\neq #1 hp=90Hz\ncompressor #3 ratio=3\n"),
            &["chain 1\neq #1 hp=90Hz\nlayer #2\n  | A gain=-6dB\n  | B gain=-6dB\n    eq #4 hp=200Hz\n"],
        ),
        (
            "L003",
            "chain 1\nlayer #1\n  | Dry\n  | Wet gain=0dB\n    saturation #2 drive=12dB\n",
            2,
            Some("chain 1\nlayer #1\n  | Dry gain=-6dB\n  | Wet gain=-6dB\n    saturation #2 drive=12dB\n"),
            &["chain 1\nlayer #1\n  | Dry\n  | Wet gain=-12dB\n    saturation #2 drive=12dB\n"],
        ),
        (
            "L004",
            "chain 1\ncompressor #1 ratio=4  attack=30ms\n",
            2,
            Some("chain 1\ncompressor #1  attack=30ms\n"),
            &["chain 1\ncompressor #1 ratio=6 attack=30ms\n"],
        ),
        (
            "L005",
            "chain 1\nsaturation #1 drive=12dB\ngate #2 threshold=-50dB -- the noise gate\n",
            3,
            Some("chain 1\nsaturation #1 drive=12dB\ngate #2 threshold=-50dB key=@in -- the noise gate\n"),
            &["chain 1\ngate #2 threshold=-50dB\nsaturation #1 drive=12dB\n", "chain 1\nsaturation #1 drive=12dB\ngate #2 key=@in\n"],
        ),
        (
            "L006",
            "chain 1\nlimiter #1 ceiling=-2dB\neq #2 hp=90Hz\n",
            2,
            None,
            &["chain 1\neq #2 hp=90Hz\nlimiter #1 ceiling=-2dB\n"],
        ),
        (
            "L007",
            "chain 1\ncompressor #1 key=@\"Drums/Snare\"\n",
            2,
            None,
            &["chain 1\ncompressor #1 key=@\"Drums/Kick\"\n"],
        ),
        (
            "L008",
            "chain 1\nvocal-space #1\n",
            2,
            None,
            &["chain 1\nvocal-space #1 voice=@\"Drums/Kick\"\n"],
        ),
        (
            "L009",
            "chain 1\nclap:org.example.amp #1 drive=3\n",
            2,
            None,
            &["chain 1\neq #1 hp=90Hz\n"],
        ),
        (
            "L010",
            "chain 1\nband #1 xover=200Hz\n  | Low\n    limiter #2 ceiling=-3dB\n  | High\n",
            4,
            None,
            &["chain 1\nband #1 xover=200Hz\n  | Low\n    eq #2 lp=150Hz\n  | High\nlimiter #3 ceiling=-3dB\n"],
        ),
    ];
    for (code, text, line, fixed, quiet) in cases {
        check(code, text, *line, *fixed, quiet);
    }
}

#[test]
fn an_allow_comment_turns_one_lint_off_on_its_line_or_for_the_text() {
    let text = "chain 1\ncompressor #1 ratio=4 -- allow L004\nlimiter #2 ceiling=-2dB\neq #3 lp=20kHz\n";
    assert_eq!(codes(text), [("L006".to_owned(), 3), ("L004".to_owned(), 4)]);
    let above = "chain 1\n-- allow L006, L004\nlimiter #2 ceiling=-2dB\neq #3 hp=90Hz\n";
    assert_eq!(codes(above), []);
    let whole = "chain 1 -- allow L004 L006\ncompressor #1 ratio=4\nlimiter #2 ceiling=-2dB\neq #3 lp=20kHz\n";
    assert_eq!(codes(whole), []);
}

#[test]
fn a_text_with_an_error_gets_no_lint() {
    assert_eq!(codes("chain 1\ncompressor #1 ratio=4 bogus=1\n"), [("E202".to_owned(), 2)]);
}
