use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;

use crate::input::focus;

/// Which window a piece of state belongs to, so a widget name used in two
/// windows is two pieces of state. 0 is outside any window.
pub type Scope = u32;

/*
 * what widgets keep between frames: the hover of a row, the open path of a
 * menu, the text of an input. an entry is named by its type and a name, so a
 * menu and a button may share a name, and it belongs to the window it was
 * made in. whatever a frame does not touch again is dropped, so state of
 * widgets that went away does not pile up.
 */
/// the place widgets keep what has to outlive a frame, see the module's docs.
pub struct State;

struct Entry {
    value: Box<dyn Any>,

    // the frame that last touched it, entries of older frames are dropped
    touched: u64,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    scope: Scope,
    kind: TypeId,
    name: String,
}

#[derive(Default)]
struct Store {
    entries: HashMap<Key, Entry>,

    // the frame each window is on, counted by start_frame
    frames: HashMap<Scope, u64>,
}

thread_local! {
    // one store per thread, like every window drawn on it
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

impl State {
    /// the window being drawn right now
    pub fn scope() -> Scope {
        focus::drawing()
    }

    /*
     * starts a frame for this window: an entry keeps one frame of grace, so
     * something touched by input between two frames, or by the frame just
     * drawn, survives, and state left by widgets of earlier frames is dropped
     */
    /// starts a frame for this window, dropping what earlier frames left untouched.
    pub fn start_frame(scope: Scope) {
        STORE.with_borrow_mut(|store| {
            let frame = store.frames.entry(scope).or_insert(0);
            *frame += 1;

            let frame = *frame;

            store
                .entries
                .retain(|key, entry| key.scope != scope || entry.touched + 1 >= frame);
        });
    }

    /// runs with the value kept under this name in the window being drawn, making it first if needed
    pub fn with<T: 'static, R>(
        name: &str,
        make: impl FnOnce() -> T,
        run: impl FnOnce(&mut T) -> R,
    ) -> R {
        Self::with_in(Self::scope(), name, make, run)
    }

    /// the same, in a window named by the caller, for input handlers that run outside drawing
    pub fn with_in<T: 'static, R>(
        scope: Scope,
        name: &str,
        make: impl FnOnce() -> T,
        run: impl FnOnce(&mut T) -> R,
    ) -> R {
        let key = Key {
            scope,
            kind: TypeId::of::<T>(),
            name: String::from(name),
        };

        let frame = STORE.with_borrow(|store| store.frames.get(&scope).copied().unwrap_or(0));

        // taken out while it runs, so the code inside can reach the state again
        let mut value = match take::<T>(&key) {
            Some(value) => value,
            None => make(),
        };

        let result = run(&mut value);

        STORE.with_borrow_mut(|store| {
            store.entries.insert(
                key,
                Entry {
                    value: Box::new(value),
                    touched: frame,
                },
            );
        });

        result
    }

    /// reads what is kept under this name, without making it
    pub fn find<T: 'static, R>(name: &str, read: impl FnOnce(&T) -> R) -> Option<R> {
        Self::find_in(Self::scope(), name, read)
    }

    /// reads what is kept under this name in this window, without making it.
    pub fn find_in<T: 'static, R>(
        scope: Scope,
        name: &str,
        read: impl FnOnce(&T) -> R,
    ) -> Option<R> {
        let key = Key {
            scope,
            kind: TypeId::of::<T>(),
            name: String::from(name),
        };

        // taken out while the caller runs, so a read can reach the store
        // again without holding a RefCell borrow across user code, and put
        // back even if the callback panics
        let entry = STORE.with_borrow_mut(|store| store.entries.remove(&key))?;

        let restore = Restore {
            key,
            entry: Some(entry),
        };

        let value = restore.entry.as_ref()?.value.downcast_ref::<T>()?;

        Some(read(value))
    }

    /// forgets everything kept for a window that closed.
    pub fn forget_scope(scope: Scope) {
        STORE.with_borrow_mut(|store| {
            store.entries.retain(|key, _| key.scope != scope);

            store.frames.remove(&scope);
        });
    }

    /// forgets what is kept under this name
    pub fn clear<T: 'static>(name: &str) {
        Self::clear_in::<T>(Self::scope(), name)
    }

    /// forgets what is kept under this name in this window.
    pub fn clear_in<T: 'static>(scope: Scope, name: &str) {
        let key = Key {
            scope,
            kind: TypeId::of::<T>(),
            name: String::from(name),
        };

        STORE.with_borrow_mut(|store| {
            store.entries.remove(&key);
        });
    }
}

