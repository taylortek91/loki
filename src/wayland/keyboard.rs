use smithay_client_toolkit::seat::keyboard::{
    KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers,
};
use wayland_client::{
    Connection, Proxy, QueueHandle,
    protocol::{wl_keyboard::WlKeyboard, wl_surface::WlSurface},
};

use crate::Key;
use crate::input::focus;

use super::WaylandState;

impl KeyboardHandler for WaylandState {
    // keys only say which keyboard they came from, so the focused window is kept here
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        surface: &WlSurface,
        serial: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.keyboard_focus = Some(surface.clone());
        self.last_input_serial = serial;
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        surface: &WlSurface,
        _: u32,
    ) {
        self.keyboard_focus = None;

        // keys stop arriving, so no text input or focused widget stays active
        let window = surface.id().protocol_id();
        focus::clear_window(window);

        self.request_frame_on(surface);
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        self.last_input_serial = serial;

        let Some(surface) = self.keyboard_focus.clone() else {
            return;
        };

        let window = surface.id().protocol_id();
        let key = to_key(&event, &self.modifiers);

        /*
         * the key belongs to this window, so handlers find the widget state kept
         * under their names the same way drawing does
         */
        let before = focus::drawing();
        focus::start_drawing(window);

        // a window may intercept keys before focused widgets and text inputs see them
        let intercepted = self
            .window(&surface)
            .and_then(|open| open.on_key_before.clone())
            .is_some_and(|handler| handler(key));
        if intercepted {
            focus::start_drawing(before);

            self.request_frame_on(&surface);

            return;
        }

        // Tab moves widget/text focus; focused widgets take their own keys
        if focus::key(window, key) {
            focus::start_drawing(before);

            self.request_frame_on(&surface);

            return;
        }

        // a focused text input takes the key before the window's on_key sees it
        if focus::send(window, key) {
            focus::start_drawing(before);

            self.request_frame_on(&surface);

            return;
        }

        let Some(open) = self.window(&surface) else {
            focus::start_drawing(before);

            return;
        };

        let Some(on_key) = &open.on_key else {
            focus::start_drawing(before);

            return;
        };

        on_key(key);

        focus::start_drawing(before);

        // a service the handler changed wakes its own readers, this window redraws for the rest
        self.request_frame_on(&surface);
    }

    // only sent to keyboards made with key repeat, which this one is not
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.modifiers = modifiers;
    }
}

fn to_key(event: &KeyEvent, modifiers: &Modifiers) -> Key {
    match event.keysym {
        Keysym::Return | Keysym::KP_Enter => Key::Enter,
        Keysym::Escape => Key::Escape,
        Keysym::Tab | Keysym::ISO_Left_Tab
            if modifiers.shift || event.keysym == Keysym::ISO_Left_Tab =>
        {
            Key::BackTab
        }
        Keysym::Tab => Key::Tab,
        Keysym::BackSpace => Key::Backspace,
        Keysym::space => Key::Space,
        Keysym::Up => Key::Up,
        Keysym::Down => Key::Down,
        Keysym::Left => Key::Left,
        Keysym::Right => Key::Right,
        Keysym::Home => Key::Home,
        Keysym::End => Key::End,
        _ => character(event),
    }
}

// the text a key types already has shift and the keyboard layout applied
fn character(event: &KeyEvent) -> Key {
    let Some(text) = &event.utf8 else {
        return Key::Other;
    };

    let mut letters = text.chars();

    // a key that types more than one character has no single letter to give
    let (Some(letter), None) = (letters.next(), letters.next()) else {
        return Key::Other;
    };

    // with ctrl held, keys type invisible control characters
    if letter.is_control() {
        return Key::Other;
    }

    Key::Character(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(keysym: Keysym) -> KeyEvent {
        KeyEvent {
            keysym,
            utf8: None,
            time: 0,
            raw_code: 0,
        }
    }

    #[test]
    fn shift_tab_maps_to_backtab() {
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(to_key(&event(Keysym::Tab), &shift), Key::BackTab);
        assert_eq!(
            to_key(&event(Keysym::ISO_Left_Tab), &Modifiers::default()),
            Key::BackTab
        );
        assert_eq!(to_key(&event(Keysym::Tab), &Modifiers::default()), Key::Tab);
    }
}
