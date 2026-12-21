use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use crate::animation::request_frame;
use crate::graphics::{Area, Color, Renderer};
use crate::input::Target;
use crate::{
    Full, Horizontal, Keyboard, Layer, LayerWindow, Parent, Size, Text, Vertical, Widget, Zone,
};

// how long the pointer rests on a widget before its tooltip shows
const DELAY: Duration = Duration::from_millis(500);

// the tooltip stays this far from the widget it belongs to
const OFFSET: f32 = 4.0;

// the space between the text and the tooltip's edge
const PADDING_X: f32 = 8.0;
const PADDING_Y: f32 = 4.0;

const RADIUS: f32 = 6.0;

/*
 * one tooltip at a time for the whole shell: the widget under the pointer
 * asks for it and a click-through window on every monitor draws it. it is
 * kept in the shell's own scope (0), since the widget that asks and the
 * window that draws are different windows
 */
#[derive(Default)]
struct Kept {
    // set while the pointer rests on a widget, before the delay is over
    pending: Option<Pending>,
    shown: Option<Anchor>,

    // bumped on every change, so a delay that is over for an old hover does nothing
    generation: u64,
}

struct Pending {
    anchor: Anchor,
    generation: u64,
}

#[derive(Clone, PartialEq)]
struct Anchor {
    text: String,
    area: Area,
}

// the state's name in the store
const NAME: &str = "tooltip";

// the generation whose delay is over, set by the waiting thread, which cannot
// reach the store itself: the next frame moves the tooltip from pending to shown
static READY: AtomicU64 = AtomicU64::new(0);

// the newest generation, so a stale delay that wakes late does not wake every window
static LATEST: AtomicU64 = AtomicU64::new(0);

/*
 * one shared timer thread for the whole shell: rapid hovering over widgets
 * only sends it a new generation instead of spawning a sleeping thread each
 * time. the newest generation restarts the delay, and only the one that is
 * still latest when the delay runs out wakes the windows.
 */
static TIMER: LazyLock<Sender<u64>> = LazyLock::new(|| {
    let (sender, receiver) = mpsc::channel::<u64>();

    let spawned = std::thread::Builder::new()
        .name(String::from("loki-tooltip"))
        .spawn(move || {
            while let Ok(mut generation) = receiver.recv() {
                loop {
                    match receiver.recv_timeout(DELAY) {
                        Ok(newer) => generation = newer,

                        Err(RecvTimeoutError::Timeout) => {
                            if generation != 0 && LATEST.load(Ordering::Relaxed) == generation {
                                READY.fetch_max(generation, Ordering::Relaxed);
                                crate::changes::mark_all();
                            }

                            break;
                        }

                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
        });

    if let Err(error) = spawned {
        eprintln!("loki: failed to start the tooltip timer: {error}");
    }

    sender
});

// arms the shared timer for this generation
fn arm(generation: u64) {
    if let Err(error) = TIMER.send(generation) {
        eprintln!("loki: the tooltip timer stopped: {error}");
    }
}

fn with<R>(run: impl FnOnce(&mut Kept) -> R) -> R {
    crate::State::with_in(0, NAME, Kept::default, run)
}

// the pointer came in: after the delay, if it is still there, the tooltip shows
pub(crate) fn enter(text: &str, area: Area) {
    let anchor = Anchor {
        text: String::from(text),
        area,
    };

    let generation = with(|kept| {
        kept.generation += 1;
        let generation = kept.generation;
        kept.pending = Some(Pending { anchor, generation });

        // a tooltip of another widget goes away at once
        if kept.shown.take().is_some() {
            request_frame();
        }

        generation
    });

    LATEST.store(generation, Ordering::Relaxed);
    arm(generation);
}

// the pointer left: the tooltip of that widget waits no more, and one that shows hides
pub(crate) fn leave(area: Area) {
    let mut changed = false;

    let generation = with(|kept| {
        kept.generation += 1;

        if kept
            .pending
            .as_ref()
            .is_some_and(|pending| pending.anchor.area == area)
        {
            kept.pending = None;
        }

        if kept
            .shown
            .as_ref()
            .is_some_and(|anchor| anchor.area == area)
        {
            kept.shown = None;
            changed = true;
        }

        kept.generation
    });

    LATEST.store(generation, Ordering::Relaxed);

    if changed {
        crate::changes::mark_all();
    }
}

// a delay that is over shows its tooltip, the thread only said which generation is ready
fn promote() {
    promote_ready(READY.swap(0, Ordering::Relaxed));
}

fn promote_ready(ready: u64) {
    if ready == 0 {
        return;
    }

    with(|kept| {
        let Some(pending) = &kept.pending else {
            return;
        };

        if pending.generation <= ready {
            kept.shown = Some(pending.anchor.clone());
            kept.pending = None;
        }
    });
}

impl Tooltip {
    /*
     * the window that shows the tooltips, one per shell: it covers the screen
     * to know where every widget is, but takes no input and no keys, so the
     * pointer stays with the widget under it
     */
    /// the window that shows tooltips, one per shell; add it with `App::window(Tooltip::window)`.
    pub fn window() -> LayerWindow {
        let window = LayerWindow::new()
            .width(Full)
            .height(Full)
            .anchor_vertical(Vertical::Top)
            .anchor_horizontal(Horizontal::Left)
            .layer(Layer::Overlay)
            .keyboard(Keyboard::None)
            .space(Zone::Ignore)
            .namespace("loki-tooltip")
            .click_through();

        promote();

        let Some(anchor) =
            crate::State::find_in(0, NAME, |kept: &Kept| kept.shown.clone()).flatten()
        else {
            return window.visible(false);
        };

        window
            .visible(true)
            .child(Tooltip::new(anchor.text).near(anchor.area))
    }

    /// hides the tooltip that is showing, and one that was about to show
    pub fn hide() {
        let mut changed = false;

        let generation = with(|kept| {
            kept.generation += 1;

            changed = kept.pending.take().is_some() || kept.shown.take().is_some();

            kept.generation
        });

        LATEST.store(generation, Ordering::Relaxed);

        if changed {
            request_frame();
        }
    }
}

/// the small label, drawn under the widget it belongs to
pub struct Tooltip {
    text: String,

    // the widget's place; the tooltip hangs from its bottom left corner
    anchor: Area,

    size: f32,
    fill: Color,
    color: Color,
    border: Color,
}

impl Tooltip {
    /// the label itself, for drawing a tooltip by hand.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            anchor: Area::new(0.0, 0.0, 0.0, 0.0),
            size: 13.0,
            fill: Color::from("#1e1e2ef2"),
            color: Color::from("#cdd6f4"),
            border: Color::from("#ffffff1f"),
        }
    }

    /// the place it points at, usually the hovered widget's area
    pub fn near(mut self, anchor: Area) -> Self {
        self.anchor = anchor;

        self
    }

    /// the size of the letters.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;

        self
    }

    /// the color of the box behind the text.
    pub fn fill(mut self, fill: impl Into<Color>) -> Self {
        self.fill = fill.into();

        self
    }

    /// the color of the text.
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = color.into();

        self
    }

    /// the color of the line around the box.
    pub fn border(mut self, color: impl Into<Color>) -> Self {
        self.border = color.into();

        self
    }

    // the label's box for this window, under the anchor or over it when it would hang out
    fn place(&self, area: Area, label: &Text) -> Area {
        let width = label.width().resolve(area.width) + PADDING_X * 2.0;
        let height = label.height().resolve(area.height) + PADDING_Y * 2.0;

        let x = self
            .anchor
            .x
            .clamp(area.x, f32::max(area.x + area.width - width, area.x));

        let below = self.anchor.y + self.anchor.height + OFFSET;
        let above = self.anchor.y - height - OFFSET;

        let y = if below + height <= area.y + area.height {
            below
        } else {
            f32::max(above, area.y)
        };

        Area::new(x, y, width, height)
    }
}

