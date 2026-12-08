use super::*;
use crate::ex::ExName;

fn names() -> Names {
    let mut names = Names::default();
    let entry = |name: &str, desc: &str, completes: bool| ExName { name: name.to_owned(), desc: desc.to_owned(), completes };
    names.set(vec![
        entry("quantize", "Quantize the notes", false),
        entry("quit", "Quit paw", false),
        entry("q", "→ quit", false),
        entry("part.add", "Add a part", true),
        entry("s", "Substitute", false),
        entry("mute", "Mute the parts", false),
    ]);
    names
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
        ("one two", "<C-u>", "|", Some(Read::Edited { refresh: false })),
        ("", "<BS>", "|", Some(Read::Closes)),
        ("a", "<CR>", "a|", Some(Read::Enter)),
        ("", "<Up>", "second|", Some(Read::Edited { refresh: false })),
        ("", "<Up> <Up> <Up>", "first|", Some(Read::Edited { refresh: false })),
        ("", "<Up> <Down> <Down>", "|", Some(Read::Edited { refresh: false })),
        ("a", "<F5>", "a|", edited),
        ("a", "<Esc>", "a|", None),
        ("a", "<C-f>", "a|", None),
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
