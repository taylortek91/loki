mod offsets;
mod targets;

use crate::Size;
use crate::graphics::{Area, Renderer};
use crate::input::Target;

use super::Widget;

/// a window onto a taller child, moved by scrolling, with its offset kept by name.
pub struct ScrollArea {
    // the view builds a fresh area on every redraw, so the offset is kept under this name
    id: &'static str,

    child: Box<dyn Widget>,

    width: Size,
    height: Size,
}

impl ScrollArea {
    /// shows the child inside this much room, kept under this name.
    pub fn new(id: &'static str, child: impl Widget + 'static) -> Self {
        Self {
            id,
            child: Box::new(child),
            width: Size::Parent,
            height: Size::Parent,
        }
    }

    /// how wide the window is.
    pub fn width(mut self, width: impl Into<Size>) -> Self {
        self.width = width.into();

        self
    }

    /// how tall the window is.
    pub fn height(mut self, height: impl Into<Size>) -> Self {
        self.height = height.into();

        self
    }

    /*
     * how far the area has scrolled, read by the name it was made with:
     * 0 for one that never scrolled or was never drawn
     */
    /// how far the area with this name scrolled, 0 for one that never did.
    pub fn offset(id: &'static str) -> f32 {
        offsets::get(id)
    }

    /// moves the area with this name to an absolute scroll offset (clamped
    /// against its content when drawn), e.g. to reset a search result list or
    /// follow a keyboard selection.
    pub fn set_offset(id: &'static str, offset: f32) {
        offsets::set(id, offset.max(0.0));
    }

    /// scrolls the area with this name by a relative number of pixels.
    pub fn scroll_by(id: &'static str, delta: f32) {
        offsets::set(id, (offsets::get(id) + delta).max(0.0));
    }

    // how far the child can move up before its bottom edge meets the area's
    fn farthest(&self, area: Area) -> f32 {
        let width = self.child.width().resolve(area.width);
        let content = self.child.height_for(width).resolve(area.height);

        f32::max(content - area.height, 0.0)
    }

    // the child at its full size, moved up by the offset
    fn child_area(&self, area: Area) -> Area {
        let offset = offsets::get(self.id).clamp(0.0, self.farthest(area));

        let width = self.child.width().resolve(area.width);
        let height = self.child.height_for(width).resolve(area.height);

        Area::new(area.x, area.y - offset, width, height)
    }
}

impl Widget for ScrollArea {
    fn width(&self) -> Size {
        self.width
    }

    fn height(&self) -> Size {
        self.height
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        let mut inside = renderer.group();

        self.child.draw(&mut inside, self.child_area(area));

        renderer.clip(inside, area, 0.0.into());
    }

    fn collect_targets(&self, area: Area, targets: &mut Vec<Target>) {
        targets::collect_targets(self, area, targets);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Text;

    #[test]
    fn wrapped_text_can_scroll_inside_a_scroll_area() {
        let area = Area::new(0.0, 0.0, 60.0, 20.0);
        let text = Text::new("word ".repeat(40)).wrap();
        let scroll = ScrollArea::new("wrapped-scroll", text)
            .width(60.0)
            .height(20.0);
        assert!(scroll.farthest(area) > 0.0);

        // wrapped text inside a column must report its content height too
        let column = crate::Column::new(vec![Box::new(Text::new("word ".repeat(40)).wrap())])
            .width(crate::Parent);
        let scroll = ScrollArea::new("wrapped-column", column)
            .width(60.0)
            .height(20.0);
        assert!(scroll.farthest(area) > 0.0);
    }

    #[test]
    fn the_offset_is_read_by_name() {
        assert_eq!(ScrollArea::offset("read-by-name"), 0.0);

        offsets::set("read-by-name", 42.0);

        assert_eq!(ScrollArea::offset("read-by-name"), 42.0);
    }

    #[test]
    fn offsets_can_be_set_and_scrolled_programmatically() {
        ScrollArea::set_offset("set-by-name", 120.0);
        assert_eq!(ScrollArea::offset("set-by-name"), 120.0);
        ScrollArea::scroll_by("set-by-name", 30.0);
        assert_eq!(ScrollArea::offset("set-by-name"), 150.0);
        ScrollArea::scroll_by("set-by-name", -500.0);
        assert_eq!(ScrollArea::offset("set-by-name"), 0.0);
        ScrollArea::set_offset("set-by-name", -5.0);
        assert_eq!(ScrollArea::offset("set-by-name"), 0.0);
    }
}
