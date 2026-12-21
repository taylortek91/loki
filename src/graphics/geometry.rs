use super::{BezierPath, PathBuilder};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        let right = self.x + self.width;
        let bottom = self.y + self.height;

        let inside_horizontally = x >= self.x && x < right;
        let inside_vertically = y >= self.y && y < bottom;

        inside_horizontally && inside_vertically
    }

    // the part both rectangles cover, empty when they don't meet
    pub fn intersect(self, other: Area) -> Area {
        let left = f32::max(self.x, other.x);
        let top = f32::max(self.y, other.y);
        let right = f32::min(self.x + self.width, other.x + other.width);
        let bottom = f32::min(self.y + self.height, other.y + other.height);

        let width = f32::max(right - left, 0.0);
        let height = f32::max(bottom - top, 0.0);

        Area::new(left, top, width, height)
    }

    pub fn trace(self, radius: Corners) -> Option<BezierPath> {
        if !self.x.is_finite()
            || !self.y.is_finite()
            || !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
        {
            return None;
        }

        // a radius past half a side would make the corners overlap, and a
        // negative one would fold the outline back on itself
        let shortest_half = f32::min(self.width, self.height) / 2.0;

        let Corners {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        } = radius.map(|corner| {
            if corner.is_finite() {
                corner.clamp(0.0, shortest_half)
            } else {
                0.0
            }
        });

        let left = self.x;
        let top = self.y;
        let right = self.x + self.width;
        let bottom = self.y + self.height;

        // 0.5523 is how far a curve's handles reach to bend it into a quarter circle
        let handle = |corner: f32| corner * (1.0 - 0.5523);

        let mut path = PathBuilder::new();

        path.move_to(left + top_left, top);
        path.line_to(right - top_right, top);
        path.cubic_to(
            right - handle(top_right),
            top,
            right,
            top + handle(top_right),
            right,
            top + top_right,
        );
        path.line_to(right, bottom - bottom_right);
        path.cubic_to(
            right,
            bottom - handle(bottom_right),
            right - handle(bottom_right),
            bottom,
            right - bottom_right,
            bottom,
        );
        path.line_to(left + bottom_left, bottom);
        path.cubic_to(
            left + handle(bottom_left),
            bottom,
            left,
            bottom - handle(bottom_left),
            left,
            bottom - bottom_left,
        );
        path.line_to(left, top + top_left);
        path.cubic_to(
            left,
            top + handle(top_left),
            left + handle(top_left),
            top,
            left + top_left,
            top,
        );
        path.close();

        path.finish()
    }
}

/*
 * the outline of a rectangle with continuous corners, in its own coordinates
 * from 0,0: instead of a quarter circle each corner follows a superellipse,
 * which bends into the straight edges without the sudden change of curvature
 * that makes round corners look cut off. smoothing 0 is the plain rounded
 * rectangle, 1 bends almost to a square, 0.5 is the shape phones use.
 */
pub fn squircle(width: f32, height: f32, radius: Corners, smoothing: f32) -> Option<BezierPath> {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return None;
    }

    let smoothing = if smoothing.is_finite() {
        smoothing.clamp(0.0, 1.0)
    } else {
        0.0
    };

    let shortest_half = f32::min(width, height) / 2.0;

    let radius = radius.map(|corner| {
        if corner.is_finite() {
            corner.clamp(0.0, shortest_half)
        } else {
            0.0
        }
    });

    let Corners {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    } = radius;

    // how square the corners bulge: 2 is an ellipse, bigger is flatter
    let exponent = 2.0 + smoothing * 6.0;

    // a corner is sampled from one edge to the next, `from` being the angle it starts at
    const STEPS: usize = 24;

    let corner = |path: &mut PathBuilder, x: f32, y: f32, radius: f32, from: f32| {
        for step in 1..=STEPS {
            let angle = from + step as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;

            let (sin, cos) = angle.sin_cos();

            let point_x = x + radius * cos.signum() * cos.abs().powf(2.0 / exponent);
            let point_y = y + radius * sin.signum() * sin.abs().powf(2.0 / exponent);

            path.line_to(point_x, point_y);
        }
    };

    use std::f32::consts::PI;

    let mut path = PathBuilder::new();

    // the same way around as trace: along the top, then the corners clockwise
    path.move_to(top_left, 0.0);
    path.line_to(width - top_right, 0.0);
    corner(
        &mut path,
        width - top_right,
        top_right,
        top_right,
        -PI / 2.0,
    );
    path.line_to(width, height - bottom_right);
    corner(
        &mut path,
        width - bottom_right,
        height - bottom_right,
        bottom_right,
        0.0,
    );
    path.line_to(bottom_left, height);
    corner(
        &mut path,
        bottom_left,
        height - bottom_left,
        bottom_left,
        PI / 2.0,
    );
    path.line_to(0.0, top_left);
    corner(&mut path, top_left, top_left, top_left, PI);
    path.close();

    path.finish()
}

