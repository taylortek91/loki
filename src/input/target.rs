use std::path::PathBuf;
use std::rc::Rc;

use crate::graphics::{Area, Transform};
use crate::state::Scope;
use crate::{Button, Cursor, Key, Point, Scroll};

/*
 * shared, so the hit areas kept after a redraw
 * still work once the widget tree they came from is dropped
 */
pub type ClickHandler = Rc<dyn Fn(Button)>;
pub type HoverHandler = Rc<dyn Fn(bool)>;
pub type ScrollHandler = Rc<dyn Fn(Scroll)>;
pub type KeyHandler = Rc<dyn Fn(Key)>;
// runs before focused widgets and text inputs; true consumes the key
pub type KeyFilter = Rc<dyn Fn(Key) -> bool>;
pub type PointHandler = Rc<dyn Fn(Point)>;
pub type DropHandler = Rc<dyn Fn(Vec<PathBuf>)>;

// runs when a drag comes in, moves over, leaves, or is let go
pub type DragHandler = Rc<dyn Fn(Point)>;
pub type PlainHandler = Rc<dyn Fn()>;

#[derive(Clone, Default)]
pub struct Handlers {
    pub click: Option<ClickHandler>,
    pub hover: Option<HoverHandler>,
    pub scroll: Option<ScrollHandler>,
    pub drag: Option<PointHandler>,
    pub drag_start: Option<PointHandler>,
    pub drag_end: Option<PointHandler>,
    pub motion: Option<PointHandler>,
    pub drop: Option<DropHandler>,

    // a drag from another widget of the shell, over this one
    pub drag_enter: Option<DragHandler>,
    pub drag_leave: Option<PlainHandler>,
    pub drag_over: Option<DragHandler>,
    pub drag_drop: Option<DragHandler>,

    // not a handler, but it belongs to the same spot the pointer is over
    pub cursor: Option<Cursor>,
}

// where a widget was drawn, and what it does when the pointer uses that spot
pub struct Target {
    pub area: Area,

    // the full area before clipping, so local points keep their widget origin
    origin: Area,

    pub handlers: Handlers,

    // turns a window position into the area's own space, undoing rotated, scaled or moved parents
    pub inverse: Transform,

    // named rectangles use this to track hover/pressed styling
    pub interaction_id: Option<String>,

    // the window the target was made in, so its state does not mix with another window's
    pub scope: Scope,

    // keyboard focus entry when this target is a focusable widget or input;
    // only the final visible (clipped) targets are added to the focus order
    pub(crate) focus: Option<crate::input::focus::Entry>,

    // the text input this target belongs to, focusable or not, so removed
    // inputs drop text focus instead of eating keys
    pub(crate) text_input: Option<String>,
}

impl Target {
    pub fn new(area: Area, handlers: Handlers) -> Self {
        Self {
            area,
            origin: area,
            handlers,
            inverse: Transform::IDENTITY,
            interaction_id: None,
            scope: 0,
            focus: None,
            text_input: None,
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        let (local_x, local_y) = self.inverse.map(x, y);

        self.area.contains(local_x, local_y)
    }

    // the position measured from the area's top-left corner
    pub fn point(&self, x: f32, y: f32) -> Point {
        let (local_x, local_y) = self.inverse.map(x, y);

        Point {
            x: local_x - self.origin.x,
            y: local_y - self.origin.y,
        }
    }
}

/*
 * a target that is clipped only reacts where it still shows,
 * the ones fully clipped out stay in the list so positions don't shift
 */
pub fn clip(targets: &mut [Target], area: Area) {
    for target in targets {
        target.area = target.area.intersect(area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_keeps_points_measured_from_the_widget_origin() {
        let mut targets = vec![Target::new(
            Area::new(10.0, 20.0, 30.0, 40.0),
            Handlers::default(),
        )];

        // a tall child scrolled up so its top part is clipped off
        clip(&mut targets, Area::new(10.0, 25.0, 30.0, 20.0));

        let point = targets[0].point(15.0, 30.0);

        assert_eq!(point, Point { x: 5.0, y: 10.0 });
    }
}
