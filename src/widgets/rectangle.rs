mod child;
mod corners;
mod draw;
mod interaction;
mod targets;
mod transform;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use crate::graphics::{Color, Gradient, VALUE_ROWS};
use crate::input::Handlers;
use crate::widgets::shape::Shape;
use crate::{Align, Easing, Edges, Fill, Key, Padding, Shadow, Size};

use super::Widget;

use corners::Rounding;

// drops widget state tied to a window that closed
pub(crate) fn forget_window(scope: u32) {
    interaction::forget(scope);
}

/// the box everything is built from: a filled, bordered, rounded area that can
/// hold a child, take input and react to the pointer.
pub struct Rectangle {
    pub(crate) width: Size,
    pub(crate) height: Size,

    // how it looks
    pub(crate) fill: Fill,
    pub(crate) rounding: Rounding,
    pub(crate) border_thickness: f32,
    pub(crate) border_color: Color,

    // paints the border instead of border_color, across the rectangle like a fill
    pub(crate) border_gradient: Option<Gradient>,

    // borders drawn a side at a time, over the one above
    pub(crate) border_sides: Edges,

    pub(crate) shadow: Option<Shadow>,

    // what's drawn behind it is blurred this far, in logical pixels, 0 for none
    pub(crate) blur: f32,

    // how much the corners bend toward a squircle instead of a quarter circle, 0 for round
    pub(crate) smoothing: f32,

    // what the rectangle draws only shows inside this shape, in its own coordinates
    pub(crate) mask: Option<Box<dyn Shape>>,

    // 0 is invisible, 1 fully shown
    pub(crate) opacity: f32,

    // a fragment shader drawn over the fill, and the numbers it reads
    pub(crate) shader: Option<PathBuf>,
    pub(crate) shader_values: Vec<[f32; 4]>,

    // what sits inside it, and where
    pub(crate) child: Option<Box<dyn Widget>>,
    pub(crate) padding: Padding,
    pub(crate) child_horizontal: Align,
    pub(crate) child_vertical: Align,
    pub(crate) clip: bool,

    // moves the drawing around its center without changing the layout; rotation is in degrees
    pub(crate) rotation: f32,
    pub(crate) scale: f32,
    pub(crate) translate_x: f32,
    pub(crate) translate_y: f32,

    // keyboard focus: tab stop, optional key handler and focus ring
    pub(crate) focusable: bool,
    pub(crate) on_focus_key: Option<crate::input::focus::FocusKeyHandler>,
    pub(crate) focus_border: Option<(f32, Color)>,

    // clicks, hovers and scrolls
    pub(crate) handlers: Handlers,

    // hover/pressed styling resolved by id
    pub(crate) interaction: interaction::Interaction,

    // the label shown beside it after the pointer rests on it
    pub(crate) tooltip: Option<String>,
}

pub struct RectangleNeedsWidth;

pub struct RectangleNeedsHeight {
    pub(crate) width: Size,
}

impl Rectangle {
    /// hands out a builder that needs a width, then a height, so neither can be forgotten
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> RectangleNeedsWidth {
        RectangleNeedsWidth
    }

    // what every rectangle starts as, once it has a size
    fn from_size(width: Size, height: Size) -> Self {
        Self {
            width,
            height,

            fill: Fill::Color(Color::TRANSPARENT),
            rounding: Rounding::Square,
            border_thickness: 0.0,
            border_color: Color::TRANSPARENT,
            border_gradient: None,
            border_sides: Edges::default(),
            shadow: None,
            blur: 0.0,
            smoothing: 0.0,
            mask: None,
            opacity: 1.0,
            shader: None,
            shader_values: Vec::new(),

            child: None,
            padding: Padding::default(),
            child_horizontal: Align::Start,
            child_vertical: Align::Start,
            clip: false,

            rotation: 0.0,
            scale: 1.0,
            translate_x: 0.0,
            translate_y: 0.0,

            focusable: false,
            on_focus_key: None,
            focus_border: None,

            handlers: Handlers::default(),

            interaction: interaction::Interaction::default(),

            tooltip: None,
        }
    }