fn take<T: 'static>(key: &Key) -> Option<T> {
    STORE.with_borrow_mut(|store| {
        let entry = store.entries.remove(key)?;

        entry.value.downcast::<T>().ok().map(|value| *value)
    })
}

struct Restore {
    key: Key,
    entry: Option<Entry>,
}

impl Drop for Restore {
    fn drop(&mut self) {
        let Some(entry) = self.entry.take() else {
            return;
        };

        STORE.with_borrow_mut(|store| {
            if !store.entries.contains_key(&self.key) {
                store.entries.insert(self.key.clone(), entry);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_values_between_calls() {
        State::with("count", || 0u32, |count| *count += 1);

        let seen = State::with(
            "count",
            || 0u32,
            |count| {
                *count += 1;
                *count
            },
        );

        assert_eq!(seen, 2);
    }

    #[test]
    fn the_type_is_part_of_the_name() {
        State::with("same", || 1u32, |_| {});

        State::with("same", || String::from("text"), |text| text.push('!'));

        assert_eq!(
            State::find("same", |text: &String| text.clone()),
            Some(String::from("text!"))
        );

        assert_eq!(State::find("same", |count: &u32| *count), Some(1));
    }

    #[test]
    fn windows_do_not_share_names() {
        State::with_in(1, "row", || 0u32, |row| *row = 5);
        State::with_in(2, "row", || 0u32, |row| *row = 9);

        assert_eq!(State::find_in(1, "row", |row: &u32| *row), Some(5));
        assert_eq!(State::find_in(2, "row", |row: &u32| *row), Some(9));
    }

    #[test]
    fn what_a_frame_does_not_touch_is_dropped() {
        State::start_frame(3);

        State::with_in(3, "kept", || 0u32, |_| {});
        State::with_in(3, "gone", || 0u32, |_| {});

        // the next frame touches only one of them, the other keeps one frame of grace
        State::start_frame(3);
        State::with_in(3, "kept", || 0u32, |_| {});

        assert!(State::find_in(3, "kept", |value: &u32| *value).is_some());
        assert!(State::find_in(3, "gone", |value: &u32| *value).is_some());

        // a frame later it is gone
        State::start_frame(3);

        assert!(State::find_in(3, "kept", |value: &u32| *value).is_some());
        assert!(State::find_in(3, "gone", |value: &u32| *value).is_none());
    }

    #[test]
    fn other_windows_keep_their_state() {
        State::start_frame(7);
        State::with_in(7, "mine", || 1u32, |_| {});

        // window 8 draws on its own, over and over
        for _ in 0..5 {
            State::start_frame(8);
        }

        assert!(State::find_in(7, "mine", |value: &u32| *value).is_some());
    }

    #[test]
    fn the_code_inside_can_reach_the_state_again() {
        // a menu drawing its rows, each row keeping state of its own
        let total = State::with(
            "menu",
            || 0u32,
            |menu| {
                *menu += 1;

                State::with("row", || 10u32, |row| *row) + *menu
            },
        );

        assert_eq!(total, 11);
    }

    #[test]
    fn forgetting_a_scope_drops_only_its_entries() {
        State::with_in(20, "closed", || 1u32, |_| {});
        State::with_in(21, "open", || 2u32, |_| {});

        State::forget_scope(20);

        assert!(State::find_in(20, "closed", |value: &u32| *value).is_none());
        assert_eq!(State::find_in(21, "open", |value: &u32| *value), Some(2));
    }

    #[test]
    fn a_find_can_reach_the_store_again() {
        State::with("outer", || String::from("value"), |_| {});

        let seen = State::find("outer", |outer: &String| {
            State::find("other", |_: &u32| 0);

            outer.clone()
        });

        assert_eq!(seen, Some(String::from("value")));
    }

    #[test]
    fn a_panicking_read_puts_the_entry_back() {
        State::with_in(30, "keep-on-panic", || 7u32, |_| {});

        let panicked = std::panic::catch_unwind(|| {
            State::find_in(30, "keep-on-panic", |_: &u32| -> () {
                panic!("reader failed");
            });
        });

        assert!(panicked.is_err());
        assert_eq!(
            State::find_in(30, "keep-on-panic", |value: &u32| *value),
            Some(7)
        );
    }

    #[test]
    fn clearing_forgets_it() {
        State::with("temp", || 5u32, |_| {});

        State::clear::<u32>("temp");

        assert!(State::find("temp", |value: &u32| *value).is_none());
    }
}
