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

// what the widget drawn now under this name is, in the window being drawn
pub fn state(id: &str) -> State {
    Store::find(id, |state: &State| *state).unwrap_or_default()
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
