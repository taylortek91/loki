use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::Key;

use super::KeyHandler;

/// runs for a focused widget's keys; return true when the key was used.
pub type FocusKeyHandler = Rc<dyn Fn(Key) -> bool>;

// the text input that typed keys go to, and what it does with them
struct Focus {
    window: u32,
    id: String,
    on_key: KeyHandler,
}

// one stop in the keyboard focus order, rebuilt with every frame
#[derive(Clone)]
pub(crate) enum Entry {
    Widget {
        id: String,
        activate: Option<Rc<dyn Fn()>>,
        on_key: Option<FocusKeyHandler>,
    },
    Text {
        id: String,
        on_key: KeyHandler,
    },
}

impl Entry {
    pub(crate) fn widget(
        id: String,
        activate: Option<Rc<dyn Fn()>>,
        on_key: Option<FocusKeyHandler>,
    ) -> Self {
        Entry::Widget {
            id,
            activate,
            on_key,
        }
    }

    pub(crate) fn text(id: String, on_key: KeyHandler) -> Self {
        Entry::Text { id, on_key }
    }

    pub(crate) fn id(&self) -> &str {
        match self {
            Entry::Widget { id, .. } | Entry::Text { id, .. } => id,
        }
    }
}

thread_local! {
    // only one text input takes keys at a time
    static FOCUS: RefCell<Option<Focus>> = const { RefCell::new(None) };

    // the window being drawn right now, so a text input knows which window it is in
    static DRAWING: Cell<u32> = const { Cell::new(0) };

    // the focus order of each window, from its last drawn frame
    static ORDER: RefCell<HashMap<u32, Vec<Entry>>> = RefCell::new(HashMap::new());

    // the focused custom widget in each window; text focus lives in FOCUS above
    static WIDGET_FOCUS: RefCell<HashMap<u32, String>> = RefCell::new(HashMap::new());

    // inputs asking for focus with `.focused()` have started focused once
    static INITIAL_FOCUS: RefCell<HashSet<(u32, String)>> = RefCell::new(HashSet::new());

    // true while a window is running its view or building its frame
    static IN_FRAME: Cell<bool> = const { Cell::new(false) };
}

// marks the duration of one frame, resetting the drawing scope when it ends
pub(crate) fn frame_scope() -> FrameScope {
    IN_FRAME.set(true);

    FrameScope
}

pub(crate) struct FrameScope;

impl Drop for FrameScope {
    fn drop(&mut self) {
        IN_FRAME.set(false);
        DRAWING.set(0);
    }
}

pub(crate) fn in_frame() -> bool {
    IN_FRAME.get()
}

// called before drawing a window's widgets
pub fn start_drawing(window: u32) {
    DRAWING.set(window);
}

pub fn drawing() -> u32 {
    DRAWING.get()
}

pub fn set(window: u32, id: String, on_key: KeyHandler) {
    WIDGET_FOCUS.with_borrow_mut(|focused| {
        focused.remove(&window);
    });
    FOCUS.set(Some(Focus { window, id, on_key }));
}

pub fn clear() {
    FOCUS.set(None);
}

/// Forget both text and widget focus for a window that lost keyboard focus.
pub fn clear_window(window: u32) {
    FOCUS.with_borrow_mut(|focus| {
        if matches!(focus, Some(focus) if focus.window == window) {
            *focus = None;
        }
    });
    WIDGET_FOCUS.with_borrow_mut(|focused| {
        focused.remove(&window);
    });
    ORDER.with_borrow_mut(|order| {
        order.remove(&window);
    });
}

/// Forget everything about a window that closed, including one-shot autofocus.
pub fn forget_window(window: u32) {
    clear_window(window);

    INITIAL_FOCUS.with_borrow_mut(|initial| {
        initial.retain(|(w, _)| *w != window);
    });
}

pub fn has(id: &str) -> bool {
    FOCUS.with_borrow(|focus| matches!(focus, Some(focus) if focus.id == id))
}

pub(crate) fn has_in(window: u32, id: &str) -> bool {
    FOCUS.with_borrow(
        |focus| matches!(focus, Some(focus) if focus.window == window && focus.id == id),
    )
}

/// True when the named text input currently owns keyboard input.
pub fn text_focused(id: &str) -> bool {
    has(id)
}

pub(crate) fn text_focused_in(window: u32, id: &str) -> bool {
    focused_text(window).as_deref() == Some(id)
}

// text focus for one window, regardless of which input has it
fn focused_text(window: u32) -> Option<String> {
    FOCUS.with_borrow(|focus| match focus {
        Some(focus) if focus.window == window => Some(focus.id.clone()),
        _ => None,
    })
}

