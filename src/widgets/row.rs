use crate::graphics::{Area, Renderer};
use crate::input::Target;
use crate::{Align, Justify, Size};

use super::{Direction, Layout, Widget};

/// children next to each other, left to right.
pub struct Row {
    layout: Layout,
}

impl Row {
    /// a row of these children, in order, see [`children!`](crate::children).
    pub fn new(children: Vec<Box<dyn Widget>>) -> Self {
        Self {
            layout: Layout::new(Direction::Row, children),
        }
    }

    /// one more child at the end, like the next entry of the vector
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.layout.push(Box::new(child));

        self
    }

    /// how wide it is, as wide as its children by default.
    pub fn width(mut self, width: impl Into<Size>) -> Self {
        self.layout.width = Some(width.into());

        self
    }

    /// how tall it is, as tall as its tallest child by default.
    pub fn height(mut self, height: impl Into<Size>) -> Self {
        self.layout.height = Some(height.into());

        self
    }

    /// empty space between each pair of children
    pub fn gap(mut self, gap: f32) -> Self {
        self.layout.set_gap(gap);

        self
    }

    /// how the free space along the row is spread.
    pub fn justify(mut self, justify: impl Into<Justify>) -> Self {
        self.layout.justify = justify.into();

        self
    }

    /// where each child sits across the row, top, middle or bottom.
    pub fn align(mut self, align: impl Into<Align>) -> Self {
        self.layout.align = align.into();

        self
    }
}

impl Widget for Row {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::build;
    use crate::scale::ScaleFactor;
    use crate::{Rectangle, children};

    #[test]
    fn children_added_one_at_a_time_lay_out_the_same() {
        let together = Row::new(children![
            Rectangle::new().width(10.0).height(10.0),
            Rectangle::new().width(20.0).height(10.0),
        ]);

        let one_by_one = Row::new(children![])
            .child(Rectangle::new().width(10.0).height(10.0))
            .child(Rectangle::new().width(20.0).height(10.0));

        let placed = |root: &Row| {
            let frame = build(root, 100, 20, 1.0, ScaleFactor::default());

            frame
                .targets
                .iter()
                .map(|target| target.area)
                .collect::<Vec<_>>()
        };

        assert_eq!(placed(&together), placed(&one_by_one));
    }
}
