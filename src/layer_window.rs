//! windows that are not windows: bars, panels and other surfaces the compositor
//! keeps on a layer of its own.

use std::rc::Rc;

use crate::input::{KeyFilter, KeyHandler};
use crate::{Full, Key, Widget};

/// a surface on one of the compositor's layers, like a bar or a launcher.
pub struct LayerWindow {
    pub(crate) width: WindowSize,
    pub(crate) height: WindowSize,

    pub(crate) vertical: Vertical,
    pub(crate) horizontal: Horizontal,

    pub(crate) margin: Margin,
    pub(crate) layer: Layer,
    pub(crate) keyboard: Keyboard,
    pub(crate) zone: Zone,

    pub(crate) namespace: &'static str,

    pub(crate) visible: bool,

    // none means the whole window takes the pointer
    pub(crate) input_region: Option<Vec<InputArea>>,

    // what the compositor blurs behind the window, none for no blur
    pub(crate) blur: Option<BackgroundBlur>,

    pub(crate) root: Option<Box<dyn Widget>>,

    pub(crate) on_key: Option<KeyHandler>,

    pub(crate) on_key_before: Option<KeyFilter>,
}

/// the start of making a window: it needs a width next.
pub struct LayerWindowNeedsWidth;

/// a window with a width, waiting for its height.
pub struct LayerWindowNeedsHeight {
    pub(crate) width: WindowSize,
}

/// how big a window is along one side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowSize {
    /// as much as the compositor gives, the whole side.
    Full,

    /// this many logical pixels.
    Fixed(f32),
}

/// the edge a window is anchored to, or the middle.
#[allow(missing_docs)] // the names are the edges
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Vertical {
    Top,

    #[default]
    Middle,

    Bottom,
}

/// the edge a window is anchored to, or the middle.
#[allow(missing_docs)] // the names are the edges
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Horizontal {
    Left,

    #[default]
    Middle,

    Right,
}

/// the space between the window and the edges it is anchored to, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Margin {
    /// from the top edge.
    pub top: i32,
    /// from the right edge.
    pub right: i32,
    /// from the bottom edge.
    pub bottom: i32,
    /// from the left edge.
    pub left: i32,
}

/// which of the compositor's layers a window sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layer {
    /// under everything
    Background,

    /// under normal windows
    Bottom,

    /// above normal windows
    Top,

    /// above everything
    #[default]
    Overlay,
}

/// whether and when a window takes the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keyboard {
    /// never takes keyboard focus
    #[default]
    None,

    /// takes all keyboard input while open
    Exclusive,

    /// takes focus when clicked
    OnDemand,
}

/// whether a window reserves the space it covers, keeping other windows out of it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Zone {
    /// keeps other windows out of the edge the window sits on
    Reserve,

    /// reserves this many logical pixels instead of the window's full thickness
    ReserveExact(f32),

    /// reserves nothing, stays out of what others reserve
    #[default]
    Respect,

    /// reserves nothing, covers what others reserve
    Ignore,
}

/// what the compositor is asked to blur behind a window, for glass-like surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackgroundBlur {
    /// the whole window
    Full,

    /// only these areas, in the same coordinates as input_region
    Region(Vec<InputArea>),
}

/// a part of the window that takes pointer input, from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputArea {
    /// from the window's left edge.
    pub x: i32,
    /// from the window's top edge.
    pub y: i32,
    /// how far it reaches to the right.
    pub width: i32,
    /// how far it reaches down.
    pub height: i32,
}

impl LayerWindow {
    /// starts a window, which needs a width and then a height.
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> LayerWindowNeedsWidth {
        LayerWindowNeedsWidth
    }

    /// the top or bottom edge it is placed against, or the middle.
    pub fn anchor_vertical(mut self, vertical: Vertical) -> Self {
        self.vertical = vertical;

        self
    }

    /// the left or right edge it is placed against, or the middle.
    pub fn anchor_horizontal(mut self, horizontal: Horizontal) -> Self {
        self.horizontal = horizontal;

        self
    }

