//! `paw.api`: the piano roll in the kernel. The view state of each of
//! its windows (`crate::view_state::RollWindow`), which
//! `paw.views.pianoroll` reads and writes through `paw.view_state`.

use crate::view_state::{RollWindow, WindowId};

use super::typed::{Data, Many};

functions! {
    /// The view state of the window `window` of the piano roll in the
    /// seat: `clip` (the active clip), `edited` (the clips edited with
    /// it), `pitch`, `tick` and `want` of the cursor, `scroll` (the beat
    /// at the left edge, from the start of the active clip), `top` (the
    /// pitch of the top row), `folds` (of the rows of pitch) and `look`.
    /// Window 0 is the roll while no window shows it.
    fn roll_window(_, sh, window: WindowId) -> RollWindow {
        Ok(sh.view_state.borrow().roll(window).clone())
    }
    /// Give the window `window` of the piano roll the view state `state`.
    /// It is no undo step. Gives `view_revision` before and after it.
    fn roll_window_set(_, sh, window: WindowId, state: Data<RollWindow>) -> Many<(u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_roll(window, state.0);
        Ok(Many((before, states.view_revision())))
    }
    /// Give the window `to` of the piano roll the view state of the window
    /// `from`: a split starts where its window is.
    fn roll_window_copy(_, sh, from: WindowId, to: WindowId) -> () {
        sh.view_state.borrow_mut().copy_roll(from, to);
        Ok(())
    }
    /// Forget the view state of the window `window` of the piano roll,
    /// which closed.
    fn roll_window_forget(_, sh, window: WindowId) -> () {
        sh.view_state.borrow_mut().forget_roll(window);
        Ok(())
    }
}
