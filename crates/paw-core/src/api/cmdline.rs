//! `paw.api`: the prompts of the command line (`crate::cmdline`). The
//! prompt view (runtime/lua/paw/views/cmdline.lua) opens a prompt here,
//! and reads and changes its text through these functions.

use crate::cmdline::{Heard, Match, Prompt, PromptOpen, PromptState, Read};
use crate::path_complete::{PathCandidate, PathQuery, match_of};

use super::Shared;
use super::typed::Data;

fn no_prompt() -> mlua::Error {
    mlua::Error::runtime("no prompt is open in this seat")
}

/// Run `change` on the prompt of the seat whose turn it is.
fn with_prompt<R>(sh: &Shared, change: impl FnOnce(&mut Prompt) -> R) -> mlua::Result<R> {
    let seat = sh.view_state.borrow().seat();
    sh.prompts.borrow_mut().get_mut(seat).map(change).ok_or_else(no_prompt)
}

functions! {
    /// Open the prompt of the seat, in place of the one it had.
    fn cmdline_open(_, sh, open: Data<PromptOpen>) -> () {
        sh.prompts.borrow_mut().open(sh.view_state.borrow().seat(), open.0, &sh.ex_names.borrow());
        Ok(())
    }
    /// Close the prompt of the seat.
    fn cmdline_close(_, sh) -> () {
        sh.prompts.borrow_mut().close(sh.view_state.borrow().seat());
        Ok(())
    }
    /// The prompt of the seat: what it asks, the text before and after the
    /// cursor, the note, and the candidates in view (`matches`, from the
    /// place `first` of `total`). Nil when it has none.
    fn cmdline_state(_, sh) -> Option<PromptState> {
        Ok(sh.prompts.borrow().get(sh.view_state.borrow().seat()).map(Prompt::state))
    }
    /// The text of the prompt of the seat, or nil when it has none.
    fn cmdline_text(_, sh) -> Option<String> {
        Ok(sh.prompts.borrow().get(sh.view_state.borrow().seat()).map(Prompt::text))
    }
    /// Put `text` in the prompt of the seat, with the cursor at its end.
    fn cmdline_set(_, sh, text: String) -> () {
        with_prompt(&sh, |prompt| prompt.set_text(&text))
    }
    /// The first key after a start text that is selected: a character or a
    /// key that deletes clears the text, `<Left>` and `<Home>` take the
    /// selection off. Gives what the key did, or nil when the edit of the
    /// key comes next (`cmdline_edit`).
    fn cmdline_unselect(_, sh, key: String) -> Option<Read> {
        with_prompt(&sh, |prompt| prompt.unselect(&key))
    }
    /// Edit the text of the prompt by `key`: a character, a move, a
    /// delete, a line of the history, a candidate of the list, or Enter.
    /// Gives what the key did, or nil when the key is not an edit.
    fn cmdline_edit(_, sh, key: String) -> Option<Read> {
        let names = sh.ex_names.borrow();
        with_prompt(&sh, |prompt| prompt.edit(&key, &names))
    }
    /// Paste `text` at the cursor of the prompt: a new line is a space.
    fn cmdline_paste(_, sh, text: String) -> () {
        with_prompt(&sh, |prompt| prompt.paste(&text))
    }
    /// After a key changed the prompt (`read`, as `cmdline_edit` gave it):
    /// the kernel finds the completions when it can, and says whether Lua
    /// must find them (`refresh`) and hear the change (`lua`).
    fn cmdline_settle(_, sh, read: Data<Read>) -> Heard {
        let names = sh.ex_names.borrow();
        with_prompt(&sh, |prompt| prompt.settle(read.0, &names))
    }
    /// The candidates that the kernel finds for the text of a command
    /// line, or nil when Lua finds them.
    fn cmdline_complete(_, sh) -> Option<Vec<Match>> {
        let names = sh.ex_names.borrow();
        with_prompt(&sh, |prompt| prompt.complete(&names))
    }
    /// The candidates that Lua found for the text, none chosen yet; nil
    /// for none found yet. One candidate that is the text already is none.
    fn cmdline_matches_set(_, sh, matches: Option<Data<Vec<Match>>>) -> () {
        with_prompt(&sh, |prompt| prompt.set_found(matches.map(|m| m.0)))
    }
    /// The candidates of a path: the entries of the folder `query.dir`
    /// whose names start with `query.stem`, folders first. Each has
    /// `query.typed_dir` before its name, and a folder ends with `/`.
    /// A hidden entry is there only when the stem starts with a dot.
    /// With `query.extensions`, only the files with those endings are
    /// there. The kernel keeps the last folder that it read, so a path
    /// typed one key at a time reads each folder once.
    fn path_candidates(_, sh, query: Data<PathQuery>) -> Vec<PathCandidate> {
        Ok(sh.path_listing.borrow_mut().candidates(&query.0))
    }
    /// The candidates of a path (`path_candidates`), as the candidates of
    /// the prompt of the seat, none chosen yet: `first`, then the paths,
    /// then `last`. Each path starts with `head`, the start of the command
    /// line. With `quote`, a path with a space is in quotes. The paths
    /// stay in the kernel, so a folder of many entries makes no Lua table
    /// for each.
    fn cmdline_matches_path(
        _,
        sh,
        query: Data<PathQuery>,
        head: String,
        quote: bool,
        first: Data<Vec<Match>>,
        last: Data<Vec<Match>>
    ) -> () {
        let candidates = sh.path_listing.borrow_mut().candidates(&query.0);
        let paths = candidates.into_iter().map(|candidate| match_of(&head, quote, candidate));
        let matches = first.0.into_iter().chain(paths).chain(last.0).collect();
        with_prompt(&sh, |prompt| prompt.set_found(Some(matches)))
    }
    /// Put the candidate `step` places on from the one chosen in the text.
    /// Nil when no candidates are found yet.
    fn cmdline_choose(_, sh, step: isize) -> Option<Read> {
        let names = sh.ex_names.borrow();
        with_prompt(&sh, |prompt| prompt.choose(step, &names))
    }
    /// The few words that the preview of the text says, and "error" when
    /// they say what is wrong.
    fn cmdline_note(_, sh, note: Option<String>, level: Option<String>) -> () {
        with_prompt(&sh, |prompt| prompt.set_note(note, level))
    }
    /// The keys that the kernel read in the prompt of the seat since the
    /// last call, in order: Lua keeps them with the keys of the command.
    fn cmdline_keys_take(_, sh) -> Vec<String> {
        let seat = sh.view_state.borrow().seat();
        Ok(sh.prompts.borrow_mut().get_mut(seat).map(Prompt::take_read_keys).unwrap_or_default())
    }
}
