use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::animation::moving;
use crate::graphics::{Area, BezierPath, Cap, Corners, Renderer, image, squircle};
use crate::input::Target;
use crate::style::Kind;
use crate::{Fill, Image, Size, Widget};

use super::{Rectangle, child, corners, interaction, targets, transform};
use crate::input::interaction as input_interaction;

thread_local! {
    // read once per shader file, a shader's source doesn't change while the shell runs
    static READS_TIME: RefCell<HashMap<PathBuf, bool>> = RefCell::new(HashMap::new());
}

impl Widget for Rectangle {
    fn width(&self) -> Size {
        self.width
    }

    fn height(&self) -> Size {
        self.height
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        let resolved = resolve(self);
        let local = transform::local_resolved(&resolved, area);

        renderer.transformed(local, |renderer| {
            draw_in_place(self, &resolved, renderer, area)
        });
    }

    fn collect_targets(&self, area: Area, targets: &mut Vec<Target>) {
        targets::collect_targets(self, area, targets);
    }
}

pub(crate) struct Resolved {
    pub fill: Fill,
    pub border_thickness: f32,
    pub border_color: crate::Color,
    pub shadow: Option<crate::Shadow>,
    pub opacity: f32,
    pub rotation: f32,
    pub scale: f32,
    pub translate_x: f32,
    pub translate_y: f32,
}

pub(crate) fn resolve(rectangle: &Rectangle) -> Resolved {
    let mut resolved = Resolved {
        fill: rectangle.fill.clone(),
        border_thickness: rectangle.border_thickness,
        border_color: rectangle.border_color,
        shadow: rectangle.shadow,
        opacity: rectangle.opacity,
        rotation: rectangle.rotation,
        scale: rectangle.scale,
        translate_x: rectangle.translate_x,
        translate_y: rectangle.translate_y,
    };

    let some_focus = |resolved: &mut Resolved| {
        if let Some(id) = &rectangle.interaction.id
            && crate::input::focus::is_widget_focused(crate::input::focus::drawing(), id)
            && let Some((thickness, color)) = rectangle.focus_border
        {
            resolved.border_thickness = thickness;
            resolved.border_color = color;
        }
    };
    some_focus(&mut resolved);

    let Some(id) = &rectangle.interaction.id else {
        return resolved;
    };

    if rectangle.interaction.hover.is_empty() && rectangle.interaction.pressed.is_empty() {
        return resolved;
    }

    let state = input_interaction::state(id);

    if state.hovered {
        apply(&mut resolved, &rectangle.interaction.hover);
    }

    if state.pressed {
        apply(&mut resolved, &rectangle.interaction.pressed);
    }

    let Some(transition) = rectangle.interaction.transition else {
        // keep the focus ring visible even while hovered or pressed
        some_focus(&mut resolved);

        return resolved;
    };

    let fill_color = match &resolved.fill {
        Fill::Color(color) => Some(*color),
        _ => None,
    };

    let target = interaction::Visual {
        opacity: resolved.opacity,
        scale: resolved.scale,
        translate_x: resolved.translate_x,
        translate_y: resolved.translate_y,
        border_thickness: resolved.border_thickness,
        border_color: resolved.border_color,
        fill_color,
    };

    let animated = interaction::animate(id, target, transition);
    resolved.opacity = animated.opacity;
    resolved.scale = animated.scale;
    resolved.translate_x = animated.translate_x;
    resolved.translate_y = animated.translate_y;
    resolved.border_thickness = animated.border_thickness;
    resolved.border_color = animated.border_color;
    if let (Some(color), Fill::Color(_)) = (animated.fill_color, &resolved.fill) {
        resolved.fill = Fill::Color(color);
    }

    some_focus(&mut resolved);

    resolved
}

fn apply(resolved: &mut Resolved, overrides: &interaction::Overrides) {
    if let Some(fill) = &overrides.fill {
        resolved.fill = fill.clone();
    }
    if let Some(color) = overrides.border_color {
        resolved.border_color = color;
    }
    if let Some(thickness) = overrides.border_thickness {
        resolved.border_thickness = thickness;
    }
    if let Some(opacity) = overrides.opacity {
        resolved.opacity = opacity;
    }
    if let Some(shadow) = overrides.shadow {
        resolved.shadow = shadow;
    }
    if let Some(scale) = overrides.scale {
        resolved.scale = scale;
    }
    if let Some(x) = overrides.translate_x {
        resolved.translate_x = x;
    }
    if let Some(y) = overrides.translate_y {
        resolved.translate_y = y;
    }
}

// the drawing as if the rectangle were not rotated, scaled or moved
fn draw_in_place(rectangle: &Rectangle, resolved: &Resolved, renderer: &mut Renderer, area: Area) {
    // an invisible rectangle still pushes blur/cut/shader effects onto the
    // outer canvas before its group is discarded, so stop before drawing
    if resolved.opacity <= 0.0 {
        return;
    }

    let radius = corners::resolve(rectangle.rounding, area);

    renderer.blur(area, radius, rectangle.blur);

    // the rectangle holding a mask is still drawing into this renderer, so the cut lands in it
    if let Fill::Mask = resolved.fill {
        renderer.cut(area, radius, resolved.opacity);
    }

    // the shape of the corners, none while they are plain quarter circles
    let outline = outline(rectangle, area, radius);

    // collected apart, so a mask inside this rectangle cuts no further than its edge
    let mut group = renderer.group();

    paint(
        rectangle,
        resolved,
        &mut group,
        area,
        radius,
        outline.as_ref(),
    );

    // with a mask, only the part of it inside the shape is kept
    let Some(mask) = &rectangle.mask else {
        renderer.blend(group, resolved.opacity);

        return;
    };

    let Some(path) = mask.trace(area.width, area.height) else {
        return;
    };

    let mut inside = renderer.group();

    inside.clip_path(group, &path, area);

    renderer.blend(inside, resolved.opacity);
}

