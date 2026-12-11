use crate::Color;

/// colors that blend into each other, each stop is a spot from 0 to 1 and its color
#[derive(Debug, Clone, PartialEq)]
pub enum Gradient {
    /// 0 degrees runs bottom to top, 90 runs left to right
    Linear {
        /// where it runs: 0 degrees bottom to top, 90 left to right.
        angle: f32,
        /// each stop is a spot from 0 to 1 and its color.
        stops: Vec<(f32, Color)>,
    },

    /// from the center out to the corners
    /// from the center out to the corners, with the same kinds of stops.
    /// from the center out to the corners, with the same kinds of stops.
    Radial {
        /// each stop is a spot from 0 to 1 and its color.
        stops: Vec<(f32, Color)>,
    },
}

impl Gradient {
    /// a gradient along a line at this angle, 0 degrees runs bottom to top.
    pub fn linear<C: Into<Color>>(angle: f32, stops: impl IntoIterator<Item = (f32, C)>) -> Self {
        Self::Linear {
            angle,
            stops: collect(stops),
        }
    }

    /// a gradient from the center out to the corners.
    pub fn radial<C: Into<Color>>(stops: impl IntoIterator<Item = (f32, C)>) -> Self {
        Self::Radial {
            stops: collect(stops),
        }
    }

    /// a gradient with no stops paints nothing
    pub fn is_empty(&self) -> bool {
        match self {
            Gradient::Linear { stops, .. } | Gradient::Radial { stops } => stops.is_empty(),
        }
    }
}

// the stops can be plain hex strings like "#1e1e2e" as well as colors
fn collect<C: Into<Color>>(stops: impl IntoIterator<Item = (f32, C)>) -> Vec<(f32, Color)> {
    let mut collected = Vec::new();

    for (offset, color) in stops {
        collected.push((offset, color.into()));
    }

    collected
}
