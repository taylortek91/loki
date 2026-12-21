use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

use super::Bitmap;

/*
 * drawn once at the size it will be shown and then cached like any image;
 * drawing the paths again every frame cost a full launcher of icons most of
 * its frame
 */
// the size used when the caller doesn't know how big the svg will be shown
const DEFAULT_LONGEST_SIDE: f32 = 256.0;

// a huge display size must not ask resvg for an enormous bitmap
const MAX_LONGEST_SIDE: f32 = 4096.0;

#[cfg(test)]
pub fn rasterize(bytes: &[u8]) -> Option<Bitmap> {
    rasterize_to(bytes, DEFAULT_LONGEST_SIDE)
}

// rasterizes an svg with its longest side at about this many pixels
pub fn rasterize_to(bytes: &[u8], longest_side: f32) -> Option<Bitmap> {
    let tree = Tree::from_data(bytes, &Options::default()).ok()?;

    let size = tree.size();

    let longest_side = if longest_side.is_finite() {
        longest_side.clamp(1.0, MAX_LONGEST_SIDE)
    } else {
        DEFAULT_LONGEST_SIDE
    };

    let scale = longest_side / size.width().max(size.height());

    let width = (size.width() * scale).ceil() as u32;
    let height = (size.height() * scale).ceil() as u32;

    // none for an svg with no size to draw at
    let mut pixmap = Pixmap::new(width, height)?;

    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    // tiny-skia keeps premultiplied alpha, a bitmap holds plain alpha
    let mut pixels = Vec::with_capacity(pixmap.data().len());

    for pixel in pixmap.pixels() {
        let plain = pixel.demultiply();

        pixels.extend([plain.red(), plain.green(), plain.blue(), plain.alpha()]);
    }

    let bitmap = Bitmap {
        width,
        height,
        pixels: Arc::new(pixels),
    };

    Some(bitmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_longest_side() {
        let bytes = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red" fill-opacity="0.5"/></svg>"#;

        let image = rasterize(bytes).expect("failed to rasterize the test svg");

        assert_eq!((image.width, image.height), (256, 128));

        // plain alpha, not premultiplied
        assert_eq!(&image.pixels[0..4], &[255, 0, 0, 128]);
    }

    #[test]
    fn rasterizes_at_the_requested_display_size() {
        let bytes = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#;

        let image = rasterize_to(bytes, 64.0).expect("failed to rasterize the test svg");
        assert_eq!((image.width, image.height), (64, 32));

        let huge = rasterize_to(bytes, 1e9).expect("failed to rasterize the test svg");
        assert_eq!((huge.width, huge.height), (4096, 2048));
    }
}
