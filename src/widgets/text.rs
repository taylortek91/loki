mod cached;
mod lines;

use swash::FontRef;

use crate::graphics::{Area, Renderer, font};
use crate::{Color, Size, Weight};

use super::Widget;

use lines::Rules;

/// a run of words drawn with one font, size and color.
pub struct Text {
    content: String,
    size: f32,
    color: Color,
    font: Option<String>,
    weight: Weight,
    rules: Rules,

    // sized by the letters' own shapes instead of their advance, so an icon centers exactly
    tight: bool,
}

impl Text {
    /// the text, 16 pixels black by default.
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            size: 16.0,
            color: Color::BLACK,
            font: None,
            weight: Weight::Regular,
            rules: Rules::default(),
            tight: false,
        }
    }

    /// the height of the letters, in logical pixels.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;

        self
    }

    /// what the letters are painted with.
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;

        self
    }

    /// the font family, found through fontconfig.
    pub fn font(mut self, family: &str) -> Self {
        self.font = Some(String::from(family));

        self
    }

    /// how heavy the letters are, see [`Weight`].
    pub fn weight(mut self, weight: impl Into<Weight>) -> Self {
        self.weight = weight.into();

        self
    }

    /// breaks long lines onto more lines instead of running past the width.
    pub fn wrap(mut self) -> Self {
        self.rules.wrap = true;

        self
    }

    /// cuts a line that does not fit and ends it with an ellipsis.
    pub fn elide(mut self) -> Self {
        self.rules.elide = true;

        self
    }

    /// keeps at most this many lines, the rest is cut with an ellipsis.
    pub fn max_lines(mut self, count: usize) -> Self {
        self.rules.max_lines = Some(count);

        self
    }

    /// measures by the letters' ink instead of their advance, so an icon centers exactly.
    pub fn tight(mut self) -> Self {
        self.tight = true;

        self
    }

    /// how tall it is once laid out in this width, for wrapped text whose height depends on it
    pub fn height_in(&self, width: f32) -> f32 {
        let font = self.face();

        let arranged = cached::split_into_lines(&self.content, font, self.size, width, self.rules);

        lines::stack_height(font, self.size, arranged.len())
    }

    fn face(&self) -> FontRef<'static> {
        font::load_weighted(self.font.as_deref(), self.weight)
    }
}

impl Widget for Text {
    fn width(&self) -> Size {
        // wrapped or elided text takes the width it is given and fits itself into it
        if self.rules.wrap || self.rules.elide {
            return Size::Parent;
        }

        if self.tight {
            let (left, right) = cached::find_ink(&self.content, self.face(), self.size);

            return Size::Fixed(right - left);
        }

        Size::Fixed(cached::measure(&self.content, self.face(), self.size))
    }

    fn height_for(&self, width: f32) -> Size {
        Size::Fixed(self.height_in(width))
    }

    fn height(&self) -> Size {
        /*
         * the width is only known when drawing,
         * so wrapped text without a line limit cannot know its height yet
         */
        let count = match (self.rules.wrap, self.rules.max_lines) {
            (false, None) => self.content.split('\n').count(),
            (false, Some(limit)) => self.content.split('\n').count().min(limit),
            (true, Some(count)) => count,
            (true, None) => return Size::Parent,
        };

        Size::Fixed(lines::stack_height(self.face(), self.size, count))
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        let font = self.face();

        // the ink starts at the area's left edge, not the pen
        let area = if self.tight {
            let (left, _) = cached::find_ink(&self.content, font, self.size);

            Area::new(area.x - left, area.y, area.width, area.height)
        } else {
            area
        };

        let arranged =
            cached::split_into_lines(&self.content, font, self.size, area.width, self.rules);

        let line_height = lines::height(font, self.size);
        let spacing = lines::spacing(font, self.size);

        let mut top = area.y;

        for line in arranged {
            let line_area = Area::new(area.x, top, area.width, line_height);

            renderer.text(&line, font, self.size, self.color, line_area);

            top += spacing;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_newlines_count_as_lines_in_height() {
        let one = match Text::new("a").height() {
            Size::Fixed(height) => height,
            Size::Parent => panic!("plain text should have a fixed height"),
        };

        let two = match Text::new("a\nb").height() {
            Size::Fixed(height) => height,
            Size::Parent => panic!("multiline text should have a fixed height"),
        };

        assert!(two > one * 1.5);
    }
}
