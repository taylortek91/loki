use crate::graphics::{Area, Renderer};
use crate::input::Target;
use crate::{Size, Widget};

use super::Direction;
use super::layout::measure;

/*
 * children drawn over each other, the last one on top, all from the
 * stack's top-left corner; move one with Rectangle's translate
 */
/// children drawn over each other, the last one on top.
pub struct Stack {
    children: Vec<Box<dyn Widget>>,

    // none means as big as the biggest child
    width: Option<Size>,
    height: Option<Size>,
}

impl Stack {
    /// a stack of these children, in drawing order, see [`children!`](crate::children).
    pub fn new(children: Vec<Box<dyn Widget>>) -> Self {
        Self {
            children,
            width: None,
            height: None,
        }
    }

    /// one more child on top, like the next entry of the vector
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Box::new(child));

        self
    }

    /// how wide it is, as wide as its widest child by default.
    pub fn width(mut self, width: impl Into<Size>) -> Self {
        self.width = Some(width.into());

        self
    }

    /// how tall it is, as tall as its tallest child by default.
    pub fn height(mut self, height: impl Into<Size>) -> Self {
        self.height = Some(height.into());

        self
    }

    fn child_area(child: &dyn Widget, area: Area) -> Area {
        let width = child.width().resolve(area.width);
        let height = child.height_for(width).resolve(area.height);

        Area::new(area.x, area.y, width, height)
    }
}

impl Widget for Stack {
    // a column is as wide as its widest child, which is what a stack needs too
    fn width(&self) -> Size {
        let widest = measure::width(Direction::Column, &self.children, 0.0);

        self.width.unwrap_or(widest)
    }

    // and a row as tall as its tallest
    fn height(&self) -> Size {
        let tallest = measure::height(Direction::Row, &self.children, 0.0);

        self.height.unwrap_or(tallest)
    }

    fn height_for(&self, width: f32) -> Size {
        if let Some(height) = self.height {
            return height;
        }

        let mut tallest = 0.0;

        for child in &self.children {
            let child_width = child.width().resolve(width);

            match child.height_for(child_width) {
                Size::Fixed(height) => tallest = f32::max(tallest, height),
                Size::Parent => return Size::Parent,
            }
        }

        Size::Fixed(tallest)
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        for child in &self.children {
            child.draw(renderer, Self::child_area(child.as_ref(), area));
        }
    }

    // later children add their targets later, so the one on top wins
    fn collect_targets(&self, area: Area, targets: &mut Vec<Target>) {
        for child in &self.children {
            child.collect_targets(Self::child_area(child.as_ref(), area), targets);
        }
    }

    fn draw_and_collect_targets(
        &self,
        renderer: &mut Renderer,
        area: Area,
        targets: &mut Vec<Target>,
    ) {
        for child in &self.children {
            child.draw_and_collect_targets(
                renderer,
                Self::child_area(child.as_ref(), area),
                targets,
            );
        }
    }
}
