use crate::graphics::{Area, Renderer};
use crate::input::Target;
use crate::{Align, Justify, Size};

use super::{Direction, Layout, Widget};

/// children one under another, top to bottom.
pub struct Column {
    layout: Layout,
}

impl Column {
    /// a column of these children, in order, see [`children!`](crate::children).
    pub fn new(children: Vec<Box<dyn Widget>>) -> Self {
        Self {
            layout: Layout::new(Direction::Column, children),
        }
    }

    /// one more child at the end, like the next entry of the vector
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.layout.push(Box::new(child));

        self
    }

    /// how wide it is, as wide as its widest child by default.
    pub fn width(mut self, width: impl Into<Size>) -> Self {
        self.layout.width = Some(width.into());

        self
    }

    /// how tall it is, as tall as its children by default.
    pub fn height(mut self, height: impl Into<Size>) -> Self {
        self.layout.height = Some(height.into());

        self
    }

    /// empty space between each pair of children
    pub fn gap(mut self, gap: f32) -> Self {
        self.layout.set_gap(gap);

        self
    }

    /// how the free space along the column is spread.
    pub fn justify(mut self, justify: impl Into<Justify>) -> Self {
        self.layout.justify = justify.into();

        self
    }

    /// where each child sits across the column, left, middle or right.
    pub fn align(mut self, align: impl Into<Align>) -> Self {
        self.layout.align = align.into();

        self
    }
}

impl Widget for Column {
    fn width(&self) -> Size {
        self.layout.width()
    }

    fn height(&self) -> Size {
        self.layout.height()
    }

    fn height_for(&self, width: f32) -> Size {
        self.layout.height_for(width)
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        self.layout.draw(renderer, area);
    }

    fn collect_targets(&self, area: Area, targets: &mut Vec<Target>) {
        self.layout.collect_targets(area, targets);
    }

    fn draw_and_collect_targets(
        &self,
        renderer: &mut Renderer,
        area: Area,
        targets: &mut Vec<Target>,
    ) {
        self.layout
            .draw_and_collect_targets(renderer, area, targets);
    }
}