    /// the space kept from the edges it is anchored to.
    pub fn margin(mut self, margin: Margin) -> Self {
        self.margin = margin;

        self
    }

    /// which layer of the compositor it sits on.
    pub fn layer(mut self, layer: Layer) -> Self {
        self.layer = layer;

        self
    }

    /// whether and when it takes the keyboard.
    pub fn keyboard(mut self, keyboard: Keyboard) -> Self {
        self.keyboard = keyboard;

        self
    }

    /// whether it reserves the space it covers.
    pub fn space(mut self, zone: Zone) -> Self {
        self.zone = zone;

        self
    }

    /// the name compositors match rules on, like niri's layer-rule; only read when the window opens
    pub fn namespace(mut self, namespace: &'static str) -> Self {
        self.namespace = namespace;

        self
    }

    /// a hidden window keeps running and shows again once the view says so
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;

        self
    }

    /// only these areas take the pointer, everywhere else clicks go to the windows below
    pub fn input_region(mut self, areas: Vec<InputArea>) -> Self {
        self.input_region = Some(areas);

        self
    }

    /// no area takes the pointer, so every click goes to the windows below
    pub fn click_through(self) -> Self {
        self.input_region(Vec::new())
    }

    /*
     * asks the compositor to blur what is behind the window, for glass-like
     * surfaces; it needs a compositor with ext-background-effect-v1, and the
     * window's own fill has to be translucent for the blur to show
     */
    /// blurs behind the whole window, see [`BackgroundBlur`].
    pub fn background_blur(mut self) -> Self {
        self.blur = Some(BackgroundBlur::Full);

        self
    }

    /// only these areas are blurred, in the same coordinates as input_region
    pub fn background_blur_region(mut self, areas: Vec<InputArea>) -> Self {
        self.blur = Some(BackgroundBlur::Region(areas));

        self
    }

    /*
     * a window made for a Popup: it covers the screen so a click outside the
     * panel reaches it, and takes the keyboard so escape arrives. it starts
     * hidden, since a popup that grabbed the keyboard with nothing to show
     * would swallow every key: show it with visible()
     */
    /// a window made for a [`Popup`](crate::Popup), covered in its own docs.
    pub fn popup(child: impl Widget + 'static) -> Self {
        let mut window = LayerWindowNeedsHeight {
            width: WindowSize::Full,
        }
        .height(WindowSize::Full);

        window.layer = Layer::Overlay;
        window.keyboard = Keyboard::Exclusive;
        window.namespace = "loki-popup";
        window.visible = false;
        window.root = Some(Box::new(child));

        window
    }

    /// keys only arrive while the window has keyboard focus, see Keyboard
    pub fn on_key(mut self, handler: impl Fn(Key) + 'static) -> Self {
        self.on_key = Some(Rc::new(handler));

        self
    }

    /// runs on every key before focused widgets and text inputs; return true to consume it.
    pub fn on_key_before(mut self, handler: impl Fn(Key) -> bool + 'static) -> Self {
        self.on_key_before = Some(Rc::new(handler));

        self
    }

    /// what it shows.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.root = Some(Box::new(child));

        self
    }
}

impl LayerWindowNeedsWidth {
    pub fn width(self, width: impl Into<WindowSize>) -> LayerWindowNeedsHeight {
        LayerWindowNeedsHeight {
            width: width.into(),
        }
    }
}

impl LayerWindowNeedsHeight {
    pub fn height(self, height: impl Into<WindowSize>) -> LayerWindow {
        LayerWindow {
            width: self.width,
            height: height.into(),

            vertical: Vertical::default(),
            horizontal: Horizontal::default(),

            margin: Margin::default(),
            layer: Layer::default(),
            keyboard: Keyboard::default(),
            zone: Zone::default(),

            namespace: "loki",

            visible: true,

            input_region: None,

            blur: None,

            root: None,

            on_key: None,

            on_key_before: None,
        }
    }
}

impl From<f32> for WindowSize {
    fn from(pixels: f32) -> Self {
        Self::Fixed(pixels)
    }
}

impl From<Full> for WindowSize {
    fn from(_: Full) -> Self {
        Self::Full
    }
}
