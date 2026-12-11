use crate::Color;
use crate::graphics::Area;

/// one side of a border: how thick it is, and its color
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// how thick it is, in logical pixels.
    pub thickness: f32,
    /// what it is painted with.
    pub color: Color,
}

impl Edge {
    /// an edge of this thickness, in this color.
    pub fn new(thickness: f32, color: impl Into<Color>) -> Self {
        Self {
            thickness,
            color: color.into(),
        }
    }
}

/*
 * a border drawn side by side, each with its own thickness and color:
 * a divider under a row, an accent on the left of the focused item
 */
/// a border drawn side by side, each with its own thickness and color.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Edges {
    /// the edge along the top, none for no border there.
    pub top: Option<Edge>,
    /// the edge along the right, none for no border there.
    pub right: Option<Edge>,
    /// the edge along the bottom, none for no border there.
    pub bottom: Option<Edge>,
    /// the edge along the left, none for no border there.
    pub left: Option<Edge>,
}

impl Edges {
    /// true when no side is set, so nothing would be drawn.
    pub fn is_empty(&self) -> bool {
        self.top.is_none() && self.right.is_none() && self.bottom.is_none() && self.left.is_none()
    }

    /*
     * where each side lands inside the area: the top and bottom sides run the
     * whole width, so the corners are theirs and the left and right sides fit
     * between them
     */
    pub(crate) fn areas(&self, area: Area) -> Vec<(Area, Color)> {
        let mut sides = Vec::new();

        let top = self.top.map_or(0.0, |edge| edge.thickness.max(0.0));
        let bottom = self.bottom.map_or(0.0, |edge| edge.thickness.max(0.0));

        // a side thicker than the area would spill out of it
        let top = top.min(area.height);
        let bottom = bottom.min(area.height - top);

        let middle = area.height - top - bottom;

        if let Some(edge) = self.top {
            sides.push((Area::new(area.x, area.y, area.width, top), edge.color));
        }

        if let Some(edge) = self.bottom {
            sides.push((
                Area::new(area.x, area.y + area.height - bottom, area.width, bottom),
                edge.color,
            ));
        }

        if let Some(edge) = self.left {
            let thickness = edge.thickness.max(0.0).min(area.width);

            sides.push((
                Area::new(area.x, area.y + top, thickness, middle),
                edge.color,
            ));
        }

        if let Some(edge) = self.right {
            let thickness = edge.thickness.max(0.0).min(area.width);

            sides.push((
                Area::new(
                    area.x + area.width - thickness,
                    area.y + top,
                    thickness,
                    middle,
                ),
                edge.color,
            ));
        }

        sides
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_sides_take_the_corners() {
        let edges = Edges {
            top: Some(Edge::new(2.0, Color::RED)),
            bottom: Some(Edge::new(3.0, Color::BLUE)),
            left: Some(Edge::new(4.0, Color::GREEN)),
            right: None,
        };

        let area = Area::new(10.0, 20.0, 100.0, 50.0);

        assert_eq!(
            edges.areas(area),
            vec![
                (Area::new(10.0, 20.0, 100.0, 2.0), Color::RED),
                (Area::new(10.0, 67.0, 100.0, 3.0), Color::BLUE),
                (Area::new(10.0, 22.0, 4.0, 45.0), Color::GREEN),
            ],
        );
    }

    #[test]
    fn a_side_thicker_than_the_area_stays_inside_it() {
        let edges = Edges {
            top: Some(Edge::new(80.0, Color::RED)),
            bottom: Some(Edge::new(80.0, Color::BLUE)),
            left: Some(Edge::new(80.0, Color::GREEN)),
            right: None,
        };

        let area = Area::new(0.0, 0.0, 20.0, 30.0);

        let sides = edges.areas(area);

        assert_eq!(sides[0].0, Area::new(0.0, 0.0, 20.0, 30.0));
        assert_eq!(sides[1].0.height, 0.0);
        assert_eq!(sides[2].0, Area::new(0.0, 30.0, 20.0, 0.0));
    }
}
