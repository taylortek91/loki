use std::path::PathBuf;

use crate::{Button, Cursor, Scroll};

use super::Target;
use super::drag::Drag;
use super::interaction;

#[derive(Default)]
pub struct Pointer {
    // the hit areas of the last drawn frame
    targets: Vec<Target>,

    x: f32,
    y: f32,

    // whether the pointer is in the window; after Leave the old position is stale
    inside: bool,

    // positions in targets, which stay the same across redraws of an unchanged layout
    hovered: Vec<usize>,
    pressed: Option<usize>,
    dragged: Option<usize>,

    // the target a drag is over, which takes it when the button is let go there
    drop_target: Option<usize>,
}

impl Pointer {
    /*
     * the hit areas of a new frame replace the last frame's
     *
     * the widgets are new objects every frame, so the place the pointer is
     * over is found again from where the pointer is: a target that stayed
     * where it was keeps its hover, and one that is somewhere else now is
     * told the pointer left it. without this the hover stays on whatever
     * widget happens to sit where the hovered one was.
     *
     * it returns whether the hover changed, so the window can draw again.
     */
    pub fn set_targets(&mut self, targets: Vec<Target>) -> bool {
        let old = std::mem::replace(&mut self.targets, targets);

        let same_target = |before: &Target, after: &Target| {
            before.area == after.area
                && before.scope == after.scope
                && before.interaction_id == after.interaction_id
        };

        let mut changed = false;

        let mut stayed: Vec<usize> = Vec::new();

        for index in self.hovered.iter() {
            let same = match (old.get(*index), self.targets.get(*index)) {
                (Some(before), Some(after)) => same_target(before, after),
                _ => false,
            };

            if same {
                stayed.push(*index);

                continue;
            }

            // the widget that was hovered is not where it was: it is told the pointer left
            if let Some(target) = old.get(*index)
                && let Some(hover) = &target.handlers.hover
            {
                hover(false);

                changed = true;
            }
        }

        self.hovered = stayed;

        // a press whose target moved or disappeared is no longer on that widget
        if let Some(index) = self.pressed {
            let same = match (old.get(index), self.targets.get(index)) {
                (Some(before), Some(after)) => same_target(before, after),
                _ => false,
            };

            if !same {
                if let Some(target) = old.get(index)
                    && let Some(id) = &target.interaction_id
                    && interaction::set_pressed(target.scope, id, false)
                {
                    crate::changes::mark_all();
                }

                self.pressed = None;
                changed = true;
            }
        }

        // a drag sticks to its widget; when that widget is gone, end the drag
        if let Some(index) = self.dragged {
            let same = match (old.get(index), self.targets.get(index)) {
                (Some(before), Some(after)) => same_target(before, after),
                _ => false,
            };

            if !same {
                // the drop target leaves first, then the dragged widget ends,
                // matching the normal end_drag order
                if let Some(over) = self.drop_target
                    && let Some(target) = old.get(over)
                    && let Some(handler) = &target.handlers.drag_leave
                {
                    handler();
                }

                if let Some(target) = old.get(index)
                    && let Some(handler) = &target.handlers.drag_end
                {
                    handler(target.point(self.x, self.y));
                }

                self.drop_target = None;
                self.dragged = None;
                Drag::end();
                changed = true;
            }
        }

        /*
         * the drop target is a position too: when the widget there moved,
         * the drag left it, and the next motion finds the widget under the
         * pointer again
         */
        if let Some(index) = self.drop_target {
            let same = match (old.get(index), self.targets.get(index)) {
                (Some(before), Some(after)) => same_target(before, after),
                _ => false,
            };

            if !same {
                if let Some(target) = old.get(index)
                    && let Some(handler) = &target.handlers.drag_leave
                {
                    handler();
                }

                self.drop_target = None;
            }
        }

        // the pointer may be over a widget that is new, but only while inside
        let found = if self.inside {
            self.move_to(self.x, self.y)
        } else {
            false
        };

        changed || found
    }

    // the innermost target under the pointer that has the handler asked for
    fn find_topmost(&self, has_handler: fn(&Target) -> bool) -> Option<usize> {
        let mut topmost = None;

        // children are collected after their parents, so the last match is the innermost
        for (index, target) in self.targets.iter().enumerate() {
            if target.contains(self.x, self.y) && has_handler(target) {
                topmost = Some(index);
            }
        }

        topmost
    }

    // hover

