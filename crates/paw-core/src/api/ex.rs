//! `paw.api`: the grammar of a command line (`crate::ex`). `paw.ex` and
//! `paw.commands` read a line with it, and find what its range names.

use crate::ex::{self, ExCommand, ExName, ExRange, ExWord};

use super::typed::{Data, Many};

functions! {
    /// The commands, for the reading and the completion of a line: a name
    /// of a command ends where the longest name that is a command ends
    /// (`co16` is `co` with `16`).
    fn ex_names_set(_, sh, names: Data<Vec<ExName>>) -> () {
        sh.ex_names.borrow_mut().set(names.0);
        Ok(())
    }
    /// The range at the byte `from` (from 1) of `line`, after the spaces
    /// there, as syntax. With `parts` false it reads no range of parts. Nil
    /// when no range starts there; a text when the syntax is wrong.
    fn ex_range(_, _sh, line: String, from: usize, parts: bool) -> Many<(Option<ExRange>, Option<String>)> {
        Ok(Many(match ex::range(&line, from, parts) {
            Ok(range) => (range, None),
            Err(error) => (None, Some(error.0)),
        }))
    }
    /// The command at the start of `rest`, the text of a line after its
    /// range: its name, its `!`, the count of `>` or `<`, the text after
    /// it, and the register that the text names. Nil when no name starts there; a text when the syntax is
    /// wrong.
    fn ex_command(_, sh, rest: String) -> Many<(Option<ExCommand>, Option<String>)> {
        Ok(Many(match ex::command(&rest, &sh.ex_names.borrow()) {
            Ok(command) => (command, None),
            Err(error) => (None, Some(error.0)),
        }))
    }
    /// The words of the arguments `text`: quoted text kept whole, and
    /// `key=value` as a named word.
    fn ex_words(_, _sh, text: String) -> Vec<ExWord> {
        Ok(ex::words(&text))
    }
}