impl Widget for Tooltip {
    fn width(&self) -> Size {
        Parent
    }

    fn height(&self) -> Size {
        Parent
    }

    fn draw(&self, renderer: &mut Renderer, area: Area) {
        let label = Text::new(&self.text).size(self.size).color(self.color);

        let box_area = self.place(area, &label);

        renderer.rectangle(box_area, self.fill, RADIUS.into());
        renderer.border(box_area, RADIUS.into(), 1.0, self.border);

        let inside = Area::new(
            box_area.x + PADDING_X,
            box_area.y + PADDING_Y,
            label.width().resolve(box_area.width),
            label.height().resolve(box_area.height),
        );

        label.draw(renderer, inside);
    }

    fn collect_targets(&self, _: Area, _: &mut Vec<Target>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tooltip_stays_inside_the_window() {
        let tooltip = Tooltip::new("a tooltip").near(Area::new(260.0, 10.0, 40.0, 20.0));
        let window = Area::new(0.0, 0.0, 300.0, 200.0);
        let label = Text::new("a tooltip").size(13.0);

        let placed = tooltip.place(window, &label);

        // pushed back from the right edge instead of hanging out of the window
        assert_eq!(placed.x + placed.width, window.width);
        assert_eq!(placed.y, 10.0 + 20.0 + OFFSET);
    }

    fn shown() -> Option<String> {
        crate::State::find_in(0, NAME, |kept: &Kept| kept.shown.clone())
            .flatten()
            .map(|anchor| anchor.text)
    }

    #[test]
    fn a_finished_delay_shows_the_tooltip() {
        let area = Area::new(0.0, 0.0, 10.0, 10.0);

        enter("saved", area);

        // the waiting thread says which generation is ready
        let generation = with(|kept| kept.generation);

        promote_ready(generation);

        assert_eq!(shown(), Some(String::from("saved")));

        // leaving hides it again
        leave(area);

        assert_eq!(shown(), None);
    }

    #[test]
    fn a_delay_of_an_old_hover_shows_nothing() {
        let area = Area::new(0.0, 0.0, 10.0, 10.0);

        enter("first", area);
        let old = with(|kept| kept.generation);

        // the pointer moved on before the first delay was over
        enter("second", area);

        promote_ready(old);

        assert_eq!(shown(), None);
    }

    #[test]
    fn it_flips_over_a_widget_at_the_bottom() {
        let tooltip = Tooltip::new("a tooltip").near(Area::new(0.0, 180.0, 40.0, 20.0));
        let window = Area::new(0.0, 0.0, 300.0, 200.0);
        let label = Text::new("a tooltip").size(13.0);

        let placed = tooltip.place(window, &label);

        assert_eq!(placed.y + placed.height + OFFSET, 180.0);
    }
}
