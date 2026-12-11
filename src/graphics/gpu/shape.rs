use vello::Scene;
use vello::kurbo::{self, Join, Stroke};
use vello::peniko::Fill;

use crate::graphics::{Area, BezierPath, Cap, Color, Corners, Gradient, Transform};

use super::convert::{affine, bezier, paint};

pub(super) fn fill(scene: &mut Scene, path: &BezierPath, transform: Transform, color: Color) {
    scene.fill(
        Fill::NonZero,
        affine(transform),
        paint(color),
        None,
        &bezier(path),
    );
}

pub(super) fn stroke(
    scene: &mut Scene,
    path: &BezierPath,
    transform: Transform,
    thickness: f32,
    color: Color,
    cap: Cap,
) {
    // square corners stay square instead of being rounded off by the line
    let stroke = Stroke::new(f64::from(thickness))
        .with_join(Join::Miter)
        .with_caps(line_end(cap));

    scene.stroke(
        &stroke,
        affine(transform),
        paint(color),
        None,
        &bezier(path),
    );
}

// the same line, painted with a gradient spread across the area
pub(super) fn stroke_gradient(
    scene: &mut Scene,
    path: &BezierPath,
    area: Area,
    transform: Transform,
    thickness: f32,
    gradient: &Gradient,
    cap: Cap,
) {
    let stroke = Stroke::new(f64::from(thickness))
        .with_join(Join::Miter)
        .with_caps(line_end(cap));

    let brush = super::gradient::brush(area, gradient);

    scene.stroke(&stroke, affine(transform), &brush, None, &bezier(path));
}

fn line_end(cap: Cap) -> kurbo::Cap {
    match cap {
        Cap::Butt => kurbo::Cap::Butt,
        Cap::Round => kurbo::Cap::Round,
        Cap::Square => kurbo::Cap::Square,
    }
}

// the outline route for a rounded rectangle, when the quads can't draw it
pub(super) fn rectangle(
    scene: &mut Scene,
    area: Area,
    radius: Corners,
    transform: Transform,
    color: Color,
) {
    let Some(path) = area.trace(radius) else {
        return;
    };

    fill(scene, &path, transform, color);
}

pub(super) fn border(
    scene: &mut Scene,
    area: Area,
    radius: Corners,
    thickness: f32,
    transform: Transform,
    color: Color,
) {
    let Some((path, stroke)) = border_path(area, radius, thickness) else {
        return;
    };

    scene.stroke(
        &stroke,
        affine(transform),
        paint(color),
        None,
        &bezier(&path),
    );
}

// the same border, painted with a gradient
pub(super) fn border_gradient(
    scene: &mut Scene,
    area: Area,
    radius: Corners,
    thickness: f32,
    transform: Transform,
    gradient: &Gradient,
) {
    let Some((path, stroke)) = border_path(area, radius, thickness) else {
        return;
    };

    let brush = super::gradient::brush(area, gradient);

    scene.stroke(&stroke, affine(transform), &brush, None, &bezier(&path));
}

/*
 * the path and the line of a border: a line is drawn centered on its path,
 * so the path is pulled in by half the thickness to keep the line inside
 */
fn border_path(area: Area, radius: Corners, thickness: f32) -> Option<(BezierPath, Stroke)> {
    let half_thickness = thickness / 2.0;

    let border_area = Area::new(
        area.x + half_thickness,
        area.y + half_thickness,
        area.width - thickness,
        area.height - thickness,
    );

    // the pulled in path curves tighter, but never past a square corner
    let border_radius = radius.map(|corner| f32::max(corner - half_thickness, 0.0));

    let path = border_area.trace(border_radius)?;

    let stroke = Stroke::new(f64::from(thickness))
        .with_join(Join::Miter)
        .with_caps(kurbo::Cap::Butt);

    Some((path, stroke))
}
