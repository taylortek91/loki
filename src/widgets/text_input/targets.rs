use std::rc::Rc;

use crate::graphics::Area;
use crate::input::{Cursor, Handlers, KeyHandler, Target, focus};
use crate::{Button, Key};

use super::{TextHandler, TextInput, fields};

pub fn collect_targets(text_input: &TextInput, area: Area, targets: &mut Vec<Target>) {
    let id = text_input.id.clone();
    let on_key = key_handler(text_input);

    // clicks come after drawing, so the window is noted now
    let window = focus::drawing();

    let focus_entry = text_input
        .focusable
        .then(|| focus::Entry::text(id.clone(), on_key.clone()));

    // the handler holds this redraw's on_change and on_submit, so a focused input takes the new one
    if focus::has_in(window, &id) {
        focus::refresh(window, &id, on_key.clone());
    } else if text_input.focus_now {
        focus::set(window, id.clone(), on_key.clone());
    } else if text_input.focused {
        focus::focus_once(window, &id, on_key.clone());
    }

    let click_id = id.clone();

    let on_click = move |_: Button| {
        focus::set(window, click_id.clone(), on_key.clone());
    };

    let handlers = Handlers {
        click: Some(Rc::new(on_click)),
        cursor: Some(Cursor::Text),
        ..Handlers::default()
    };

    let mut target = Target::new(area, handlers);
    target.focus = focus_entry;
    target.text_input = Some(id);
    targets.push(target);
}

fn key_handler(text_input: &TextInput) -> KeyHandler {
    let id = text_input.id.clone();

    let on_change = text_input.on_change.clone();
    let on_submit = text_input.on_submit.clone();
    let password = text_input.password;

    let on_key = move |key: Key| match key {
        Key::Enter => submit(&id, on_submit.as_ref(), password),
        Key::Escape => focus::clear(),
        _ => edit(&id, key, on_change.as_ref()),
    };

    Rc::new(on_key)
}

fn submit(id: &str, on_submit: Option<&TextHandler>, password: bool) {
    let Some(on_submit) = on_submit else {
        return;
    };

    on_submit(fields::get(id).text);

    if password {
        TextInput::set_text(id, "")
    }
}

fn edit(id: &str, key: Key, on_change: Option<&TextHandler>) {
    let mut field = fields::get(id);

    let changed = field.apply(key);
    let text = field.text.clone();

    // stored before the handler runs, so it reads the new text
    fields::set(id, field);

    if !changed {
        return;
    }

    let Some(on_change) = on_change else {
        return;
    };

    on_change(text);
}