    /// what it is painted with: a color, a gradient, an image, or a mask that cuts.
    pub fn fill(mut self, fill: impl Into<Fill>) -> Self {
        self.fill = fill.into();

        self
    }

    /// a line along the inside of its edge.
    pub fn border(mut self, thickness: f32, color: impl Into<Color>) -> Self {
        self.border_thickness = thickness;
        self.border_color = color.into();

        self
    }

    /// a border painted with a gradient instead of one color, like a glass rim
    pub fn border_gradient(mut self, thickness: f32, gradient: Gradient) -> Self {
        self.border_thickness = thickness;
        self.border_gradient = Some(gradient);

        self
    }

    /// a border on one side only, drawn over the one from border
    pub fn border_top(mut self, thickness: f32, color: impl Into<Color>) -> Self {
        self.border_sides.top = Some(crate::Edge::new(thickness, color));

        self
    }

    /// a border on the right side only, drawn over the one from `border`.
    pub fn border_right(mut self, thickness: f32, color: impl Into<Color>) -> Self {
        self.border_sides.right = Some(crate::Edge::new(thickness, color));

        self
    }

    /// a border on the bottom side only, drawn over the one from `border`.
    pub fn border_bottom(mut self, thickness: f32, color: impl Into<Color>) -> Self {
        self.border_sides.bottom = Some(crate::Edge::new(thickness, color));

        self
    }

    /// a border on the left side only, drawn over the one from `border`.
    pub fn border_left(mut self, thickness: f32, color: impl Into<Color>) -> Self {
        self.border_sides.left = Some(crate::Edge::new(thickness, color));

        self
    }

    /*
     * continuous corners instead of quarter circles: the corner bends into the
     * edges without the sudden change of curvature, the shape phones use
     */
    /// continuous corners instead of quarter circles, see `smoothing`.
    pub fn squircle(mut self) -> Self {
        self.smoothing = 0.5;

        self
    }

    /// how far the corners bend toward a square, 0 is round and 1 almost square
    pub fn smoothing(mut self, smoothing: f32) -> Self {
        self.smoothing = smoothing.clamp(0.0, 1.0);

        self
    }

    /*
     * everything the rectangle draws only shows inside this shape, traced in the
     * rectangle's own coordinates: an image cut to a circle, a star, a blob.
     * unlike a Mask fill, which cuts a hole, this keeps the shape and drops the rest
     */
    /// keeps only what it draws inside the shape, traced in its own coordinates.
    pub fn mask(mut self, shape: impl Shape + 'static) -> Self {
        self.mask = Some(Box::new(shape));

        self
    }

    /// blurs what's drawn behind the rectangle, in logical pixels
    pub fn blur(mut self, amount: f32) -> Self {
        self.blur = amount;

        self
    }

    /// 0 is invisible, 1 fully shown
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;