    pub fn move_to(&mut self, x: f32, y: f32) -> bool {
        self.x = x;
        self.y = y;
        self.inside = true;

        let mut inside = Vec::new();

        for (index, target) in self.targets.iter().enumerate() {
            if target.handlers.hover.is_some() && target.contains(x, y) {
                inside.push(index);
            }
        }

        self.update_hovered(inside)
    }

    pub fn leave(&mut self) -> bool {
        self.inside = false;

        // a button let go outside the window is not a click, and the widget
        // it was pressed on stops looking pressed
        if let Some(index) = self.pressed.take()
            && let Some((scope, id)) = self.interaction(index)
            && interaction::set_pressed(scope, &id, false)
        {
            crate::changes::mark_all();
        }

        // the release will not reach this window, so the drag ends here
        self.end_drag();

        self.update_hovered(Vec::new())
    }

    // tells the targets the pointer entered or left, and returns whether any were told
    fn update_hovered(&mut self, inside: Vec<usize>) -> bool {
        let mut changed = false;

        for &index in &self.hovered {
            if !inside.contains(&index) {
                changed |= self.notify(index, false);
            }
        }

        for &index in &inside {
            if !self.hovered.contains(&index) {
                changed |= self.notify(index, true);
            }
        }

        self.hovered = inside;

        changed
    }

    fn notify(&self, index: usize, inside: bool) -> bool {
        // a redraw since the pointer entered may have removed this target
        let Some(target) = self.targets.get(index) else {
            return false;
        };

        let Some(hover) = &target.handlers.hover else {
            return false;
        };

        hover(inside);

        true
    }

    // motion

    // tells the innermost target under the pointer where the pointer is on it
    pub fn report_motion(&self) -> bool {
        let Some(index) = self.find_topmost(|target| target.handlers.motion.is_some()) else {
            return false;
        };

        let target = &self.targets[index];

        let Some(motion) = &target.handlers.motion else {
            return false;
        };

        let point = target.point(self.x, self.y);

        motion(point);

        true
    }

    // the look asked for by the innermost target under the pointer
    pub fn cursor(&self) -> Cursor {
        let Some(index) = self.find_topmost(|target| target.handlers.cursor.is_some()) else {
            return Cursor::Default;
        };

        self.targets[index]
            .handlers
            .cursor
            .unwrap_or(Cursor::Default)
    }

    // click

    pub fn press(&mut self) {
        self.pressed = self.find_topmost(|target| {
            target.handlers.click.is_some() || target.interaction_id.is_some()
        });

        if let Some(index) = self.pressed
            && let Some((scope, id)) = self.interaction(index)
            && interaction::set_pressed(scope, &id, true)
        {
            crate::changes::mark_all();
        }
    }

    // the widget a target belongs to, as its window and name
    fn interaction(&self, index: usize) -> Option<(crate::Scope, String)> {
        let target = self.targets.get(index)?;

        let id = target.interaction_id.clone()?;

        Some((target.scope, id))
    }

    // a click only counts when the button is let go over the widget it was pressed on
    pub fn release(&mut self, button: Button) -> bool {
        let pressed_index = self.pressed.take();

        // the press is over, whichever widget held it stops looking pressed
        if let Some(index) = pressed_index
            && let Some((scope, id)) = self.interaction(index)
            && interaction::set_pressed(scope, &id, false)
        {
            crate::changes::mark_all();
        }

        let Some(pressed) = pressed_index else {
            return false;
        };

        let released = self.find_topmost(|target| {
            target.handlers.click.is_some() || target.interaction_id.is_some()
        });

        if released != Some(pressed) {
            return false;
        }

        let Some(click) = &self.targets[pressed].handlers.click else {
            return false;
        };

        click(button);

        true
    }

    // drag

    pub fn start_drag(&mut self) -> bool {
        self.dragged = self.find_topmost(|target| {
            target.handlers.drag.is_some()
                || target.handlers.drag_start.is_some()
                || target.handlers.drag_end.is_some()
        });

        if self.dragged.is_none() {
            return false;
        }

        Drag::begin();

        let Some(target) = self.targets.get(self.dragged.unwrap()) else {
            return false;
        };

        let point = target.point(self.x, self.y);

        if let Some(start) = &target.handlers.drag_start {
            start(point);
        }

        self.drag();

        true
    }

    // the button was let go: the drop target under the pointer takes the drag
    pub fn stop_drag(&mut self) {
        self.complete_drop();

        self.end_drag();
    }

