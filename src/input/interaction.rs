use crate::state::{Scope, State as Store};

/*
 * how a widget reacts to the pointer: whether it is hovered, and whether it
 * is held down. kept in the widget state store, so it is per window and goes
 * away with the widget that owned it.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct State {
    pub hovered: bool,
    pub pressed: bool,
}

// what the widget drawn now under this name is, in the window being drawn.
// drawing counts as touching it, so hover and pressed survive while a redraw
// loop keeps drawing the widget
pub fn state(id: &str) -> State {
    Store::with(id, State::default, |state| *state)
}

// returns whether the look of the widget changes, so the window draws again
pub fn set_hovered(scope: Scope, id: &str, hovered: bool) -> bool {
    Store::with_in(scope, id, State::default, |state| {
        if state.hovered == hovered {
            return false;
        }

        state.hovered = hovered;

        true
    })
}

pub fn set_pressed(scope: Scope, id: &str, pressed: bool) -> bool {
    Store::with_in(scope, id, State::default, |state| {
        if state.pressed == pressed {
            return false;
        }

        state.pressed = pressed;

        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_survives_redraws_while_still_drawn() {
        crate::input::focus::start_drawing(908);
        Store::start_frame(908);

        assert!(set_hovered(908, "row", true));

        for _ in 0..3 {
            Store::start_frame(908);

            assert!(state("row").hovered);
        }

        crate::input::focus::start_drawing(0);
    }
}
