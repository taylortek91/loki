use vello::Scene;
use vello::kurbo::Affine;
use vello::peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageQuality};

use swash::FontRef;

use crate::graphics::Color;
use crate::graphics::letter;

use super::Gpu;

/*
 * letters normally go to the quads; this is the way vello draws them, for the
 * rare letters inside a turned clip, like text turned back upright inside a
 * rotated rectangle that clips
 */

/*
 * a hover fade makes a new picture every frame for the letters it colors,
 * so the cache is emptied now and then instead of growing without end
 */
const MAX_GLYPHS: usize = 4096;

// cap total cached pixels too, since one large glyph held in several colors is heavy
const MAX_GLYPH_BYTES: usize = 64 * 1024 * 1024;

// one letter drawn once: its pixels and where they sit from the pen on the baseline
pub(super) struct Glyph {
    image: ImageData,
    left: f32,
    top: f32,

    // bytes of the image, for the cache size cap
    bytes: usize,
}

impl Glyph {
    pub(super) fn image(&self) -> &ImageData {
        &self.image
    }
}

// the font, the letter, the size and the color, which all change the pixels
pub(super) type GlyphKey = (u64, u16, u32, u32);

impl Gpu {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_glyph(
        &mut self,
        scene: &mut Scene,
        font: FontRef<'static>,
        id: u16,
        size: f32,
        color: Color,
        x: f32,
        y: f32,
    ) {
        let key = (
            font.key.value(),
            id,
            size.to_bits(),
            u32::from_be_bytes([color.r, color.g, color.b, color.a]),
        );

        if !self.glyphs.contains_key(&key) {
            if self.glyphs.len() >= MAX_GLYPHS || self.glyph_bytes >= MAX_GLYPH_BYTES {
                self.glyphs.clear();
                self.glyph_bytes = 0;
            }

            let glyph = rasterize(font, id, size, color);

            if let Some(glyph) = &glyph {
                self.glyph_bytes += glyph.bytes;
            }

            self.glyphs.insert(key, glyph);
        }

        // a space has no pixels
        let Some(glyph) = self.glyphs.get(&key).and_then(|glyph| glyph.as_ref()) else {
            return;
        };

        // letters sit on whole pixels, so the nearest pixel is exact and stays sharp
        let brush = ImageBrush::new(glyph.image.clone()).with_quality(ImageQuality::Low);

        let placement = Affine::translate((f64::from(x + glyph.left), f64::from(y + glyph.top)));

        scene.draw_image(&brush, placement);
    }
}

fn rasterize(font: FontRef<'static>, id: u16, size: f32, color: Color) -> Option<Glyph> {
    let letter = letter::rasterize(font, id, size)?;

    let mut pixels = Vec::with_capacity(letter.coverage.len() * 4);

    for amount in letter.coverage {
        let color_alpha = u16::from(color.a);
        let coverage = u16::from(amount);

        let alpha = (color_alpha * coverage / 255) as u8;

        pixels.extend([color.r, color.g, color.b, alpha]);
    }

    let bytes = pixels.len();

    let image = ImageData {
        data: Blob::from(pixels),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: letter.width,
        height: letter.height,
    };

    Some(Glyph {
        image,
        left: letter.left,
        top: letter.top,
        bytes,
    })
}
