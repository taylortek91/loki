use std::path::PathBuf;

use crate::{Button, Cursor, Scroll};

use super::Target;

#[derive(Default)]
pub struct Pointer {
    // the hit areas of the last drawn frame
    targets: Vec<Target>,

    x: f32,
    y: f32,

    // positions in targets, which stay the same across redraws of an unchanged layout
    hovered: Vec<usize>,
    pressed: Option<usize>,
    dragged: Option<usize>,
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

        let mut changed = false;

        let mut stayed: Vec<usize> = Vec::new();

        for index in self.hovered.iter() {
            let same = match (old.get(*index), self.targets.get(*index)) {
                (Some(before), Some(after)) => before.area == after.area,
                _ => false,
            };

            if same {
                stayed.push(*index);

                continue;
            }

            // the widget that was hovered is not where it was: it is told the pointer left
            if let Some(target) = old.get(*index) {
                if let Some(hover) = &target.handlers.hover {
                    hover(false);

                    changed = true;
                }
            }
        }

        self.hovered = stayed;

        // the pointer may be over a widget that is new
        let found = self.move_to(self.x, self.y);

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

        let mut inside = Vec::new();

        for (index, target) in self.targets.iter().enumerate() {
            if target.handlers.hover.is_some() && target.contains(x, y) {
                inside.push(index);
            }
        }

        self.update_hovered(inside)
    }

    pub fn leave(&mut self) -> bool {
        // a button let go outside the window is not a click
        self.pressed = None;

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
        self.pressed = self.find_topmost(|target| target.handlers.click.is_some());
    }

    // a click only counts when the button is let go over the widget it was pressed on
    pub fn release(&mut self, button: Button) -> bool {
        let Some(pressed) = self.pressed.take() else {
            return false;
        };

        let released = self.find_topmost(|target| target.handlers.click.is_some());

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
        self.dragged = self.find_topmost(|target| target.handlers.drag.is_some());

        self.drag()
    }

    pub fn stop_drag(&mut self) {
        self.end_drag();
    }

    /*
     * the drag is over: the button was let go, or the pointer left the window.
     * the widget that was dragged is told, so it can put things back where
     * they were, or keep what it picked up
     */
    fn end_drag(&mut self) {
        let Some(index) = self.dragged.take() else {
            return;
        };

        // a redraw since the press may have removed that target
        let Some(target) = self.targets.get(index) else {
            return;
        };

        let Some(handler) = &target.handlers.drag_end else {
            return;
        };

        let point = target.point(self.x, self.y);

        handler(point);
    }

    // keeps reporting to the target pressed on, even after the pointer leaves it
    pub fn drag(&self) -> bool {
        let Some(index) = self.dragged else {
            return false;
        };

        // a redraw since the press may have removed this target
        let Some(target) = self.targets.get(index) else {
            return false;
        };

        let Some(drag) = &target.handlers.drag else {
            return false;
        };

        let point = target.point(self.x, self.y);

        drag(point);

        true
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
    use crate::{Rectangle, Row, children};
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
            Rectangle::new()
                .width(20.0)
                .height(20.0)
                .on_hover({
                    let other = other.clone();

                    move |inside| other.set(inside)
                }),
            Rectangle::new()
                .width(40.0)
                .height(20.0)
                .on_hover({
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
}
