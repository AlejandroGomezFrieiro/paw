//! `paw.api`: the tool process of the Teal compiler (`crate::lang_tool`).

use crate::lang_tool::{LangAnswer, LangRequest};

use super::typed::{Data, Many};

functions! {
    /// Ask the tool process of the Teal compiler (`paw lang`) for
    /// `request`, and wait for its answer. The Lua state of paw never
    /// loads the compiler. The wait is outside the time limit of Lua; the
    /// process stops at its own bounds of memory and processor time. Gives
    /// the answer, or nil and a message for the user.
    fn lang_tool(_, sh, request: Data<LangRequest>) -> Many<(Option<LangAnswer>, Option<String>)> {
        let called = match &sh.env.program {
            Some(program) => {
                let _outside = crate::watchdog::outside();
                crate::lang_tool::call(program, &request.0)
            }
            None => Err("paw has no program to run the Teal compiler in".to_string()),
        };
        Ok(match called {
            Ok(answer) => Many((Some(answer), None)),
            Err(message) => Many((None, Some(message))),
        })
    }
}
