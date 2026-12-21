use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::animation::request_frame;
use crate::graphics::Color;
use crate::style::Shadow;
use crate::{Easing, Fill};

#[derive(Clone, Default)]
pub struct Overrides {
    pub fill: Option<Fill>,
    pub border_color: Option<Color>,
    pub border_thickness: Option<f32>,
    pub opacity: Option<f32>,
    pub shadow: Option<Option<Shadow>>,
    pub scale: Option<f32>,
    pub translate_x: Option<f32>,
    pub translate_y: Option<f32>,
}

impl Overrides {
    pub fn is_empty(&self) -> bool {
        self.fill.is_none()
            && self.border_color.is_none()
            && self.border_thickness.is_none()
            && self.opacity.is_none()
            && self.shadow.is_none()
            && self.scale.is_none()
            && self.translate_x.is_none()
            && self.translate_y.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub duration: Duration,
    pub easing: Easing,
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            duration: Duration::from_millis(120),
            easing: Easing::Out,
        }
    }
}

#[derive(Clone, Default)]
pub struct Interaction {
    pub id: Option<String>,
    pub hover: Overrides,
    pub pressed: Overrides,
    pub transition: Option<Transition>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visual {
    pub opacity: f32,
    pub scale: f32,
    pub translate_x: f32,
    pub translate_y: f32,
    pub border_thickness: f32,
    pub border_color: Color,
    pub fill_color: Option<Color>,
}

#[derive(Debug, Clone, Copy)]
struct Anim {
    from: Visual,
    to: Visual,
    started: Instant,
    duration: Duration,
    easing: Easing,
}

thread_local! {
    static ANIMS: RefCell<HashMap<(u32, String), Anim>> = RefCell::new(HashMap::new());
}

pub fn animate(id: &str, target: Visual, transition: Transition) -> Visual {
    let key = (crate::state::State::scope(), id.to_owned());

    ANIMS.with_borrow_mut(|anims| {
        let now = Instant::now();
        let anim = anims.entry(key).or_insert(Anim {
            from: target,
            to: target,
            started: now,
            duration: transition.duration,
            easing: transition.easing,
        });

        if anim.to != target
            || anim.duration != transition.duration
            || anim.easing != transition.easing
        {
            let current = current(*anim, now);
            *anim = Anim {
                from: current,
                to: target,
                started: now,
                duration: transition.duration,
                easing: transition.easing,
            };
        }

        let value = current(*anim, now);
        if progress(*anim, now) < 1.0 {
            request_frame();
        }
        value
    })
}

// drops the animations of a window that closed
pub(crate) fn forget(scope: u32) {
    ANIMS.with_borrow_mut(|anims| {
        anims.retain(|(window, _), _| *window != scope);
    });
}

fn progress(anim: Anim, now: Instant) -> f32 {
    if anim.duration.is_zero() {
        return 1.0;
    }
    let elapsed = now.saturating_duration_since(anim.started).as_secs_f32();
    let total = anim.duration.as_secs_f32();
    (elapsed / total).min(1.0)
}

fn current(anim: Anim, now: Instant) -> Visual {
    let t = anim.easing.apply(progress(anim, now));
    Visual {
        opacity: lerp(anim.from.opacity, anim.to.opacity, t),
        scale: lerp(anim.from.scale, anim.to.scale, t),
        translate_x: lerp(anim.from.translate_x, anim.to.translate_x, t),
        translate_y: lerp(anim.from.translate_y, anim.to.translate_y, t),
        border_thickness: lerp(anim.from.border_thickness, anim.to.border_thickness, t),
        border_color: blend_color(anim.from.border_color, anim.to.border_color, t),
        fill_color: match (anim.from.fill_color, anim.to.fill_color) {
            (Some(a), Some(b)) => Some(blend_color(a, b, t)),
            _ => anim.to.fill_color,
        },
    }
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn blend_channel(from: u8, to: u8, t: f32) -> u8 {
    (f32::from(from) + (f32::from(to) - f32::from(from)) * t).round() as u8
}

fn blend_color(from: Color, to: Color, t: f32) -> Color {
    Color::rgba(
        blend_channel(from.r, to.r, t),
        blend_channel(from.g, to.g, t),
        blend_channel(from.b, to.b, t),
        blend_channel(from.a, to.a, t),
    )
}
