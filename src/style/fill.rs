use crate::{Color, Gradient, Image};

#[derive(Clone)]
/// what paints a rectangle: a color, a gradient, an image, or a mask that cuts.
pub enum Fill {
    /// one flat color.
    Color(Color),

    /// colors blended into each other.
    Gradient(Gradient),

    /// a picture from a file.
    Image(Image),

    /// paints nothing and cuts its shape out of the rectangle holding it
    Mask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// a fill that paints nothing and instead cuts its shape out of what is under it.
pub struct Mask;

impl From<Color> for Fill {
    fn from(color: Color) -> Self {
        Self::Color(color)
    }
}

// a string is a hex color like "#1e1e2e"
impl From<&str> for Fill {
    fn from(hex: &str) -> Self {
        Self::Color(Color::from(hex))
    }
}

impl From<Gradient> for Fill {
    fn from(gradient: Gradient) -> Self {
        Self::Gradient(gradient)
    }
}

impl From<super::Image> for Fill {
    fn from(image: Image) -> Self {
        Self::Image(image)
    }
}

impl From<Mask> for Fill {
    fn from(_: Mask) -> Self {
        Self::Mask
    }
}