    /*
     * the drag is over: the button was let go, or the pointer left the window.
     * the widget that was dragged is told, so it can put things back where
     * they were, or keep what it picked up: Drag::dropped says which
     */
    fn end_drag(&mut self) {
        let Some(index) = self.dragged.take() else {
            return;
        };

        self.set_drop_target(None);

        if let Some(target) = self.targets.get(index)
            && let Some(handler) = &target.handlers.drag_end
        {
            handler(target.point(self.x, self.y));
        }

        Drag::end();
    }

    // keeps reporting to the target pressed on, even after the pointer leaves it
    pub fn drag(&mut self) -> bool {
        let Some(index) = self.dragged else {
            return false;
        };

        let position = crate::Point {
            x: self.x,
            y: self.y,
        };

        Drag::moved(position);

        // called off by escape, nothing takes it and no ghost is drawn
        if Drag::cancelled() {
            self.set_drop_target(None);

            return false;
        }

        self.set_drop_target(self.find_topmost(|target| {
            target.handlers.drag_enter.is_some()
                || target.handlers.drag_over.is_some()
                || target.handlers.drag_drop.is_some()
        }));

        // being over something that takes the drag already counts as handled
        let mut handled = self.drop_target.is_some();

        if let Some(over) = self.drop_target
            && let Some(target) = self.targets.get(over)
            && let Some(handler) = &target.handlers.drag_over
        {
            handler(target.point(self.x, self.y));

            handled = true;
        }

        // a redraw since the press may have removed this target
        if let Some(target) = self.targets.get(index)
            && let Some(handler) = &target.handlers.drag
        {
            handler(target.point(self.x, self.y));

            handled = true;
        }

        handled
    }

    // tells the target left that the drag is gone, and the new one that it came
    fn set_drop_target(&mut self, next: Option<usize>) {
        if next == self.drop_target {
            return;
        }

        if let Some(old) = self.drop_target
            && let Some(target) = self.targets.get(old)
            && let Some(handler) = &target.handlers.drag_leave
        {
            handler();
        }

        if let Some(new) = next
            && let Some(target) = self.targets.get(new)
            && let Some(handler) = &target.handlers.drag_enter
        {
            handler(target.point(self.x, self.y));
        }

        self.drop_target = next;
    }

    // the drop target under the pointer takes the drag, unless it was called off
    fn complete_drop(&mut self) {
        if Drag::cancelled() {
            return;
        }

        let Some(index) = self.drop_target else {
            return;
        };

        let Some(target) = self.targets.get(index) else {
            return;
        };

        let Some(handler) = &target.handlers.drag_drop else {
            return;
        };

        handler(target.point(self.x, self.y));

        Drag::accept();
    }

    // scroll

    pub fn scroll(&self, scroll: Scroll) -> bool {
        let Some(topmost) = self.find_topmost(|target| target.handlers.scroll.is_some()) else {
            return false;
        };

        let Some(handler) = &self.targets[topmost].handlers.scroll else {
            return false;
        };

        handler(scroll);

        true
    }

    // drop

    // returns whether a handler ran
    pub fn drop_files(&mut self, x: f32, y: f32, files: Vec<PathBuf>) -> bool {
        self.x = x;
        self.y = y;

        let Some(index) = self.find_topmost(|target| target.handlers.drop.is_some()) else {
            return false;
        };

        let Some(drop) = &self.targets[index].handlers.drop else {
            return false;
        };

        drop(files);

        true
    }
}

#[cfg(test)]
mod tests {
    use super::Pointer;
    use crate::frame::build;
    use crate::scale::ScaleFactor;
    use crate::{Drag, Rectangle, Row, children};
    use std::cell::Cell;
    use std::rc::Rc;

    // a rectangle that tells whether the pointer is over it
    fn watching(seen: Rc<Cell<bool>>) -> Rectangle {
        Rectangle::new()
            .width(40.0)
            .height(20.0)
            .on_hover(move |inside| seen.set(inside))
    }

    #[test]
    fn a_redraw_after_leaving_does_not_hover_at_the_old_position() {
        let seen = Rc::new(Cell::new(false));
        let root = watching(seen.clone());
        let frame = build(&root, 100, 100, 1.0, ScaleFactor::default());

        let mut pointer = Pointer::default();
        pointer.set_targets(frame.targets);
        pointer.move_to(10.0, 10.0);
        assert!(seen.get());

        pointer.leave();
        assert!(!seen.get());

        // a later frame with a redraw must not pretend the pointer came back
        let frame = build(&root, 100, 100, 1.0, ScaleFactor::default());
        pointer.set_targets(frame.targets);
        assert!(!seen.get());
    }

