use super::*;

fn names() -> Names {
    let mut names = Names::default();
    let names_of = ["d", "d!", "y", "co", "co!", "s", "g", "g!", "quantize", "part.add", "normal"];
    names.set(names_of.map(|name| ExName { name: name.to_owned(), desc: String::new(), completes: false, previews: false }).to_vec());
    names
}

fn offsets(offsets: &[ExOffset]) -> String {
    offsets.iter().map(|o| format!("{:+}", o.by)).collect()
}

fn address(a: &ExAddress) -> String {
    let at = |song: bool| if song { "@" } else { "" };
    match a {
        ExAddress::Bar { bar, song, offsets: o } => format!("{}{bar}{}", at(*song), offsets(o)),
        ExAddress::Beat { bar, beat, song, offsets: o, .. } => format!("{}{bar}.{beat}{}", at(*song), offsets(o)),
        ExAddress::Cursor { offsets: o } => format!(".{}", offsets(o)),
        ExAddress::Last { offsets: o } => format!("${}", offsets(o)),
        ExAddress::Mark { name, offsets: o } => format!("'{name}{}", offsets(o)),
    }
}

fn part(p: &ExPart) -> String {
    match p {
        ExPart::Number { number, by, .. } => format!("{number}{by:+}"),
        ExPart::Cursor { by, .. } => format!(".{by:+}"),
        ExPart::Last { by, .. } => format!("${by:+}"),
    }
}

/// A line as a short text: the parts, the time, the command, its
/// arguments, the register and the count.
fn summary(line: &ExLine) -> String {
    if let Some(error) = &line.error {
        return format!("error {error}");
    }
    let mut out = Vec::new();
    if let Some(range) = &line.range {
        match &range.parts {
            Some(ExParts::All) => out.push("t*".to_owned()),
            Some(ExParts::Named { name }) => out.push(format!("t/{name}/")),
            Some(ExParts::Selection) => out.push("t'<,'>".to_owned()),
            Some(ExParts::Span { first, last, .. }) => {
                out.push(format!("t{}{}", part(first), last.as_ref().map(|l| format!(",{}", part(l))).unwrap_or_default()));
            }
            None => {}
        }
        match &range.time {
            Some(ExTime::Whole) => out.push("%".to_owned()),
            Some(ExTime::Selection) => out.push("'<,'>".to_owned()),
            Some(ExTime::Span { first, second, .. }) => {
                out.push(format!("{}{}", address(first), second.as_ref().map(|s| format!(",{}", address(s))).unwrap_or_default()));
            }
            None => {}
        }
        if let Some(count) = range.count {
            out.push(format!("count {count}"));
        }
    }
    if let Some(command) = &line.command {
        out.push(format!("cmd {}{} [{}]", command.name, command.steps.map(|n| format!(" x{n}")).unwrap_or_default(), command.args));
    }
    if let Some(register) = line.command.as_ref().and_then(|command| command.register.as_ref()) {
        out.push(format!("reg {register}"));
    }
    out.join(" | ")
}

#[test]
fn a_line_reads_as_its_range_its_command_and_its_arguments() {
    let rows = [
        ("5,8d", "5,8 | cmd d []"),
        ("5.3,6.1y", "5.3,6.1 | cmd y []"),
        ("%s/c4/d4/g", "% | cmd s [/c4/d4/g]"),
        (".,.+3>>", ".,.+3 | cmd > x2 []"),
        ("'a,'bd", "'a,'b | cmd d []"),
        ("'<,'>s/vel>100/vel=90/", "'<,'> | cmd s [/vel>100/vel=90/]"),
        ("t2 5,8d", "t2+0 | 5,8 | cmd d []"),
        ("t2,t4 mute", "t2+0,4+0 | cmd mute []"),
        ("t/Drums/ solo", "t/Drums/ | cmd solo []"),
        ("t* volume -=3", "t* | cmd volume [ -=3]"),
        ("t'<,'>", "t'<,'>"),
        ("t.,$-1 d", "t.+0,$-1 | cmd d []"),
        ("5 quantize", "5 | count 5 | cmd quantize []"),
        ("@19.3,@20d", "@19.3,@20 | cmd d []"),
        ("5;+2d", "5,.+2 | cmd d []"),
        ("-2,$d", ".-2,$ | cmd d []"),
        ("5,8y a", "5,8 | cmd y [ a] | reg a"),
        ("y \"", "cmd y [ \"] | reg \""),
        ("y _", "cmd y [ _] | reg _"),
        ("y -", "cmd y [ -] | reg -"),
        ("y 7", "cmd y [ 7] | reg 7"),
        ("y Z", "cmd y [ Z] | reg Z"),
        ("y ab", "cmd y [ ab]"),
        ("y ;", "cmd y [ ;]"),
        ("'< , '>d", "'<,'> | cmd d []"),
        ("t'< , '> d", "t'<,'> | cmd d []"),
        ("5,8co16", "5,8 | cmd co [16]"),
        ("5,8co! 17", "5,8 | cmd co! [ 17]"),
        ("g!/c4/d", "cmd g! [/c4/d]"),
        ("&&", "cmd && []"),
        ("<<<", "cmd < x3 []"),
        ("   ", ""),
        ("5", "5 | count 5"),
        ("tempo 120", "cmd tempo [ 120]"),
        ("part.add Bass", "cmd part.add [ Bass]"),
    ];
    let names = names();
    for (text, want) in rows {
        assert_eq!(summary(&line(text, &names)), want, "the line {text:?}");
    }
}

