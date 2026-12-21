use std::sync::Arc;

use crate::graphics::image::Bitmap;
use crate::graphics::{Area, BezierPath, Cap, Color, Corners, Gradient, Renderer, Transform};

use super::Command;

impl Renderer {
    pub fn rectangle(&mut self, area: Area, color: Color, radius: Corners) {
        /*
         * an invisible fill still counts as drawing, and one before a shader
         * makes the gpu run a whole extra drawing pass each frame
         */
        if color.a == 0 {
            return;
        }

        if area.width <= 0.0 || area.height <= 0.0 {
            return;
        }

        self.commands.push(Command::Rectangle {
            area,
            radius,
            transform: self.transform,
            color,
        });
    }

    pub fn border(&mut self, area: Area, radius: Corners, thickness: f32, color: Color) {
        // a zero width line would still draw as a hairline; a negative or
        // non-finite one makes the quads shader fill the whole shape
        if !thickness.is_finite() || thickness <= 0.0 || color.a == 0 {
            return;
        }

        if area.width <= 0.0 || area.height <= 0.0 {
            return;
        }

        self.commands.push(Command::Border {
            area,
            radius,
            thickness,
            transform: self.transform,
            color,
        });
    }

    // the border painted with a gradient, spread across the rectangle like a fill's
    pub fn border_gradient(
        &mut self,
        area: Area,
        radius: Corners,
        thickness: f32,
        gradient: &Gradient,
    ) {
        if !thickness.is_finite() || thickness <= 0.0 || gradient.is_empty() {
            return;
        }

        if area.width <= 0.0 || area.height <= 0.0 {
            return;
        }

        self.commands.push(Command::BorderGradient {
            area,
            radius,
            thickness,
            transform: self.transform,
            gradient: gradient.clone(),
        });
    }

    // the same gradient, over a path of the caller's traced in the area's coordinates
    pub fn gradient_path(&mut self, path: &BezierPath, area: Area, gradient: &Gradient) {
        if gradient.is_empty() {
            return;
        }

        self.commands.push(Command::Gradient {
            path: path.clone(),
            area,
            transform: self.inside(area),
            gradient: gradient.clone(),
        });
    }

    // the gradient spreads across the rectangle, not the whole window
    pub fn gradient(&mut self, area: Area, gradient: &Gradient, radius: Corners) {
        if gradient.is_empty() {
            return;
        }

        let Some(path) = area.trace(radius) else {
            return;
        };

        self.commands.push(Command::Gradient {
            path,
            area,
            transform: self.transform,
            gradient: gradient.clone(),
        });
    }

    pub fn image(&mut self, area: Area, radius: Corners, image: Arc<Bitmap>, placement: Area) {
        // an empty rectangle shows none of the image
        if area.width <= 0.0 || area.height <= 0.0 {
            return;
        }

        let horizontal_scale = placement.width / image.width() as f32;
        let vertical_scale = placement.height / image.height() as f32;

        let image_transform = Transform::from_row(
            horizontal_scale,
            0.0,
            0.0,
            vertical_scale,
            placement.x,
            placement.y,
        );

        let transform = image_transform.post_concat(self.transform);

        // the image can reach past the rectangle, the clip keeps it inside the rounded shape
        self.commands.push(Command::Image {
            image,
            transform,
            area,
            radius,
            clip_transform: self.transform,
        });
    }

    // the path is in the area's own coordinates, with 0,0 at its top left corner
    pub fn fill_path(&mut self, path: &BezierPath, area: Area, color: Color) {
        if color.a == 0 || area.width <= 0.0 || area.height <= 0.0 {
            return;
        }

        self.commands.push(Command::Fill {
            path: path.clone(),
            transform: self.inside(area),
            color,
        });
    }

    // a line along the path in the area's coordinates, painted with a gradient
    pub fn stroke_path_gradient(
        &mut self,
        path: &BezierPath,
        area: Area,
        thickness: f32,
        gradient: &Gradient,
        cap: Cap,
    ) {
        if !thickness.is_finite() || thickness <= 0.0 || gradient.is_empty() {
            return;
        }

        self.commands.push(Command::StrokeGradient {
            path: path.clone(),
            area,
            transform: self.inside(area),
            thickness,
            gradient: gradient.clone(),
            cap,
        });
    }

    pub fn stroke_path(
        &mut self,
        path: &BezierPath,
        area: Area,
        thickness: f32,
        color: Color,
        cap: Cap,
    ) {
        if !thickness.is_finite() || thickness <= 0.0 || color.a == 0 {
            return;
        }

        self.commands.push(Command::Stroke {
            path: path.clone(),
            transform: self.inside(area),
            thickness,
            color,
            cap,
        });
    }

    // moves the path to where the area sits before scaling it like everything else
    pub(crate) fn inside(&self, area: Area) -> Transform {
        let offset = Transform::from_row(1.0, 0.0, 0.0, 1.0, area.x, area.y);

        offset.post_concat(self.transform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_border_thickness_draws_nothing() {
        let mut renderer = Renderer::new(1.0);

        renderer.border(
            Area::new(0.0, 0.0, 10.0, 10.0),
            0.0.into(),
            -2.0,
            Color::BLACK,
        );
        renderer.border(
            Area::new(0.0, 0.0, 10.0, 10.0),
            0.0.into(),
            f32::NAN,
            Color::BLACK,
        );

        assert!(renderer.finish().is_empty());
    }
}
