use std::path::PathBuf;
use std::rc::Rc;

use crate::graphics::Area;
use crate::input::interaction as input_interaction;
use crate::input::{Cursor, Target, clip};
use crate::{Button, Point, Rectangle, Scroll};

use super::{child, draw, transform};
use crate::widgets::tooltip;

impl Rectangle {
    /// runs on a click, with the button that was used.
    pub fn on_click(mut self, handler: impl Fn(Button) + 'static) -> Self {
        self.handlers.click = Some(Rc::new(handler));

        self
    }

    /// true when the pointer comes in, false when it goes out
    pub fn on_hover(mut self, handler: impl Fn(bool) + 'static) -> Self {
        self.handlers.hover = Some(Rc::new(handler));

        self
    }

    /// runs on every wheel or touchpad scroll over it.
    pub fn on_scroll(mut self, handler: impl Fn(Scroll) + 'static) -> Self {
        self.handlers.scroll = Some(Rc::new(handler));

        self
    }

    /// runs once when the drag starts, the place to say what is dragged with Drag::set
    pub fn on_drag_start(mut self, handler: impl Fn(Point) + 'static) -> Self {
        self.handlers.drag_start = Some(Rc::new(handler));

        self
    }

    /*
     * runs on a left press and on every move until the release,
     * even after the pointer leaves the rectangle
     */
    /// runs on a left press and on every move until the release, see the docs above.
    pub fn on_drag(mut self, handler: impl Fn(Point) + 'static) -> Self {
        self.handlers.drag = Some(Rc::new(handler));

        self
    }

    /*
     * runs when the drag is over: the button was let go, or the pointer
     * left the window. the point is where the pointer ended up
     */
    /// runs when the drag is over, with the point it ended at, see the docs above.
    pub fn on_drag_end(mut self, handler: impl Fn(Point) + 'static) -> Self {
        self.handlers.drag_end = Some(Rc::new(handler));

        self
    }

    /// how the pointer looks while it is over the rectangle
    pub fn cursor(mut self, cursor: Cursor) -> Self {
        self.handlers.cursor = Some(cursor);

        self
    }

    /// runs with the files dragged in from another program and let go over the rectangle
    pub fn on_drop(mut self, handler: impl Fn(Vec<PathBuf>) + 'static) -> Self {
        self.handlers.drop = Some(Rc::new(handler));

        self
    }

    /// a drag from another widget of the shell came in
    pub fn on_drag_enter(mut self, handler: impl Fn(Point) + 'static) -> Self {
        self.handlers.drag_enter = Some(Rc::new(handler));

        self
    }

    /// the drag left, or was let go somewhere else
    pub fn on_drag_leave(mut self, handler: impl Fn() + 'static) -> Self {
        self.handlers.drag_leave = Some(Rc::new(handler));

        self
    }

    /// the drag moved while over the rectangle
    pub fn on_drag_over(mut self, handler: impl Fn(Point) + 'static) -> Self {
        self.handlers.drag_over = Some(Rc::new(handler));

        self
    }

    /*
     * the drag was let go over the rectangle: read what it carries with
     * Drag::get, and take it with the widget it came from by keeping it
     */
    /// runs when a drag from another widget is let go over it, see the docs above.
    pub fn on_drag_drop(mut self, handler: impl Fn(Point) + 'static) -> Self {
        self.handlers.drag_drop = Some(Rc::new(handler));

        self
    }

    /// runs on every move while the pointer is over the rectangle
    pub fn on_move(mut self, handler: impl Fn(Point) + 'static) -> Self {
        self.handlers.motion = Some(Rc::new(handler));

        self
    }
}

