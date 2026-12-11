use crate::Color;
use crate::graphics::Area;

#[derive(Clone, Copy)]
/// a soft shadow, behind a shape or along its inside edge.
pub struct Shadow {
    pub(crate) color: Color,
    pub(crate) opacity: f32,
    pub(crate) blur: f32,

    pub(crate) x: f32,
    pub(crate) y: f32,

    pub(crate) kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    // cast behind the rectangle, onto whatever is under it
    #[default]
    Drop,

    // along the inside edge, as if the rectangle were pressed in
    Inner,
}

impl Shadow {
    /// a shadow cast behind the shape, onto what is under it.
    pub fn drop(color: impl Into<Color>) -> Self {
        Self::new(color.into(), Kind::Drop)
    }

    /// a shadow along the inside edge, as if the shape were pressed in.
    pub fn inner(color: impl Into<Color>) -> Self {
        Self::new(color.into(), Kind::Inner)
    }

    /// thins it out, from 0 to 1.
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;

        self
    }

    /// how far it fades, in logical pixels.
    pub fn blur(mut self, amount: f32) -> Self {
        self.blur = amount;

        self
    }

    /// moves it from the shape, in logical pixels.
    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.x = x;
        self.y = y;

        self
    }

    fn new(color: Color, kind: Kind) -> Self {
        Self {
            color,
            opacity: 1.0,
            blur: 0.0,
            x: 0.0,
            y: 0.0,
            kind,
        }
    }

    // opacity thins out whatever alpha the color already has
    pub(crate) fn tint(&self) -> Color {
        let opacity = f32::clamp(self.opacity, 0.0, 1.0);

        let alpha = f32::from(self.color.a) * opacity;

        Color::rgba(
            self.color.r,
            self.color.g,
            self.color.b,
            alpha.round() as u8,
        )
    }

    pub(crate) fn place(&self, area: Area) -> Area {
        Area::new(area.x + self.x, area.y + self.y, area.width, area.height)
    }
}