        self
    }

    /// a soft shadow, cast behind it or along its inside edge.
    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = Some(shadow);

        self
    }

    /*
     * a wgsl, or .glsl and .frag, fragment shader drawn over the fill;
     * it gets uv, size and time, see examples/shader.rs
     */
    /// a fragment shader drawn over the fill, a wgsl or `.glsl`/`.frag` file.
    pub fn shader(mut self, path: impl Into<PathBuf>) -> Self {
        self.shader = Some(path.into());

        self
    }

    /*
     * numbers the shader reads as `values`, up to 16 rows of four,
     * like the rectangles a shader should draw; rows left out are 0
     */
    /// the numbers the shader reads, up to 16 rows of four.
    pub fn shader_values(mut self, values: Vec<[f32; 4]>) -> Self {
        assert!(
            values.len() <= VALUE_ROWS,
            "a shader takes at most {VALUE_ROWS} rows of values"
        );

        self.shader_values = values;

        self
    }

    /// what it holds, placed by `align_child` inside the padding.
    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));

        self
    }

    /// space between the edges and the child, one number for every side or a Padding for each
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();

        self
    }

    /// where the child sits inside the padding, left to right and then top to bottom
    pub fn align_child(mut self, horizontal: impl Into<Align>, vertical: impl Into<Align>) -> Self {
        self.child_horizontal = horizontal.into();
        self.child_vertical = vertical.into();

        self
    }

    /// the child only shows inside the rectangle, following its rounded corners
    pub fn clip(mut self) -> Self {
        self.clip = true;

        self
    }

    /// a label shown beside the rectangle after the pointer rests on it a moment
    pub fn tooltip(mut self, text: impl Into<String>) -> Self {
        self.tooltip = Some(text.into());

        self
    }

    /// names this rectangle so hover/pressed styling can be tracked across frames
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.interaction.id = Some(id.into());

        self
    }

    /// makes this rectangle a keyboard focus stop (requires an `id`).
    /// Tab/Shift+Tab move through focusable rectangles and text inputs in tree
    /// order; Enter and Space run its click handler.
    pub fn focusable(mut self) -> Self {
        self.focusable = true;

        self
    }

    /// handles keys while this rectangle has keyboard focus; return true when
    /// the key was used (arrows on a slider, for example). Enter/Space still
    /// activate the click handler when the key is not consumed here.
    pub fn on_focus_key(mut self, handler: impl Fn(Key) -> bool + 'static) -> Self {
        self.on_focus_key = Some(Rc::new(handler));

        self
    }

    /// draws this border (and thickness) while the rectangle has focus.
    pub fn focus_border(mut self, thickness: f32, color: impl Into<Color>) -> Self {
        self.focus_border = Some((thickness, color.into()));

        self
    }

    /// the fill while the pointer is over it.
    pub fn hover_fill(mut self, fill: impl Into<Fill>) -> Self {
        self.interaction.hover.fill = Some(fill.into());

        self
    }

    /// the fill while it is held down.
    pub fn pressed_fill(mut self, fill: impl Into<Fill>) -> Self {
        self.interaction.pressed.fill = Some(fill.into());

        self
    }

    /// the border while the pointer is over it.
    pub fn hover_border(mut self, thickness: f32, color: impl Into<Color>) -> Self {
        self.interaction.hover.border_thickness = Some(thickness);
        self.interaction.hover.border_color = Some(color.into());

        self
    }

    /// the border while it is held down.
    pub fn pressed_border(mut self, thickness: f32, color: impl Into<Color>) -> Self {
        self.interaction.pressed.border_thickness = Some(thickness);
        self.interaction.pressed.border_color = Some(color.into());

        self
    }

    /// the opacity while the pointer is over it.
    pub fn hover_opacity(mut self, opacity: f32) -> Self {
        self.interaction.hover.opacity = Some(opacity);

        self
    }

    /// the opacity while it is held down.
    pub fn pressed_opacity(mut self, opacity: f32) -> Self {
        self.interaction.pressed.opacity = Some(opacity);

        self
    }

    /// the scale while the pointer is over it.
    pub fn hover_scale(mut self, scale: f32) -> Self {
        self.interaction.hover.scale = Some(scale);

        self
    }

    /// the scale while it is held down.
    pub fn pressed_scale(mut self, scale: f32) -> Self {
        self.interaction.pressed.scale = Some(scale);

        self
    }

    /// eases between its states over this long instead of jumping.
    pub fn transition(mut self, duration: Duration) -> Self {
        self.interaction.transition = Some(interaction::Transition {
            duration,
            easing: Easing::Out,
        });

        self
    }

    /// eases between its states with this curve, see [`Easing`].
    pub fn transition_with(mut self, duration: Duration, easing: Easing) -> Self {
        self.interaction.transition = Some(interaction::Transition { duration, easing });

        self
    }
}

impl RectangleNeedsWidth {
    pub fn width(self, width: impl Into<Size>) -> RectangleNeedsHeight {
        RectangleNeedsHeight {
            width: width.into(),
        }
    }
}

impl RectangleNeedsHeight {
    pub fn height(self, height: impl Into<Size>) -> Rectangle {
        Rectangle::from_size(self.width, height.into())
    }
}