    #[test]
    fn a_layout_that_moved_tells_the_widget_it_left() {
        let first = Rc::new(Cell::new(false));
        let second = Rc::new(Cell::new(false));

        let root = Row::new(children![watching(first.clone()), watching(second.clone())]);

        let frame = build(&root, 200, 100, 1.0, ScaleFactor::default());

        let mut pointer = Pointer::default();

        pointer.set_targets(frame.targets);

        // the pointer is over the first one
        pointer.move_to(10.0, 10.0);

        assert!(first.get());
        assert!(!second.get());

        /*
         * the next frame puts the first one somewhere else, so the place it
         * was holds another widget now
         */
        let other = Rc::new(Cell::new(false));

        let root = Row::new(children![
            Rectangle::new().width(20.0).height(20.0).on_hover({
                let other = other.clone();

                move |inside| other.set(inside)
            }),
            Rectangle::new().width(40.0).height(20.0).on_hover({
                let second = second.clone();

                move |inside| second.set(inside)
            }),
        ]);

        let frame = build(&root, 200, 100, 1.0, ScaleFactor::default());

        pointer.set_targets(frame.targets);

        assert!(!first.get());

        // and the pointer moves over the second one
        pointer.move_to(40.0, 10.0);

        assert!(second.get());
    }

    // a draggable box and a box that takes what is dropped on it, logging what happens
    fn board(log: Rc<std::cell::RefCell<Vec<String>>>) -> crate::Row {
        let source = {
            let started = log.clone();
            let ended = log.clone();

            Rectangle::new()
                .width(40.0)
                .height(20.0)
                .on_drag_start(move |_| {
                    Drag::set(String::from("payload"));
                    started.borrow_mut().push(String::from("start"));
                })
                .on_drag_end(move |_| {
                    ended
                        .borrow_mut()
                        .push(format!("end dropped={}", Drag::dropped()));
                })
        };

        let target = {
            let log = log.clone();

            Rectangle::new()
                .width(40.0)
                .height(20.0)
                .on_drag_enter({
                    let log = log.clone();

                    move |_| log.borrow_mut().push(String::from("enter"))
                })
                .on_drag_leave({
                    let log = log.clone();

                    move || log.borrow_mut().push(String::from("leave"))
                })
                .on_drag_drop(move |_| {
                    let carried = Drag::get::<String>()
                        .map(|carried| (*carried).clone())
                        .unwrap_or_default();

                    log.borrow_mut().push(format!("drop {carried}"));
                })
        };

        crate::Row::new(crate::children![source, target])
    }

    fn dragged_pointer(log: Rc<std::cell::RefCell<Vec<String>>>) -> Pointer {
        let frame = build(&board(log), 200, 50, 1.0, ScaleFactor::default());

        let mut pointer = Pointer::default();
        pointer.set_targets(frame.targets);

        pointer.move_to(10.0, 10.0);
        pointer.press();

        assert!(pointer.start_drag());

        // over the box that takes drops
        pointer.move_to(60.0, 10.0);

        assert!(pointer.drag());

        pointer
    }

    #[test]
    fn a_drag_carries_its_payload_to_the_widget_it_is_dropped_on() {
        let log = Rc::new(std::cell::RefCell::new(Vec::new()));

        let mut pointer = dragged_pointer(log.clone());

        pointer.stop_drag();

        assert_eq!(
            *log.borrow(),
            [
                "start",
                "enter",
                "drop payload",
                "leave",
                "end dropped=true"
            ],
        );
    }

    #[test]
    fn a_drag_called_off_is_not_dropped() {
        let log = Rc::new(std::cell::RefCell::new(Vec::new()));

        let mut pointer = dragged_pointer(log.clone());

        Drag::cancel();

        pointer.stop_drag();

        assert_eq!(
            *log.borrow(),
            ["start", "enter", "leave", "end dropped=false"]
        );
    }

    #[test]
    fn a_drag_that_leaves_the_window_is_not_dropped() {
        let log = Rc::new(std::cell::RefCell::new(Vec::new()));

        let mut pointer = dragged_pointer(log.clone());

        pointer.leave();

        assert_eq!(
            *log.borrow(),
            ["start", "enter", "leave", "end dropped=false"]
        );
    }
}
