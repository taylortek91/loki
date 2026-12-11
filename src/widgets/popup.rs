use std::rc::Rc;

use crate::graphics::{Area, Color, Renderer};
use crate::input::{Handlers, Target};
use crate::{Parent, Size, Widget};

/*
 * a panel floating over everything else, on a layer window that covers the
 * screen: a click outside the panel dismisses it, and the panel itself keeps
 * its own clicks. the panel is kept inside the window however far at asks to be
 */
/// a panel floating over a full-screen dismiss layer, a menu or a dialog.
pub struct Popup {
    panel: Box<dyn Widget>,

    // where the panel's top left corner goes, in the window's coordinates
    at: (f32, f32),

    // a click outside the panel runs this, none leaves those clicks to the windows below
    on_dismiss: Option<Rc<dyn Fn()>>,

    // paints over everything behind the popup, like a menu's dimmed backdrop
    dim: Option<Color>,
}

impl Popup {
    /// floats this panel, at the window's top left corner until `at` moves it.
    pub fn new(panel: impl Widget + 'static) -> Self {
        Self {
            panel: Box::new(panel),
            at: (0.0, 0.0),
            on_dismiss: None,
            dim: None,
        }
    }

    /// where the panel's top left corner goes, kept inside the window.
    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.at = (x, y);

        self
    }

    /// called by a click outside the panel, and by nothing else
    pub fn on_dismiss(mut self, handler: impl Fn() + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));

        self
    }

    /// paints this over everything behind it, like a menu's dimmed backdrop.
    pub fn dim(mut self, color: impl Into<Color>) -> Self {
        self.dim = Some(color.into());

        self
    }

    // the panel's place, moved back inside the window when it would hang out
    fn panel_area(&self, area: Area, panel: &dyn Widget) -> Area {
        let width = panel.width().resolve(area.width);
        let height = panel.height().resolve(area.height);

        let x = self.at.0.clamp(0.0, f32::max(area.width - width, 0.0));
        let y = self.at.1.clamp(0.0, f32::max(area.height - height, 0.0));

        Area::new(area.x + x, area.y + y, width, height)
    }
}

impl Widget for Popup {
    fn width(&self) -> Size {
        Parent
    }

    fn height(&self) -> Size {
        Parent
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        if let Some(dim) = self.dim {
            renderer.rectangle(area, dim, 0.0.into());
        }

        let panel = self.panel_area(area, self.panel.as_ref());

        self.panel.draw(renderer, panel);
    }

    /*
     * the dismiss target covers the window around the panel, in four strips, so
     * a click on the panel's own empty space is neither a dismissal nor lost
     */
    fn collect_targets(&self, area: Area, targets: &mut Vec<Target>) {
        let panel = self.panel_area(area, self.panel.as_ref());

        if let Some(handler) = &self.on_dismiss {
            let mut handlers = Handlers::default();

            let handler = handler.clone();
            handlers.click = Some(Rc::new(move |_| handler()));

            for strip in around(area, panel) {
                targets.push(Target::new(strip, handlers.clone()));
            }
        }

        self.panel.collect_targets(panel, targets);
    }
}

// the parts of area the panel does not cover
fn around(area: Area, panel: Area) -> Vec<Area> {
    let mut strips = Vec::new();

    let top = f32::max(panel.y - area.y, 0.0);
    let bottom = f32::max(area.y + area.height - (panel.y + panel.height), 0.0);

    if top > 0.0 {
        strips.push(Area::new(area.x, area.y, area.width, top));
    }

    if bottom > 0.0 {
        strips.push(Area::new(
            area.x,
            panel.y + panel.height,
            area.width,
            bottom,
        ));
    }

    // the sides only run along the panel's height, the corners are in the strips above
    let left = f32::max(panel.x - area.x, 0.0);
    let right = f32::max(area.x + area.width - (panel.x + panel.width), 0.0);

    if left > 0.0 {
        strips.push(Area::new(area.x, panel.y, left, panel.height));
    }

    if right > 0.0 {
        strips.push(Area::new(
            panel.x + panel.width,
            panel.y,
            right,
            panel.height,
        ));
    }

    strips
}
