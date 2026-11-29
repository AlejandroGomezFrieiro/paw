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
/// its fix is `fixed` (None: the lint has no fix), and that `quiet` gives
/// no diagnostic at all.
fn check(code: &str, text: &str, line: u32, fixed: Option<&str>, quiet: &str) {
    let found = lints(text);
    let hit = found
        .iter()
        .find(|diagnostic| diagnostic.code.as_str() == code)
        .unwrap_or_else(|| panic!("{code} fires on\n{text}\nbut the diagnostics are {found:?}"));
    assert_eq!(hit.span.line, line, "the line of {code}");
    assert_eq!(hit.fix.as_ref().map(|fix| fix.apply(text)).as_deref(), fixed, "the fix of {code}");
    assert_eq!(codes(quiet), [], "{code} stays quiet on\n{quiet}");
}

#[test]
fn l001_a_split_of_one_branch_becomes_a_rack() {
    check(
        "L001",
        "chain 1\nlayer #1\n  | Only\n    eq #2 hp=90Hz\n    -- keep\n    compressor #3 ratio=3\n",
        2,
        Some("chain 1\nrack #1\n  eq #2 hp=90Hz\n  -- keep\n  compressor #3 ratio=3\n"),
        "chain 1\nrack #1\n  eq #2 hp=90Hz\n",
    );
}

#[test]
fn l002_an_empty_container_is_removed() {
    check(
        "L002",
        "chain 1\neq #1 hp=90Hz\nlayer #2\n  | A\n  | B\ncompressor #3 ratio=3\n",
        3,
        Some("chain 1\neq #1 hp=90Hz\ncompressor #3 ratio=3\n"),
        "chain 1\neq #1 hp=90Hz\nlayer #2\n  | A gain=-6dB\n  | B gain=-6dB\n    eq #4 hp=200Hz\n",
    );
}

#[test]
fn l003_branches_added_at_0_db_each_get_a_lower_level() {
    check(
        "L003",
        "chain 1\nlayer #1\n  | Dry\n  | Wet gain=0dB\n    saturation #2 drive=12dB\n",
        2,
        Some("chain 1\nlayer #1\n  | Dry gain=-6dB\n  | Wet gain=-6dB\n    saturation #2 drive=12dB\n"),
        "chain 1\nlayer #1\n  | Dry\n  | Wet gain=-12dB\n    saturation #2 drive=12dB\n",
    );
}

#[test]
fn l004_a_field_at_its_default_is_removed() {
    check(
        "L004",
        "chain 1\ncompressor #1 ratio=4  attack=30ms\n",
        2,
        Some("chain 1\ncompressor #1  attack=30ms\n"),
        "chain 1\ncompressor #1 ratio=6 attack=30ms\n",
    );
}

#[test]
fn l005_a_gate_after_a_distortion_takes_its_key_from_the_input() {
    check(
        "L005",
        "chain 1\nsaturation #1 drive=12dB\ngate #2 threshold=-50dB -- the noise gate\n",
        3,
        Some("chain 1\nsaturation #1 drive=12dB\ngate #2 threshold=-50dB key=@in -- the noise gate\n"),
        "chain 1\ngate #2 threshold=-50dB\nsaturation #1 drive=12dB\n",
    );
    assert_eq!(codes("chain 1\nsaturation #1 drive=12dB\ngate #2 key=@in\n"), [], "a gate with a key");
}

#[test]
fn l006_a_limiter_before_another_node_is_a_hint() {
    check(
        "L006",
        "chain 1\nlimiter #1 ceiling=-2dB\neq #2 hp=90Hz\n",
        2,
        None,
        "chain 1\neq #2 hp=90Hz\nlimiter #1 ceiling=-2dB\n",
    );
}

#[test]
fn l007_a_key_from_a_silent_part_warns() {
    check(
        "L007",
        "chain 1\ncompressor #1 key=@\"Drums/Snare\"\n",
        2,
        None,
        "chain 1\ncompressor #1 key=@\"Drums/Kick\"\n",
    );
}

#[test]
fn l008_an_input_of_a_template_with_no_value_warns() {
    check(
        "L008",
        "chain 1\nvocal-space #1\n",
        2,
        None,
        "chain 1\nvocal-space #1 voice=@\"Drums/Kick\"\n",
    );
}

#[test]
fn l009_a_plugin_that_is_not_installed_warns() {
    check(
        "L009",
        "chain 1\nclap:org.example.amp #1 drive=3\n",
        2,
        None,
        "chain 1\neq #1 hp=90Hz\n",
    );
}

#[test]
fn l010_look_ahead_in_one_branch_is_a_hint() {
    check(
        "L010",
        "chain 1\nband #1 xover=200Hz\n  | Low\n    limiter #2 ceiling=-3dB\n  | High\n",
        4,
        None,
        "chain 1\nband #1 xover=200Hz\n  | Low\n    eq #2 lp=150Hz\n  | High\nlimiter #3 ceiling=-3dB\n",
    );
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
