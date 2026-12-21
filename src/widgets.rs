mod canvas;
mod column;
mod icon;
mod layout;
mod menu;
mod popup;
mod rectangle;
mod row;
mod scroll_area;
mod shape;
mod stack;
mod text;
mod text_input;
mod tooltip;

use crate::Size;
use crate::graphics::{Area, Renderer};
use crate::input::Target;

pub use canvas::Canvas;
pub use column::Column;
pub use icon::Icon;
pub use layout::{Direction, Layout};
pub use menu::{Menu, MenuEvent, MenuItem};
pub use popup::Popup;
pub use rectangle::Rectangle;
pub use row::Row;
pub use scroll_area::ScrollArea;
pub use shape::{Arc, Circle, Line, Path, Shape};
pub use stack::Stack;
pub use text::Text;
pub use text_input::TextInput;
pub use tooltip::Tooltip;

// drops widget state tied to a window that closed
pub(crate) fn forget_window(scope: u32) {
    rectangle::forget_window(scope);
}

/// anything that can sit in a window: it has a size, draws, and can take input.
pub trait Widget {
    /// how wide it wants to be.
    fn width(&self) -> Size;

    /// how tall it wants to be.
    fn height(&self) -> Size;

    /// how tall it wants to be in this width, for content whose height depends on wrapping.
    fn height_for(&self, _width: f32) -> Size {
        self.height()
    }

    /// draws it inside this area.
    fn draw(&self, renderer: &mut Renderer, area: Area);

    /// draws it and adds where it takes input, which windows call instead of draw.
    fn draw_and_collect_targets(
        &self,
        renderer: &mut Renderer,
        area: Area,
        targets: &mut Vec<Target>,
    ) {
        self.draw(renderer, area);

        self.collect_targets(area, targets);
    }

    /// widgets that react to the pointer add their area, containers pass theirs on to children
    fn collect_targets(&self, _: Area, _: &mut Vec<Target>) {}
}