#[test]
fn each_error_of_the_syntax_says_what_is_wrong_as_the_lua_parser_did() {
    let rows = [
        ("@x d", "`@` names a bar of the song: `@19`"),
        ("0d", "`0`: bars count from 1"),
        ("t2, d", "`t2,`: a range of parts needs a second part: `t2,t4`"),
        ("t2,t d", "`t2,t`: a range of parts needs a second part: `t2,t4`"),
        ("5, d", "`5,`: a range needs a second place: `5,8`"),
        ("5,8<>", "`<>`: `>` or `<`, not both"),
        ("5,8 /x/", "`/x/`: not a command"),
        ("99999999999999999999d", "`99999999999999999999`: the number is too large"),
        ("t99999999999999999999 d", "`99999999999999999999`: the number is too large"),
        ("5.99999999999999999999 d", "`99999999999999999999`: the number is too large"),
    ];
    let names = names();
    for (text, want) in rows {
        assert_eq!(line(text, &names).error.as_deref(), Some(want), "the line {text:?}");
    }
}

#[test]
fn a_range_ends_where_its_time_ends_and_its_parts_end_before_the_spaces() {
    let Ok(Some(both)) = range("  t2  5,8 d", 1, true) else { panic!("no range") };
    assert_eq!((both.parts_stop, both.stop), (5, 10));
    let Ok(Some(time)) = range("s4 5,8>", 4, false) else { panic!("no range") };
    assert_eq!((time.parts.is_some(), time.stop), (false, 7));
}

#[test]
fn the_words_of_the_arguments_keep_quoted_text_whole_and_read_named_words() {
    let word = |value: &str, quoted: bool, key: Option<&str>| ExWord { value: value.to_owned(), quoted, key: key.map(str::to_owned) };
    assert_eq!(
        words(r#"  Bass volume=-6 "Lead Guitar" name="Big Pad" it's'"#),
        vec![
            word("Bass", false, None),
            word("-6", false, Some("volume")),
            word("Lead Guitar", true, None),
            word("Big Pad", true, Some("name")),
            word("its", true, None),
        ]
    );
}

#[test]
fn an_offset_gives_the_place_of_its_text_in_the_line_and_copies_none() {
    let Ok(Some(ExRange { time: Some(ExTime::Span { first: ExAddress::Bar { offsets, .. }, .. }), .. })) = range("5+2-9d", 1, true) else { panic!("no range") };
    let cut: Vec<&str> = offsets.iter().map(|o| &"5+2-9d"[o.from - 1..o.to]).collect();
    assert_eq!(cut, ["5+2", "5+2-9"]);
    assert!(std::mem::size_of::<ExOffset>() <= 24, "an offset holds numbers only, not the text so far");
}

#[test]
fn a_line_of_seventy_thousand_pluses_reads_each_offset_once() {
    let pluses = "+".repeat(70_000);
    let Ok(Some(ExRange { time: Some(ExTime::Span { first: ExAddress::Cursor { offsets }, .. }), stop, .. })) = range(&pluses, 1, true) else {
        panic!("no range")
    };
    assert_eq!((offsets.len(), stop, offsets[69_999].to), (70_000, 70_001, 70_000));
    let parts = format!("t1{pluses}");
    let Ok(Some(ExRange { parts: Some(ExParts::Span { first: ExPart::Number { by, .. }, .. }), .. })) = range(&parts, 1, true) else {
        panic!("no parts")
    };
    assert_eq!(by, 70_000);
}