// keeps a focused input's handler current without stealing widget focus
pub(crate) fn refresh(window: u32, id: &str, on_key: KeyHandler) {
    FOCUS.with_borrow_mut(|focus| {
        if let Some(current) = focus.as_mut()
            && current.window == window
            && current.id == id
        {
            current.on_key = on_key;
        }
    });
}

// `.focused()` claims keyboard focus the first time the input is drawn in a window
pub(crate) fn focus_once(window: u32, id: &str, on_key: KeyHandler) {
    let key = (window, String::from(id));

    let first = INITIAL_FOCUS.with_borrow_mut(|initial| initial.insert(key));

    if first {
        set(window, String::from(id), on_key);
    }
}

/// Commit the focus order from the frame's targets.  Targets clipped inside a
/// ScrollArea still take part so keyboard users can Tab to off-screen controls
/// (the ScrollArea scrolls them into view next frame).  A focused widget that
/// no longer exists drops its focus so keys are not swallowed by a hidden one.
pub(crate) fn set_order(window: u32, targets: &[crate::input::Target]) {
    let entries: Vec<Entry> = targets
        .iter()
        .filter_map(|target| target.focus.clone())
        .collect();
    let widget_still_exists = WIDGET_FOCUS.with_borrow(|focused| {
        focused.get(&window).is_none_or(|id| {
            entries
                .iter()
                .any(|entry| matches!(entry, Entry::Widget { .. }) && entry.id() == id)
        })
    });
    if !widget_still_exists {
        WIDGET_FOCUS.with_borrow_mut(|focused| {
            focused.remove(&window);
        });
    }

    let focused = focused_text(window);
    let text_still_exists = focused.as_deref().is_none_or(|id| {
        targets
            .iter()
            .any(|target| target.text_input.as_deref() == Some(id))
    });
    if !text_still_exists {
        FOCUS.with_borrow_mut(|focus| {
            if matches!(focus, Some(focus) if focus.window == window) {
                *focus = None;
            }
        });
    }

    ORDER.with_borrow_mut(|order| {
        order.insert(window, entries);
    });
}

/// Give keyboard focus to a custom widget in this window (used by clicks and Tab).
pub fn focus_widget(window: u32, id: &str) {
    FOCUS.with_borrow_mut(|focus| {
        if matches!(focus, Some(focus) if focus.window == window) {
            *focus = None;
        }
    });
    WIDGET_FOCUS.with_borrow_mut(|focused| {
        focused.insert(window, id.to_string());
    });
}

#[cfg(feature = "testing")]
pub fn focused_widget(window: u32) -> Option<String> {
    WIDGET_FOCUS.with_borrow(|focused| focused.get(&window).cloned())
}

/// True when this focus entry is the widget/text input that currently owns focus.
pub fn entry_focused(window: u32, entry: &Entry) -> bool {
    match entry {
        Entry::Widget { id, .. } => is_widget_focused(window, id),
        Entry::Text { id, .. } => text_focused_in(window, id),
    }
}

pub fn is_widget_focused(window: u32, id: &str) -> bool {
    WIDGET_FOCUS.with_borrow(|focused| focused.get(&window).is_some_and(|focused| focused == id))
}

fn focus_entry(window: u32, entry: &Entry) {
    match entry {
        Entry::Widget { id, .. } => focus_widget(window, id),
        Entry::Text { id, on_key } => set(window, id.clone(), on_key.clone()),
    }
}

/// Route a key to the focused widget or move widget/text focus with Tab.
/// Returns true when the key was consumed and should not reach the window.
pub fn key(window: u32, key: Key) -> bool {
    let entries = ORDER.with_borrow(|order| order.get(&window).cloned().unwrap_or_default());

    if matches!(key, Key::Tab | Key::BackTab) && !entries.is_empty() {
        let widget = WIDGET_FOCUS.with_borrow(|focused| focused.get(&window).cloned());
        let text = focused_text(window);
        let current = entries.iter().position(|entry| {
            let id = entry.id();
            match entry {
                Entry::Widget { .. } => widget.as_deref() == Some(id),
                Entry::Text { .. } => text.as_deref() == Some(id),
            }
        });
        let next = match (key, current) {
            (Key::BackTab, Some(index)) => (index + entries.len() - 1) % entries.len(),
            (Key::BackTab, None) => entries.len() - 1,
            (_, Some(index)) => (index + 1) % entries.len(),
            (_, None) => 0,
        };
        focus_entry(window, &entries[next]);
        return true;
    }

    let Some(widget) = WIDGET_FOCUS.with_borrow(|focused| focused.get(&window).cloned()) else {
        return false;
    };
    let Some(Entry::Widget {
        activate, on_key, ..
    }) = entries
        .iter()
        .find(|entry| matches!(entry, Entry::Widget { .. }) && entry.id() == widget)
    else {
        return false;
    };

    if let Some(on_key) = on_key
        && on_key(key)
    {
        return true;
    }

    if matches!(key, Key::Enter | Key::Space)
        && let Some(activate) = activate
    {
        activate();
        return true;
    }

    false
}

