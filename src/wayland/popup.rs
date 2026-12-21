use std::mem;
use std::sync::PoisonError;

use smithay_client_toolkit::reexports::protocols::xdg::shell::client::xdg_surface::XdgSurface;
use smithay_client_toolkit::{
    reexports::protocols::xdg::shell::client::xdg_positioner::{
        Anchor, ConstraintAdjustment, Gravity,
    },
    shell::xdg::{
        XdgPositioner,
        popup::{ConfigureKind, Popup, PopupConfigure, PopupHandler},
    },
};
use wayland_client::{Connection, Proxy, QueueHandle};

use crate::Window;
use crate::window::POPUPS;

use super::{
    WaylandState,
    surface::{Role, View},
};

// what a popup can hang from
enum Parent {
    // a bar or another layer surface, which the popup is made a child of
    Layer(smithay_client_toolkit::shell::wlr_layer::LayerSurface),

    // a normal window or another popup, both xdg surfaces
    Xdg(XdgSurface),
}

// a size of 0 leaves the size to the window, like it does for layers
fn real_size(size: i32) -> u32 {
    u32::try_from(size).unwrap_or(0)
}

impl WaylandState {
    // the popups open_popup asked for, opened in the window the pointer is over
    pub fn open_requested_popups(&mut self) {
        let mut queue = POPUPS.lock().unwrap_or_else(PoisonError::into_inner);

        let requested = mem::take(&mut *queue);

        drop(queue);

        for (name, view) in requested {
            if self.windows.iter().any(|window| window.view.shows(name)) {
                continue;
            }

            self.open_popup(name, view);
        }
    }

    // a popup beside the pointer, the way a menu opens where it was clicked
    fn open_popup(&mut self, name: &'static str, view: fn() -> Window) {
        let Some((parent_surface, x, y)) = self.pointer_at.clone() else {
            eprintln!("loki: open_popup needs the pointer over a window, and it was nowhere");

            return;
        };

        // the window it was clicked on, as whatever kind of parent it makes
        let parent = self
            .window(&parent_surface)
            .and_then(|window| match &window.role {
                Role::Layer { surface, .. } => Some(Parent::Layer(surface.clone())),

                Role::Normal { window, .. } => {
                    use smithay_client_toolkit::shell::xdg::XdgSurface as _;

                    Some(Parent::Xdg(window.xdg_surface().clone()))
                }

                Role::Popup { popup, .. } => Some(Parent::Xdg(popup.xdg_surface().clone())),

                // nothing opens over the lock screen
                Role::Lock(_) => None,
            });

        let Some(parent) = parent else {
            eprintln!("loki: open_popup found no window under the pointer");

            return;
        };

        let previous = crate::input::focus::drawing();
        crate::input::focus::start_drawing(parent_surface.id().protocol_id());
        let window = view();
        crate::input::focus::start_drawing(previous);

        // view sizes are in widget units, the surface and positioner use real pixels
        let width = self.scale_factor.pixels(window.width.max(1.0)) as i32;
        let height = self.scale_factor.pixels(window.height.max(1.0)) as i32;

        let Ok(positioner) = XdgPositioner::new(&self.xdg_shell) else {
            eprintln!("loki: the compositor has no xdg positioner");

            return;
        };

        // the menu hangs from the point clicked, opening below and to the right,
        // moved or flipped when that would leave the screen
        positioner.set_size(width, height);

        positioner.set_anchor_rect(x as i32, y as i32, 1, 1);

        positioner.set_anchor(Anchor::TopLeft);

        positioner.set_gravity(Gravity::BottomRight);

        // moved or flipped when the menu would leave the screen
        positioner.set_constraint_adjustment(
            ConstraintAdjustment::FlipX
                | ConstraintAdjustment::FlipY
                | ConstraintAdjustment::SlideX
                | ConstraintAdjustment::SlideY,
        );

        let surface = self.compositor.create_surface(&self.qh);

        let parent_xdg = match &parent {
            Parent::Layer(_) => None,
            Parent::Xdg(xdg) => Some(xdg),
        };

        let Ok(popup) =
            Popup::from_surface(parent_xdg, &positioner, &self.qh, surface, &self.xdg_shell)
        else {
            eprintln!("loki: the compositor refused the popup");

            return;
        };

        // a layer surface takes the popup as its child instead
        if let Parent::Layer(layer) = &parent {
            layer.get_popup(popup.xdg_popup());
        }

        // the grab lets the popup be dismissed by a click outside it or escape;
        // it needs a real recent input serial, never a zero or guessed one
        if let Some(seat) = self.seat.seats().next()
            && self.last_input_serial != 0
        {
            popup.xdg_popup().grab(&seat, self.last_input_serial);
        }

        popup.wl_surface().commit();

        self.add(
            View::Normal(name, view),
            None,
            Role::Popup {
                popup,
                size: (width as u32, height as u32),
            },
        );
    }
}

impl PopupHandler for WaylandState {
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        popup: &Popup,
        configure: PopupConfigure,
    ) {
        let Some(window) = self.window(popup.wl_surface()) else {
            return;
        };

        // a reposition is the compositor moving it, the size is the same
        if matches!(
            configure.kind,
            ConfigureKind::Initial | ConfigureKind::Reactive
        ) {
            window.resize(real_size(configure.width), real_size(configure.height));
        }
    }

    // a click outside it or escape, the compositor takes the popup away
    fn done(&mut self, _: &Connection, _: &QueueHandle<Self>, popup: &Popup) {
        let surface = popup.wl_surface().clone();

        self.close(&surface);
    }
}
