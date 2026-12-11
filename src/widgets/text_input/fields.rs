use crate::state::State as Store;

use super::field::Field;

/*
 * what each text input holds, in the widget state store. it lives in the
 * shell's own scope rather than a window's: the text is set by name before
 * any window is drawn (TextInput::set_text), and the same name keeps its
 * text wherever it is shown.
 */
pub fn get(id: &str) -> Field {
    Store::find_in(0, id, |field: &Field| field.clone()).unwrap_or_default()
}

pub fn set(id: &str, field: Field) {
    Store::with_in(0, id, Field::default, |kept| *kept = field);
}
