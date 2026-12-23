use super::*;
use crate::ex::ExName;

fn names() -> Names {
    let entry = |name: &str, desc: &str, completes: bool| ExName {
        name: name.to_owned(),
        desc: desc.to_owned(),
        completes,
        previews: matches!(name, "s" | "g" | "v"),
    };
    [
        entry("quantize", "Quantize the notes", false),
        entry("quit", "Quit paw", false),
        entry("q", "→ quit", false),
        entry("part.add", "Add a part", true),
        entry("s", "Substitute", false),
        entry("g", "Global", false),
        entry("v", "Global, not matching", false),
        entry("mute", "Mute the parts", false),
    ]
    .into_iter()
    .collect()
}

fn command_line(text: &str) -> Prompt {
    Prompt::new(PromptOpen {
        prompt: ":".into(),
        text: text.into(),
        history: vec!["first".into(), "second".into()],
        reads: true,
        complete: Completion::Ex,
        preview: Preview::Ex,
        draws: Draws::Line,
        ..PromptOpen::default()
    })
}

/// The text with `|` at the cursor, after each key of `keys` (split on
/// spaces, `<Space>` for a space).
fn typed(prompt: &mut Prompt, keys: &str) -> (String, Option<Read>) {
    let names = names();
    let mut last = None;
    for key in keys.split(' ') {
        last = prompt.read(key, &names);
    }
    let state = prompt.state();
    (format!("{}|{}", state.before, state.after), last)
}

#[test]
fn the_keys_of_a_prompt_edit_its_text_as_the_lua_prompt_did() {
    let edited = Some(Read::Edited { refresh: true });
    let rows: &[(&str, &str, &str, Option<Read>)] = &[
        ("", "q u a", "qua|", edited),
        ("", "a <Space> <lt> b", "a <b|", edited),
        ("ab", "<Left> <Left> x", "x|ab", edited),
        ("abc", "<Home> <Del>", "|bc", edited),
        ("abc", "<C-a> <Right> <BS>", "|bc", edited),
        ("abc", "<C-a> <C-e>", "abc|", edited),
        ("abc", "<C-a> <BS>", "|abc", edited),
        ("one two  ", "<C-w>", "one |", edited),
        ("ab cd", "<Left> <Left> <C-w>", "|cd", edited),
        ("one two", "<C-u>", "|", Some(Read::Edited { refresh: false })),
        ("", "<BS>", "|", Some(Read::Closes)),
        ("a", "<CR>", "a|", Some(Read::Enter)),
        ("", "<Up>", "second|", Some(Read::Edited { refresh: false })),
        ("", "<Up> <Up> <Up>", "first|", Some(Read::Edited { refresh: false })),
        ("", "<Up> <Down> <Down>", "|", Some(Read::Edited { refresh: false })),
        ("a", "<F5>", "a|", edited),
        ("a", "<Esc>", "a|", None),
        ("a", "<C-f>", "a|", None),
        ("a", "<A-:>", "a|", None),
        ("a bc", "<A-BS>", "a |", Some(Read::Edited { refresh: true })),
    ];
    for (start, keys, want, read) in rows {
        let mut prompt = command_line(start);
        assert_eq!(typed(&mut prompt, keys), ((*want).to_owned(), *read), "{keys:?} on {start:?}");
    }
}

#[test]
fn the_first_key_after_a_selected_start_text_replaces_or_keeps_it() {
    let rows: &[(&str, &str)] = &[("x", "x|"), ("<BS>", "|"), ("<C-w>", "|"), ("<Left>", "|old"), ("<End>", "old|"), ("<Space>", " |")];
    for (key, want) in rows {
        let mut prompt = command_line("old");
        prompt.selected = true;
        assert_eq!(typed(&mut prompt, key).0, *want, "{key} on a selected text");
        assert!(!prompt.state().selected, "{key} takes the selection off");
    }
}

#[test]
fn tab_completes_the_names_of_commands_in_the_kernel_after_a_range() {
    let names = names();
    let mut prompt = command_line("5,8qu");
    assert_eq!(prompt.read("<Tab>", &names), Some(Read::Chose));
    let state = prompt.state();
    let found: Vec<(&str, &str)> = state.matches.iter().flatten().map(|m| (m.text.as_str(), m.label.as_str())).collect();
    assert_eq!(found, [("5,8quantize", "quantize"), ("5,8quit", "quit")]);
    assert_eq!((state.before.as_str(), state.chosen), ("5,8quantize", 1));
    prompt.read("<Tab>", &names);
    assert_eq!(prompt.text(), "5,8quit");
    prompt.read("<S-Tab>", &names);
    assert_eq!(prompt.text(), "5,8quantize");
}

