use vello::Scene;
use vello::kurbo::{Affine, Shape};
use vello::peniko::{Fill, ImageAlphaType, ImageBrush, ImageData, ImageQuality};
use vello::wgpu::{Extent3d, Origin3d, TexelCopyTextureInfo, Texture, TextureAspect};

use crate::graphics::{BezierPath, Transform};

use super::convert::{affine, bezier};
use super::{Gpu, texture};

// a blur wider than this would make the shader loop far too long
const MAX_REACH: f32 = 256.0;

// how far one blur pass reaches along each screen axis. the transform can
// rotate or skew, so use each column's length instead of the signed matrix
// entries, which can be negative after a turn
fn blur_reach(transform: Transform, amount: f32) -> (f32, f32) {
    if !amount.is_finite() || amount <= 0.0 {
        return (0.0, 0.0);
    }

    let scale_x = transform.sx.hypot(transform.ky);
    let scale_y = transform.kx.hypot(transform.sy);

    let reach = |scale: f32| (scale * amount).round().clamp(0.0, MAX_REACH);

    (reach(scale_x), reach(scale_y))
}

impl Gpu {
    /*
     * blurs a copy of what the canvas holds inside the path,
     * then adds it to the scene cut to the path, and hands back the copy vello now reads from
     */
    pub(super) fn blur(
        &mut self,
        canvas: &Texture,
        scene: &mut Scene,
        path: &BezierPath,
        transform: Transform,
        amount: f32,
    ) -> Option<ImageData> {
        if !amount.is_finite() || amount <= 0.0 {
            return None;
        }

        let (horizontal_reach, vertical_reach) = blur_reach(transform, amount);

        let transform = affine(transform);

        let shape = transform * bezier(path);

        let bounds = shape.bounding_box();

        // a rectangle hanging past the window edge only blurs the part inside
        let left = f64::max(bounds.x0.floor(), 0.0);
        let top = f64::max(bounds.y0.floor(), 0.0);
        let right = f64::min(bounds.x1.ceil(), f64::from(canvas.width()));
        let bottom = f64::min(bounds.y1.ceil(), f64::from(canvas.height()));

        if right <= left || bottom <= top {
            return None;
        }

        let x = left as u32;
        let y = top as u32;
        let width = (right - left) as u32;
        let height = (bottom - top) as u32;

        let first = texture::blur(&self.device, width, height);
        let second = texture::blur(&self.device, width, height);

        let mut encoder = self.take_encoder();

        let area = TexelCopyTextureInfo {
            texture: canvas,
            mip_level: 0,
            origin: Origin3d { x, y, z: 0 },
            aspect: TextureAspect::All,
        };

        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };

        encoder.copy_texture_to_texture(area, first.as_image_copy(), size);

        let first_view = texture::view(&first);
        let second_view = texture::view(&second);

        // three box blurs in a row look close to a gaussian blur
        for _ in 0..3 {
            let along_row = [1.0, 0.0, horizontal_reach, 0.0];
            let along_column = [0.0, 1.0, vertical_reach, 0.0];

            self.box_blur.run(
                &self.device,
                &mut encoder,
                &first_view,
                &second_view,
                along_row,
            );

            self.box_blur.run(
                &self.device,
                &mut encoder,
                &second_view,
                &first_view,
                along_column,
            );
        }

        self.keep_encoder(encoder);

        let mut blurred = self.vello().register_texture(first);

        // the copy came from the canvas, which keeps its colors premultiplied
        blurred.alpha_type = ImageAlphaType::AlphaPremultiplied;

        // the copy lines up with real pixels, so no smoothing is needed
        let brush = ImageBrush::new(blurred.clone()).with_quality(ImageQuality::Low);

        let position = Affine::translate((left, top));

        scene.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &shape);

        scene.draw_image(&brush, position);

        scene.pop_layer();

        Some(blurred)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_reach_stays_positive_when_turned() {
        for angle in [0.0, 30.0, 90.0, 135.0, 180.0, 270.0] {
            let (x, y) = blur_reach(Transform::from_rotate(angle), 4.0);

            assert!((x - 4.0).abs() < 0.001, "x reach at {angle}: {x}");
            assert!((y - 4.0).abs() < 0.001, "y reach at {angle}: {y}");
        }
    }

    #[test]
    fn blur_reach_rejects_bad_amounts_and_caps_huge_ones() {
        let transform = Transform::IDENTITY;

        assert_eq!(blur_reach(transform, -1.0), (0.0, 0.0));
        assert_eq!(blur_reach(transform, f32::NAN), (0.0, 0.0));
        assert_eq!(blur_reach(transform, f32::INFINITY), (0.0, 0.0));
        assert_eq!(blur_reach(transform, 10_000.0), (MAX_REACH, MAX_REACH));
    }
}
