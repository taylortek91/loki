use crate::graphics::{Area, Corners, Renderer, image};
use crate::icons::Icons;
use crate::style::Fit;
use crate::{Color, Size, Widget};

/*
 * an icon from the desktop's icon theme, drawn square and kept whole:
 * "folder-open" finds whatever file the theme has for it, and a name that
 * is a path draws that file.
 */
/// an icon from the desktop's icon theme, drawn square.
pub struct Icon {
    name: String,
    size: f32,

    // drawn behind the icon, none for just the icon
    background: Option<Color>,
    radius: f32,
}

impl Icon {
    /// the icon with this theme name, like "folder-open", 16 pixels by default.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            size: 16.0,
            background: None,
            radius: 0.0,
        }
    }

    /// the icon is square, this is both its width and its height
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;

        self
    }

    /// a rounded square behind the icon, for icons drawn on something
    pub fn background(mut self, color: impl Into<Color>, radius: f32) -> Self {
        self.background = Some(color.into());
        self.radius = radius;

        self
    }
}

impl Widget for Icon {
    fn width(&self) -> Size {
        Size::Fixed(self.size)
    }

    fn height(&self) -> Size {
        Size::Fixed(self.size)
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        if let Some(background) = self.background {
            renderer.rectangle(area, background, self.radius.into());
        }

        // pick the icon and decode it for the real pixels on screen, so it stays
        // sharp on HiDPI outputs
        let pixels = (self.size * renderer.scale()).ceil().max(1.0) as u32;

        // an icon the theme does not have draws nothing, the rest of the shell stays
        let Some(path) = Icons::path(&self.name, pixels) else {
            return;
        };

        // a small copy is enough for an icon, and decodes far quicker
        let Some(image) = image::load(&path, Some((pixels, pixels)), 0) else {
            return;
        };

        let placement = Fit::Contain.place(area, image.width() as f32, image.height() as f32);

        renderer.image(area, Corners::from(0.0), image, placement);
    }
}
