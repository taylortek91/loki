use std::any::TypeId;
use std::collections::HashSet;
use std::time::Instant;

use smithay_client_toolkit::{
    reexports::protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
    session_lock::SessionLockSurface,
    shell::{
        WaylandSurface,
        wlr_layer::LayerSurface,
        xdg::{popup::Popup, window::Window as XdgWindow},
    },
};
use wayland_client::{
    QueueHandle,
    protocol::{wl_compositor::WlCompositor, wl_output::WlOutput, wl_surface::WlSurface},
};

use crate::graphics::Gpu;
use crate::input::{KeyFilter, KeyHandler, Pointer};
use crate::scale::ScaleFactor;
use crate::{InputArea, LayerWindow, Monitor, Widget, Window};

use super::{
    WaylandState,
    layer::{self, Settings},
    scale::Fractional,
};

/*
 * where a window is in its life on the compositor: it is hidden, it was shown
 * and waits for the compositor to say its size, or it is mapped and frames can
 * be drawn and presented. everything that shows, hides, resizes or draws a
 * window goes through here, so a stale configure can never map a hidden one.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapping {
    // the view does not show it, nothing is mapped
    Hidden,

    // shown to the compositor with a commit and no buffer, waiting for the configure
    Waiting,

    // the compositor gave a size, frames are drawn and presented
    Mapped,
}

impl Mapping {
    // the view says the window should show
    pub fn shown(self) -> Self {
        match self {
            Mapping::Hidden => Mapping::Waiting,

            // shown again while already out: nothing to wait for
            other => other,
        }
    }

    pub fn hidden(self) -> Self {
        Mapping::Hidden
    }

    // the compositor configured a size; only a window waiting for one is mapped by it
    pub fn configured(self, width: u32, height: u32) -> Self {
        if self == Mapping::Waiting && width > 0 && height > 0 {
            return Mapping::Mapped;
        }

        self
    }

    pub fn is_mapped(self) -> bool {
        self == Mapping::Mapped
    }

    pub fn is_hidden(self) -> bool {
        self == Mapping::Hidden
    }
}

// one surface on screen, with everything it needs to draw and take input
pub struct OpenWindow {
    pub view: View,

    // only windows made per monitor are tied to one, the rest let the compositor choose
    pub output: Option<WlOutput>,

    // the input region last sent, so only a real change is sent again
    pub input_region: Option<Vec<InputArea>>,

    // frames left to retry after being shown, before the window draws again on its own
    pub retries: u8,

    // hidden, waiting for a configure, or mapped
    pub mapping: Mapping,

    // the background blur region last sent, in surface pixels
    pub blur: Option<Vec<InputArea>>,

    // asks the compositor to blur behind this surface, none when it lacks the protocol
    pub background_effect: Option<ExtBackgroundEffectSurfaceV1>,

    pub width: u32,
    pub height: u32,

    pub scale: f32,

    pub scale_factor: ScaleFactor,

    pub frame_requested: bool,

    // when the last frame started drawing, for LOKI_FRAMES
    pub last_frame: Option<Instant>,

    // the services the last view read, a change to any of them draws the window again
    pub reads: HashSet<TypeId>,

    // both come from the last drawn view, so input matches what is on screen
    pub pointer: Pointer,
    pub on_key: Option<KeyHandler>,
    pub on_key_before: Option<KeyFilter>,

    // the gpu draws into the surface, so it has to go first when both are dropped
    pub gpu: Gpu,

    // none at whole scales; dropped before the role, since it belongs to its surface
    pub fractional: Option<Fractional>,

    pub role: Role,

    // kept to make input regions, which come from the compositor
    pub compositor: WlCompositor,

    pub qh: QueueHandle<WaylandState>,
}

// what a window is to the compositor: a layer like a bar, one screen of the session lock, or a normal window
pub enum Role {
    Layer {
        surface: LayerSurface,

        // what the compositor was last told, so only a real change is sent again
        settings: Settings,
    },

    Lock(SessionLockSurface),

    Normal {
        window: XdgWindow,

        // the size it opened at, kept for as long as the compositor leaves the size to it
        size: (u32, u32),
    },

    // a menu-like surface tied to the window it hangs from, dismissed by the compositor
    Popup {
        popup: Popup,

        // the size it opened at, kept for as long as the compositor leaves the size to it
        size: (u32, u32),
    },
}

// what a window runs on every redraw to find out what it shows
pub enum View {
    Plain(fn() -> LayerWindow),

    // the monitor is replaced when the compositor reports a change to it
    Monitor(fn(&Monitor) -> LayerWindow, Monitor),

    // the name tells it apart from other normal windows
    Normal(&'static str, fn() -> Window),
}

// what a view gave back
pub enum Content {
    Layer(LayerWindow),

    Normal(Window),
}

impl OpenWindow {
    // a size of 0 leaves the choice to the window, which then keeps the size it asked for
    pub fn resize(&mut self, width: u32, height: u32) {
        /*
         * a configure for a hidden window is the answer to a commit from before
         * it hid: taking its size would leave the window with a size it never
         * showed at, so it is dropped and the next show asks for a new one
         */
        if self.mapping.is_hidden() {
            return;
        }

        let (asked_width, asked_height) = self.asked_size();

        self.width = match width {
            0 => asked_width,
            width => width,
        };

        self.height = match height {
            0 => asked_height,
            height => height,
        };

        self.mapping = self.mapping.configured(self.width, self.height);

        self.redraw();
    }

    fn asked_size(&self) -> (u32, u32) {
        match &self.role {
            Role::Layer { settings, .. } => {
                let width = layer::to_pixels(settings.width, self.scale_factor);
                let height = layer::to_pixels(settings.height, self.scale_factor);

                (width, height)
            }

            Role::Normal { size, .. } => *size,

            Role::Popup { size, .. } => *size,

            // the compositor always gives a lock screen its monitor's size
            Role::Lock(_) => (0, 0),
        }
    }
}