// returns whether a text input took the key
pub fn send(window: u32, key: Key) -> bool {
    // a text input has no use for these, so they go on to the window's on_key
    if matches!(
        key,
        Key::Up | Key::Down | Key::Tab | Key::BackTab | Key::Other
    ) {
        return false;
    }

    // copied out first, so the handler is free to change the focus itself
    let on_key = FOCUS.with_borrow(|focus| {
        focus
            .as_ref()
            .filter(|focus| {
                focus.window == window && !WIDGET_FOCUS.with_borrow(|f| f.contains_key(&window))
            })
            .map(|focus| focus.on_key.clone())
    });

    let Some(on_key) = on_key else {
        return false;
    };

    on_key(key);

    // escape leaves the input and still reaches the window, which may want to close
    key != Key::Escape
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    use crate::frame::build;
    use crate::graphics::Area;
    use crate::scale::ScaleFactor;
    use crate::{Button, Column, Parent, Rectangle, ScrollArea, TextInput, Widget};

    fn render(root: &dyn Widget, window: u32) -> crate::frame::Frame {
        start_drawing(window);
        build(root, 200, 200, 1.0, ScaleFactor::default())
    }

    #[test]
    fn tab_and_back_tab_cycle_focus_and_enter_space_activate() {
        let clicks = Rc::new(RefCell::new(Vec::new()));
        let button = |id: &str, clicks: Rc<RefCell<Vec<String>>>| {
            let id = id.to_string();
            Rectangle::new()
                .width(50.0)
                .height(20.0)
                .id(id.clone())
                .focusable()
                .on_click(move |button: Button| {
                    if button == Button::Left {
                        clicks.borrow_mut().push(id.clone());
                    }
                })
        };
        let root = Column::new(vec![
            Box::new(button("first", clicks.clone())),
            Box::new(button("second", clicks.clone())),
        ])
        .width(Parent);
        let _frame = render(&root, 901);

        assert!(key(901, Key::Tab));
        assert!(is_widget_focused(901, "first"));
        assert!(key(901, Key::Enter));
        assert_eq!(*clicks.borrow(), vec!["first"]);

        assert!(key(901, Key::Tab));
        assert!(is_widget_focused(901, "second"));
        assert!(key(901, Key::Space));
        assert_eq!(*clicks.borrow(), vec!["first", "second"]);

        assert!(key(901, Key::BackTab));
        assert!(is_widget_focused(901, "first"));
        assert!(key(901, Key::BackTab));
        assert!(is_widget_focused(901, "second"));
        clear_window(901);
    }

    #[test]
    fn focused_widget_key_handler_can_consume_arrows_before_activation() {
        let keys = Rc::new(RefCell::new(Vec::new()));
        let clicks = Rc::new(RefCell::new(0usize));
        let root = Rectangle::new()
            .width(60.0)
            .height(20.0)
            .id("slider")
            .focusable()
            .on_focus_key({
                let keys = keys.clone();
                move |key| {
                    if matches!(key, Key::Left | Key::Right) {
                        keys.borrow_mut().push(key);
                        true
                    } else {
                        false
                    }
                }
            })
            .on_click({
                let clicks = clicks.clone();
                move |_| *clicks.borrow_mut() += 1
            });
        let _frame = render(&root, 902);
        assert!(key(902, Key::Tab));
        assert!(key(902, Key::Right));
        assert!(key(902, Key::Left));
        assert!(keys.borrow().contains(&Key::Right));
        assert_eq!(*clicks.borrow(), 0);
        assert!(key(902, Key::Enter));
        assert_eq!(*clicks.borrow(), 1);
        clear_window(902);
    }

    #[test]
    fn tab_order_includes_text_inputs_and_skips_scrolled_out_widgets() {
        let changes = Rc::new(RefCell::new(Vec::new()));
        let input = TextInput::new("focus-test-field")
            .width(100.0)
            .focusable()
            .on_change({
                let changes = changes.clone();
                move |text| changes.borrow_mut().push(text)
            });
        let root = Column::new(vec![
            Box::new(
                Rectangle::new()
                    .width(50.0)
                    .height(20.0)
                    .id("rect")
                    .focusable()
                    .on_click(|_| {}),
            ),
            Box::new(Rectangle::new().width(100.0).height(20.0).child(input)),
        ])
        .width(Parent);
        let _frame = render(&root, 903);

        assert!(key(903, Key::Tab));
        assert!(is_widget_focused(903, "rect"));
        assert!(!text_focused("focus-test-field"));
        assert!(key(903, Key::Tab));
        assert!(text_focused("focus-test-field"));
        assert!(send(903, Key::Character('a')));
        assert_eq!(*changes.borrow(), vec!["a"]);
        assert!(key(903, Key::Tab));
        assert!(is_widget_focused(903, "rect"));
        clear_window(903);

        // Only the visible row of a clipped scroll area participates in Tab order.
        let list = Column::new(vec![
            Box::new(
                Rectangle::new()
                    .width(100.0)
                    .height(50.0)
                    .id("visible")
                    .focusable()
                    .on_click(|_| {}),
            ),
            Box::new(
                Rectangle::new()
                    .width(100.0)
                    .height(50.0)
                    .id("hidden")
                    .focusable()
                    .on_click(|_| {}),
            ),
        ]);
        let scroll = ScrollArea::new("focus-test-scroll", list)
            .width(100.0)
            .height(50.0);
        let _frame = render(&scroll, 904);
        assert!(key(904, Key::Tab));
        assert!(is_widget_focused(904, "visible"));
        assert!(ScrollArea::offset("focus-test-scroll") == 0.0);
        assert!(key(904, Key::Tab));
        assert!(
            is_widget_focused(904, "hidden"),
            "off-screen row is reachable by Tab"
        );
        let _frame = render(&scroll, 904);
        assert!(
            ScrollArea::offset("focus-test-scroll") > 0.0,
            "focusing an off-screen row scrolls it into view"
        );
        clear_window(904);
    }

    #[test]
    fn explicit_focus_now_restores_focus_after_tab() {
        let root = |focus_now: bool| {
            let input = TextInput::new("refocus-target").focusable().focused();
            let input = if focus_now { input.focus_now() } else { input };
            Column::new(vec![
                Box::new(
                    Rectangle::new()
                        .width(50.0)
                        .height(20.0)
                        .id("other")
                        .focusable()
                        .on_click(|_| {}),
                ),
                Box::new(Rectangle::new().width(100.0).height(20.0).child(input)),
            ])
            .width(Parent)
        };

        let _frame = render(&root(false), 908);
        assert!(text_focused_in(908, "refocus-target"));
        assert!(key(908, Key::Tab));
        assert!(is_widget_focused(908, "other"));
        assert!(!text_focused_in(908, "refocus-target"));

        let _frame = render(&root(true), 908);
        assert!(
            text_focused_in(908, "refocus-target"),
            "focus_now must reclaim focus after one-shot focus was used"
        );
        clear_window(908);
    }

    #[test]
    fn focused_input_only_claims_focus_once() {
        let root = Column::new(vec![
            Box::new(
                Rectangle::new()
                    .width(50.0)
                    .height(20.0)
                    .id("other")
                    .focusable()
                    .on_click(|_| {}),
            ),
            Box::new(
                Rectangle::new()
                    .width(100.0)
                    .height(20.0)
                    .child(TextInput::new("shot").focusable().focused()),
            ),
        ])
        .width(Parent);

        let _frame = render(&root, 906);
        assert!(text_focused_in(906, "shot"));

        assert!(key(906, Key::Tab));
        assert!(is_widget_focused(906, "other"));

        // drawing again must not steal focus back from the widget the user moved to
        let _frame = render(&root, 906);
        assert!(is_widget_focused(906, "other"));
        assert!(!text_focused_in(906, "shot"));
        clear_window(906);
    }

    #[test]
    fn removing_focused_input_drops_text_focus() {
        let input = TextInput::new("vanish-field").on_change(|_| {});
        let with = Rectangle::new().width(100.0).height(20.0).child(input);
        let _frame = render(&with, 907);

        set(907, String::from("vanish-field"), Rc::new(|_| {}));
        assert!(text_focused_in(907, "vanish-field"));

        let without = Rectangle::new().width(100.0).height(20.0);
        let _frame = render(&without, 907);
        assert!(!has_in(907, "vanish-field"));
        assert!(!send(907, Key::Character('a')));
        clear_window(907);
    }

    #[test]
    fn focusable_widget_without_click_still_takes_focus() {
        let root = Rectangle::new()
            .width(10.0)
            .height(10.0)
            .id("bare")
            .focusable()
            .on_drag(|_| {});
        let _frame = render(&root, 905);
        let _ = Area::new(0.0, 0.0, 0.0, 0.0);
        assert!(key(905, Key::Tab));
        assert!(is_widget_focused(905, "bare"));
        clear_window(905);
    }
}
