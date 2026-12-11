use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::Point;

/**
 * what the widget being dragged carries, and where the pointer is:
 * a widget puts a payload here when its drag starts, and the widget
 * it is dropped on reads it back. it is one drag at a time for the
 * whole shell, since only one pointer drags.
 */
pub struct Drag;

#[derive(Default)]
struct State {
    // the drag has started and not ended yet
    dragging: bool,

    // the drag was called off, so nothing accepts it
    cancelled: bool,

    // the last drag ended on a widget that took it
    dropped: bool,

    payload: Option<Rc<dyn Any>>,
    position: Option<Point>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

impl Drag {
    /**
     * the payload this drag carries, put here when the drag starts,
     * like in on_drag_start. anything at all can be dragged: a list
     * index, a path, a whole struct.
     */
    pub fn set(payload: impl Any) {
        STATE.with_borrow_mut(|state| {
            state.payload = Some(Rc::new(payload));
        });
    }

    /// the payload of the drag in progress, none when nothing is dragged
    /// or the payload is of another type
    pub fn get<T: Any>() -> Option<Rc<T>> {
        STATE.with_borrow(|state| {
            state
                .payload
                .clone()
                .and_then(|payload| Rc::downcast::<T>(payload).ok())
        })
    }

    /// a drag is in progress, drawing a ghost of what is dragged is wanted
    pub fn active() -> bool {
        STATE.with_borrow(|state| state.dragging && !state.cancelled)
    }

    /// where the pointer is, in the window the drag is in, for drawing the ghost there
    pub fn position() -> Option<Point> {
        STATE.with_borrow(|state| state.position)
    }

    /// the last drag ended on a widget that took it, read in on_drag_end to keep it
    pub fn dropped() -> bool {
        STATE.with_borrow(|state| state.dropped)
    }

    /**
     * calls the drag off: nothing accepts it from now on, and the widget
     * it came from is told it ended when the button is let go. bind it to
     * escape, and the drag stops as soon as the key is pressed.
     */
    pub fn cancel() {
        let changed = STATE.with_borrow_mut(|state| {
            if !state.dragging || state.cancelled {
                return false;
            }

            state.cancelled = true;
            state.payload = None;

            true
        });

        if changed {
            crate::changes::mark_all();
        }
    }

    // the button went down on a widget that drags
    pub(crate) fn begin() {
        STATE.with_borrow_mut(|state| {
            *state = State {
                dragging: true,
                ..State::default()
            };
        });
    }

    pub(crate) fn moved(position: Point) {
        STATE.with_borrow_mut(|state| {
            if state.dragging {
                state.position = Some(position);
            }
        });
    }

    pub(crate) fn cancelled() -> bool {
        STATE.with_borrow(|state| state.cancelled)
    }

    pub(crate) fn accept() {
        STATE.with_borrow_mut(|state| {
            state.dropped = true;
        });
    }

    // ends the drag, keeping dropped for the source's handler to read until the next one
    pub(crate) fn end() {
        STATE.with_borrow_mut(|state| {
            let dropped = state.dropped;

            *state = State {
                dropped,
                ..State::default()
            };
        });
    }
}