// the outline a squircle cornered rectangle draws with, none for round corners
fn outline(rectangle: &Rectangle, area: Area, radius: Corners) -> Option<BezierPath> {
    if rectangle.smoothing == 0.0 {
        return None;
    }

    squircle(area.width, area.height, radius, rectangle.smoothing)
}

fn paint(
    rectangle: &Rectangle,
    resolved: &Resolved,
    renderer: &mut Renderer,
    area: Area,
    radius: Corners,
    outline: Option<&BezierPath>,
) {
    drop_shadow(resolved, renderer, area, radius);

    match (&resolved.fill, outline) {
        // a squircle is drawn as its outline, which only vello can fill
        (Fill::Color(color), Some(path)) => renderer.fill_path(path, area, *color),
        (Fill::Color(color), None) => renderer.rectangle(area, *color, radius),

        (Fill::Gradient(gradient), Some(path)) => renderer.gradient_path(path, area, gradient),
        (Fill::Gradient(gradient), None) => renderer.gradient(area, gradient, radius),

        (Fill::Image(image), Some(path)) => {
            let mut group = renderer.group();

            paint_image(image, &mut group, area, Corners::from(0.0));

            renderer.clip_path(group, path, area);
        }

        (Fill::Image(image), None) => paint_image(image, renderer, area, radius),

        // the cut was already made in the rectangle holding this one
        (Fill::Mask, _) => {}
    }

    if let Some(shader) = &rectangle.shader {
        renderer.shader(area, shader, radius, &rectangle.shader_values);

        // the shader's time moves on, so the window keeps drawing new frames
        if reads_time(shader) {
            moving::set();
        }
    }

    inner_shadow(resolved, renderer, area, radius);

    let thickness = resolved.border_thickness;

    match (outline, &rectangle.border_gradient) {
        // the border of a squircle runs inside its outline, drawn as a line
        (Some(_), _) if thickness > 0.0 => {
            let half = thickness / 2.0;

            let inner = Area::new(
                area.x + half,
                area.y + half,
                area.width - thickness,
                area.height - thickness,
            );

            let inner_radius = radius.map(|corner| f32::max(corner - half, 0.0));

            if let Some(path) =
                squircle(inner.width, inner.height, inner_radius, rectangle.smoothing)
            {
                match &rectangle.border_gradient {
                    Some(gradient) => {
                        renderer.stroke_path_gradient(&path, inner, thickness, gradient, Cap::Butt)
                    }

                    None => renderer.stroke_path(
                        &path,
                        inner,
                        thickness,
                        resolved.border_color,
                        Cap::Butt,
                    ),
                }
            }
        }

        (None, Some(gradient)) => renderer.border_gradient(area, radius, thickness, gradient),

        (None, None) => renderer.border(area, radius, thickness, resolved.border_color),

        (Some(_), _) => {}
    }

    // one side at a time, over the border, so a divider shows on a filled edge
    for (side, color) in rectangle.border_sides.areas(area) {
        renderer.rectangle(side, color, 0.0.into());
    }

    let Some(child) = &rectangle.child else {
        return;
    };

    let child_area = child::area(rectangle, child.as_ref(), area);

    if !rectangle.clip {
        child.draw(renderer, child_area);

        return;
    }

    let mut inside = renderer.group();

    child.draw(&mut inside, child_area);

    match outline {
        Some(path) => renderer.clip_path(inside, path, area),
        None => renderer.clip(inside, area, radius),
    }
}

fn paint_image(fill: &Image, renderer: &mut Renderer, area: Area, radius: Corners) {
    // still decoding, or unreadable
    let Some(image) = image::load(&fill.path, fill.thumbnail, fill.blur) else {
        return;
    };

    let image_width = image.width() as f32;
    let image_height = image.height() as f32;

    let placement = fill.fit.place(area, image_width, image_height);

    renderer.image(area, radius, image, placement);
}

// drawn before the fill, so the fill covers the part under the rectangle
pub fn drop_shadow(resolved: &Resolved, renderer: &mut Renderer, area: Area, radius: Corners) {
    let Some(shadow) = &resolved.shadow else {
        return;
    };

    if shadow.kind != Kind::Drop {
        return;
    }

    let shadow_area = shadow.place(area);

    renderer.shadow(shadow_area, radius, shadow.tint(), shadow.blur);
}

// drawn over the fill but under the border and child
pub fn inner_shadow(resolved: &Resolved, renderer: &mut Renderer, area: Area, radius: Corners) {
    let Some(shadow) = &resolved.shadow else {
        return;
    };

    if shadow.kind != Kind::Inner {
        return;
    }

    let hole = shadow.place(area);

    renderer.inner_shadow(area, hole, radius, shadow.tint(), shadow.blur);
}

/*
 * only a shader that reads time changes between frames, so only that
 * one keeps the window drawing; any `time` word counts, even in a comment
 */
pub fn reads_time(shader: &Path) -> bool {
    READS_TIME.with_borrow_mut(|known| {
        if let Some(&reads) = known.get(shader) {
            return reads;
        }

        let source = fs::read_to_string(shader).unwrap_or_default();

        let is_name_part = |character: char| character.is_alphanumeric() || character == '_';

        let reads = source
            .split(|character| !is_name_part(character))
            .any(|word| word == "time");

        known.insert(shader.to_path_buf(), reads);

        reads
    })
}
