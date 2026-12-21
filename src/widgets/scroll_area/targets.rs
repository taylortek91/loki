use std::rc::Rc;

use crate::Scroll;
use crate::graphics::Area;
use crate::input::{Handlers, PIXELS_PER_LINE, Target, clip};

use super::{ScrollArea, offsets};

const FOCUS_MARGIN: f32 = 8.0;

pub fn collect_targets(scroll_area: &ScrollArea, area: Area, targets: &mut Vec<Target>) {
    let id = scroll_area.id;
    let farthest = scroll_area.farthest(area);

    let on_scroll = move |scroll: Scroll| {
        let current = offsets::get(id).clamp(0.0, farthest);
        let moved = scroll.y * PIXELS_PER_LINE;

        let offset = (current + moved).clamp(0.0, farthest);

        offsets::set(id, offset);
    };

    let handlers = Handlers {
        scroll: Some(Rc::new(on_scroll)),
        ..Handlers::default()
    };

    // added before the child, so a child with its own on_scroll still wins
    targets.push(Target::new(area, handlers));

    let first = targets.len();

    scroll_area
        .child
        .collect_targets(scroll_area.child_area(area), targets);

    // If a Tab-focused control sits outside the viewport, bring it into view
    // and rebuild the child targets at the corrected scroll offset.
    if let Some(offset) = focus_reveal_offset(id, &targets[first..], area, farthest)
        && (offset - offsets::get(id)).abs() > 0.01
    {
        offsets::set(id, offset);
        targets.truncate(first);
        scroll_area
            .child
            .collect_targets(scroll_area.child_area(area), targets);

        // the frame was painted at the old offset, so draw again at the new one
        crate::animation::request_frame();
    }

    // the parts scrolled out of view don't react to the pointer
    clip(&mut targets[first..], area);
}

// The scroll offset needed to show a focused descendant with a small margin,
// or None when no focused target is outside the current viewport.
fn focus_reveal_offset(
    id: &'static str,
    targets: &[Target],
    area: Area,
    farthest: f32,
) -> Option<f32> {
    let window = crate::input::focus::drawing();
    let current = offsets::get(id).clamp(0.0, farthest);
    let view_top = area.y;
    let view_bottom = area.y + area.height;

    for target in targets {
        let Some(entry) = &target.focus else {
            continue;
        };
        if !crate::input::focus::entry_focused(window, entry) {
            continue;
        }

        let top = target.area.y;
        let bottom = target.area.y + target.area.height;

        if target.area.height >= area.height {
            if top < view_top {
                return Some((current + top - view_top).clamp(0.0, farthest));
            }
            if bottom > view_bottom {
                return Some((current + bottom - view_bottom).clamp(0.0, farthest));
            }
            continue;
        }

        if top < view_top + FOCUS_MARGIN {
            let next = current + top - view_top - FOCUS_MARGIN;
            return Some(next.clamp(0.0, farthest));
        }
        if bottom > view_bottom - FOCUS_MARGIN {
            let next = current + bottom - view_bottom + FOCUS_MARGIN;
            return Some(next.clamp(0.0, farthest));
        }
    }
    None
}