// how far each corner of a rectangle curves
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Corners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl Corners {
    pub fn map(self, change: impl Fn(f32) -> f32) -> Self {
        Self {
            top_left: change(self.top_left),
            top_right: change(self.top_right),
            bottom_right: change(self.bottom_right),
            bottom_left: change(self.bottom_left),
        }
    }

    pub fn largest(self) -> f32 {
        self.to_array().into_iter().fold(0.0, f32::max)
    }

    // clockwise from the top left, the order quads.wgsl reads them in
    pub fn to_array(self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }
}

impl From<f32> for Corners {
    fn from(radius: f32) -> Self {
        Self {
            top_left: radius,
            top_right: radius,
            bottom_right: radius,
            bottom_left: radius,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::path::Segment;

    // the points a path visits, curves counted by their end point
    fn points(path: &BezierPath) -> Vec<(f32, f32)> {
        path.segments
            .iter()
            .filter_map(|segment| match segment {
                Segment::MoveTo(x, y)
                | Segment::LineTo(x, y)
                | Segment::QuadTo(_, _, x, y)
                | Segment::CubicTo(_, _, _, _, x, y) => Some((*x, *y)),
                Segment::Close => None,
            })
            .collect()
    }

    // how far the outline goes from the center of the top left corner,
    // only counting the points that belong to that corner
    fn corner_reach(path: &BezierPath, center_x: f32, center_y: f32) -> f32 {
        points(path)
            .into_iter()
            .filter(|(x, y)| *x <= center_x + 0.01 && *y <= center_y + 0.01)
            .map(|(x, y)| (x - center_x).hypot(y - center_y))
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_squircle_bulges_past_a_circle_into_its_corner() {
        let area = Area::new(0.0, 0.0, 100.0, 100.0);
        let radius = Corners::from(20.0);

        let round = area.trace(radius).unwrap();
        let squircle = squircle(100.0, 100.0, radius, 0.5).unwrap();

        // the corner center is 20 in from both edges
        let round_reach = corner_reach(&round, 20.0, 20.0);
        let squircle_reach = corner_reach(&squircle, 20.0, 20.0);

        // a circle stays at its radius, the squircle reaches beyond it toward the corner
        assert!((round_reach - 20.0).abs() < 0.5);
        assert!(squircle_reach > round_reach + 1.0);
    }

    #[test]
    fn square_corners_stay_square() {
        let path = squircle(100.0, 50.0, Corners::from(0.0), 0.5).unwrap();

        let points = points(&path);

        let left = points
            .iter()
            .fold(f32::INFINITY, |min, (x, _)| f32::min(min, *x));
        let top = points
            .iter()
            .fold(f32::INFINITY, |min, (_, y)| f32::min(min, *y));
        let right = points.iter().fold(0.0, |max, (x, _)| f32::max(max, *x));
        let bottom = points.iter().fold(0.0, |max, (_, y)| f32::max(max, *y));

        assert_eq!((left, top), (0.0, 0.0));
        assert_eq!((right, bottom), (100.0, 50.0));
    }
}
