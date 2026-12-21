#![allow(missing_docs)]

//! Test helpers for crates that build their UI on loki.
//!
//! Enable the `testing` feature and use these to build a window's frame and
//! drive it with a synthetic pointer without a compositor.

pub use crate::frame::Frame;
pub use crate::graphics::Area;
pub use crate::input::{Pointer, Target};
pub use crate::layer_window::{InputArea, Layer, WindowSize, Zone};

use crate::frame::build;
use crate::scale::ScaleFactor;
use crate::{LayerWindow, Widget, Window};

/// Build the frame of a layer window at a logical size.
pub fn layer_frame(window: &LayerWindow, width: u32, height: u32) -> Frame {
    let root = window.root.as_deref().expect("layer window has a child");
    build(root, width, height, 1.0, ScaleFactor::default())
}

/// Build the frame of a normal window at a logical size.
pub fn window_frame(window: &Window, width: u32, height: u32) -> Frame {
    let root = window.root.as_deref().expect("window has a child");
    build(root, width, height, 1.0, ScaleFactor::default())
}

/// The root widget of a layer window, for inspecting it directly.
pub fn layer_root(window: &LayerWindow) -> Option<&dyn Widget> {
    window.root.as_deref()
}

/// The root widget of a normal window, for inspecting it directly.
pub fn window_root(window: &Window) -> Option<&dyn Widget> {
    window.root.as_deref()
}

pub fn layer_size(window: &LayerWindow) -> (WindowSize, WindowSize) {
    (window.width, window.height)
}

pub fn layer_visible(window: &LayerWindow) -> bool {
    window.visible
}

pub fn layer_input_region(window: &LayerWindow) -> Option<Vec<InputArea>> {
    window.input_region.clone()
}

pub fn layer_zone(window: &LayerWindow) -> Zone {
    window.zone
}

pub fn layer_namespace(window: &LayerWindow) -> &'static str {
    window.namespace
}

pub fn layer_layer(window: &LayerWindow) -> Layer {
    window.layer
}

pub fn layer_blur(window: &LayerWindow) -> Option<Vec<InputArea>> {
    match &window.blur {
        Some(crate::layer_window::BackgroundBlur::Full) => None,
        Some(crate::layer_window::BackgroundBlur::Region(areas)) => Some(areas.clone()),
        None => Some(Vec::new()),
    }
}

/// Send a key to a layer window's on_key handler, if it has one.
pub fn layer_key(window: &LayerWindow, key: crate::Key) -> bool {
    let Some(handler) = &window.on_key else {
        return false;
    };
    handler(key);
    true
}

/// Send a key to a normal window's on_key handler, if it has one.
pub fn window_key(window: &Window, key: crate::Key) -> bool {
    let Some(handler) = &window.on_key else {
        return false;
    };
    handler(key);
    true
}

pub fn window_size(window: &Window) -> (f32, f32) {
    (window.width, window.height)
}

pub fn window_title(window: &Window) -> &str {
    &window.title
}

/// Route a key to the focused widget / Tab order for the synthetic window 0
/// (after building a frame with `window_frame` or `layer_frame`).
pub fn focus_key(key: crate::Key) -> bool {
    crate::input::focus::key(0, key)
}

/// Route a key to the built-in `TextInput` focus of the synthetic window 0.
pub fn text_key(key: crate::Key) -> bool {
    crate::input::focus::send(0, key)
}

/// Route a key the way a focused window does: the pre-input filter first,
/// then widget/Tab focus, then the focused text input, then the window's on_key.
pub fn layer_key_full(window: &LayerWindow, key: crate::Key) -> bool {
    if let Some(filter) = &window.on_key_before
        && filter(key)
    {
        return true;
    }
    if crate::input::focus::key(0, key) {
        return true;
    }
    if crate::input::focus::send(0, key) {
        return true;
    }
    if let Some(handler) = &window.on_key {
        handler(key);
        return true;
    }
    false
}

/// The id of the focused custom widget in the synthetic window 0.
pub fn focused_widget() -> Option<String> {
    crate::input::focus::focused_widget(0)
}

/// Whether a text input with this id currently has focus.
pub fn text_input_focused(id: &str) -> bool {
    crate::input::focus::text_focused(id)
}

/// The current text held by a `TextInput` with this id.
pub fn text_input_text(id: &str) -> String {
    crate::widgets::TextInput::text_for_test(id)
}