pub fn collect_targets(rectangle: &Rectangle, area: Area, targets: &mut Vec<Target>) {
    let first = targets.len();

    collect_in_place(rectangle, area, targets);

    let resolved = draw::resolve(rectangle);
    let local = transform::local_resolved(&resolved, area);

    // a rectangle scaled to nothing takes no input
    let Some(inverse) = local.invert() else {
        for target in &mut targets[first..] {
            target.area = Area::new(0.0, 0.0, 0.0, 0.0);
        }

        return;
    };

    // A tooltip hangs near where the widget is drawn, so it needs the drawn
    // area, not the one the layout handed out before the transform.
    if let Some(text) = &rectangle.tooltip {
        let anchor = drawn_area(local, area);
        let previous = targets[first].handlers.hover.take();
        let text = text.clone();

        targets[first].handlers.hover = Some(Rc::new(move |inside| {
            if inside {
                tooltip::enter(&text, anchor);
            } else {
                tooltip::leave(anchor);
            }

            if let Some(previous) = &previous {
                previous(inside);
            }
        }));
    }

    // this rectangle's transform is undone first, then whatever its children added inside it
    for target in &mut targets[first..] {
        target.inverse = inverse.post_concat(target.inverse);
    }
}

// the box an area covers once a transform has moved, scaled or turned it
fn drawn_area(transform: crate::graphics::Transform, area: Area) -> Area {
    let corners = [
        transform.map(area.x, area.y),
        transform.map(area.x + area.width, area.y),
        transform.map(area.x, area.y + area.height),
        transform.map(area.x + area.width, area.y + area.height),
    ];

    let min_x = corners
        .iter()
        .map(|corner| corner.0)
        .fold(f32::INFINITY, f32::min);
    let min_y = corners
        .iter()
        .map(|corner| corner.1)
        .fold(f32::INFINITY, f32::min);
    let max_x = corners
        .iter()
        .map(|corner| corner.0)
        .fold(f32::NEG_INFINITY, f32::max);
    let max_y = corners
        .iter()
        .map(|corner| corner.1)
        .fold(f32::NEG_INFINITY, f32::max);

    Area::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

// the hit areas as if the rectangle were not rotated, scaled or moved
fn collect_in_place(rectangle: &Rectangle, area: Area, targets: &mut Vec<Target>) {
    let mut handlers = rectangle.handlers.clone();

    let interaction_id = rectangle.interaction.id.clone();
    let has_state_styles =
        !rectangle.interaction.hover.is_empty() || !rectangle.interaction.pressed.is_empty();

    if has_state_styles {
        let user_hover = handlers.hover.clone();
        let hover_id = interaction_id.clone();

        // the window this rectangle is drawn in, the state belongs to it
        let scope = crate::state::State::scope();

        handlers.hover = Some(Rc::new(move |inside| {
            if let Some(id) = &hover_id {
                let changed = input_interaction::set_hovered(scope, id, inside);
                if !inside {
                    // leaving also clears pressed visual for this id
                    let _ = input_interaction::set_pressed(scope, id, false);
                }
                if changed {
                    crate::changes::mark_all();
                }
            }

            if let Some(user_hover) = &user_hover {
                user_hover(inside);
            }
        }));
    }

    let mut focus = None;
    if rectangle.focusable
        && let Some(id) = &interaction_id
    {
        let window = crate::input::focus::drawing();
        let activate = handlers
            .click
            .clone()
            .map(|click| Rc::new(move || click(crate::Button::Left)) as Rc<dyn Fn()>);
        focus = Some(crate::input::focus::Entry::widget(
            id.clone(),
            activate,
            rectangle.on_focus_key.clone(),
        ));
        let click = handlers.click.take();
        let focus_id = id.clone();
        handlers.click = Some(Rc::new(move |button| {
            crate::input::focus::focus_widget(window, &focus_id);
            if let Some(click) = &click {
                click(button);
            }
        }));
    }

    let mut target = Target::new(area, handlers);
    target.focus = focus;
    target.interaction_id = if has_state_styles {
        interaction_id
    } else {
        None
    };
    target.scope = crate::state::State::scope();

    // added before the child, so the child wins where both react to the same thing
    targets.push(target);

    let Some(child) = &rectangle.child else {
        return;
    };

    let child_area = child::area(rectangle, child.as_ref(), area);

    let first = targets.len();

    child.collect_targets(child_area, targets);

    // the rounded corners are left out, they are too small to miss a click by
    if rectangle.clip {
        clip(&mut targets[first..], area);
    }
}