impl Role {
    pub fn wl_surface(&self) -> &WlSurface {
        match self {
            Role::Layer { surface, .. } => surface.wl_surface(),
            Role::Lock(lock_surface) => lock_surface.wl_surface(),
            Role::Normal { window, .. } => window.wl_surface(),

            Role::Popup { popup, .. } => popup.wl_surface(),
        }
    }

    pub fn commit(&self) {
        self.wl_surface().commit();
    }
}

impl View {
    pub fn run(&self) -> Content {
        match self {
            View::Plain(view) => Content::Layer(view()),
            View::Monitor(view, monitor) => Content::Layer(view(monitor)),
            View::Normal(_, view) => Content::Normal(view()),
        }
    }

    pub fn shows(&self, name: &str) -> bool {
        let View::Normal(shown, _) = self else {
            return false;
        };

        *shown == name
    }
}

impl Content {
    // the name LOKI_FRAMES logs the window under
    pub fn name(&self) -> &'static str {
        match self {
            Content::Layer(window) => window.namespace,
            Content::Normal(_) => "normal",
        }
    }

    // the widgets and the key handlers, drawn and used the same way by every kind of window
    pub fn into_parts(
        self,
    ) -> (
        Option<Box<dyn Widget>>,
        Option<KeyHandler>,
        Option<KeyFilter>,
    ) {
        match self {
            Content::Layer(window) => (window.root, window.on_key, window.on_key_before),
            Content::Normal(window) => (window.root, window.on_key, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Mapping;

    #[test]
    fn showing_waits_for_a_configure_and_hiding_goes_back() {
        let hidden = Mapping::Hidden;

        let waiting = hidden.shown();
        assert_eq!(waiting, Mapping::Waiting);

        // a size of nothing is not a configure that can be drawn at
        assert_eq!(waiting.configured(0, 0), Mapping::Waiting);
        assert_eq!(waiting.configured(0, 200), Mapping::Waiting);

        let mapped = waiting.configured(300, 200);
        assert_eq!(mapped, Mapping::Mapped);

        // shown again while out changes nothing
        assert_eq!(mapped.shown(), Mapping::Mapped);

        assert_eq!(mapped.hidden(), Mapping::Hidden);
    }

    #[test]
    fn a_configure_for_a_hidden_window_does_not_map_it() {
        // the answer to a commit from before the window hid still arrives after it
        assert_eq!(Mapping::Hidden.configured(300, 200), Mapping::Hidden);
    }
}