#[test]
fn the_kernel_finds_the_names_that_start_with_the_text_then_those_that_hold_it() {
    let rows: &[(&str, Option<&[&str]>)] = &[
        ("q", Some(&["q", "quantize", "quit"])),
        ("ut", Some(&["mute"])),
        ("an", Some(&["quantize"])),
        ("quit", Some(&[])),
        ("quantize 1/4", Some(&[])),
        ("part.add Dr", None),
        ("'a", None),
        ("t/Dr", None),
        ("s/a/b/ ve", None),
        ("5,8 'a", Some(&[])),
        ("5,8'a", None),
        ("g!/x/ ve", None),
        ("v/x/ ve", None),
        ("s/a/b/|ve", None),
        ("s/a/b/!ve", None),
        ("5,8 s/ve", None),
        ("5,8q", Some(&["5,8q", "5,8quantize", "5,8quit"])),
        ("1 1 q", Some(&[])),
    ];
    for (line, want) in rows {
        let mut prompt = command_line(line);
        let found = prompt.complete(&names()).map(|list| {
            prompt.set_found(Some(list));
            prompt.state().matches.unwrap_or_default().into_iter().map(|m| m.text).collect::<Vec<_>>()
        });
        let want = want.map(|w| w.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        assert_eq!(found, want, "the candidates of {line:?}");
    }
}

#[test]
fn lua_hears_a_line_only_when_it_completes_or_previews_what_the_kernel_cannot() {
    let rows: &[(&str, &str, Heard)] = &[
        ("", "q u a n", Heard { lua: false, refresh: false }),
        ("", "5 , 8", Heard { lua: true, refresh: false }),
        ("", "s /", Heard { lua: true, refresh: false }),
        ("", "5 ,", Heard { lua: true, refresh: false }),
        ("5,", "<BS> <BS>", Heard { lua: true, refresh: false }),
        ("5,", "<BS> <BS> q", Heard { lua: false, refresh: false }),
        ("", "' a", Heard { lua: true, refresh: true }),
        ("", "v /", Heard { lua: true, refresh: false }),
        ("", "g ! /", Heard { lua: true, refresh: false }),
        ("", "g !", Heard { lua: true, refresh: false }),
        ("", "m u", Heard { lua: false, refresh: false }),
    ];
    let names = names();
    for (start, keys, want) in rows {
        let mut prompt = command_line(start);
        let mut heard = Heard::default();
        for key in keys.split(' ') {
            let read = prompt.read(key, &names).expect("the kernel reads the key");
            heard = prompt.settle(read, &names);
        }
        assert_eq!(heard, *want, "what Lua hears after {keys:?} on {start:?}");
    }
}

#[test]
fn a_pasted_line_of_a_hundred_thousand_characters_is_completed_without_a_deep_stack() {
    let pasted = "1 ".repeat(50_000);
    assert_eq!(complete_line(&pasted, &names()), Some(Vec::new()));
    assert_eq!(complete_line(&format!("{pasted}q"), &names()), Some(Vec::new()));
}

#[test]
fn a_prompt_that_opens_on_a_range_tells_lua_when_the_line_stops_lighting() {
    let names = names();
    let mut prompts = Prompts::default();
    prompts.open(7, PromptOpen { text: "'<,'>".into(), reads: true, complete: Completion::Ex, preview: Preview::Ex, ..PromptOpen::default() }, &names);
    let prompt = prompts.get_mut(7).expect("the prompt is open");
    let read = prompt.read("<C-u>", &names).expect("the kernel reads the key");
    assert!(prompt.settle(read, &names).lua, "an empty line after a range must clear the lit views");
    let read = prompt.read("q", &names).expect("the kernel reads the key");
    assert!(!prompt.settle(read, &names).lua, "then the line is quiet");
}

#[test]
fn the_state_holds_only_the_ten_candidates_in_view_around_the_chosen_one() {
    let mut prompt = command_line("");
    let list = (1..=100).map(|n| Match { text: format!("m{n}"), label: format!("m{n}"), desc: None }).collect();
    prompt.set_found(Some(list));
    let rows: &[(usize, usize, &str, &str)] = &[(0, 1, "m1", "m10"), (10, 1, "m1", "m10"), (11, 2, "m2", "m11"), (55, 46, "m46", "m55"), (100, 91, "m91", "m100")];
    for (chosen, first, from, to) in rows {
        prompt.chosen = *chosen;
        let state = prompt.state();
        let shown = state.matches.expect("candidates were found");
        let seen = (state.first, state.total, shown.len(), shown[0].text.as_str(), shown[shown.len() - 1].text.as_str());
        assert_eq!(seen, (*first, 100, 10, *from, *to), "the window with {chosen} chosen");
    }
}
