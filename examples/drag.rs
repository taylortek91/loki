use std::time::Duration;

use amane::{
    Align, App, Center, Color, Drag, Full, Key, Keyboard, Layer, LayerWindow, Parent, Rectangle,
    Row, Service, Stack, Text, Vertical, Widget,
};

// the order of the chips, and where a drag is
struct Order {
    items: Vec<u32>,

    // the chip picked up, and the one the drag is over
    from: Option<usize>,
    over: Option<usize>,
}

impl Service for Order {
    fn new() -> Self {
        Self {
            items: vec![0, 1, 2, 3, 4],
            from: None,
            over: None,
        }
    }

    // nothing changes on its own, only through dragging
    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

fn palette(item: u32) -> Color {
    const COLORS: [&str; 5] = ["#89b4fa", "#a6e3a1", "#f9e2af", "#f38ba8", "#cba6f7"];

    Color::from(COLORS[item as usize % COLORS.len()])
}

fn main() {
    App::new().window(view).run();
}

fn view() -> LayerWindow {
    let order = Order::read();

    let mut chips: Vec<Box<dyn Widget>> = Vec::new();

    for (slot, item) in order.items.iter().enumerate() {
        let item = *item;

        // the chip the drag is over lights up
        let lit = order.from.is_some() && order.over == Some(slot);

        chips.push(Box::new(
            Rectangle::new()
                .width(72.0)
                .height(72.0)
                .radius(12.0)
                .fill(if lit {
                    Color::from("#585b70")
                } else {
                    palette(item)
                })
                .align_child(Center, Center)
                .child(Text::new(item.to_string()).size(24.0).color(Color::WHITE))
                .on_drag_start(move |_| {
                    Drag::set(slot);

                    Order::write().from = Some(slot);
                })
                .on_drag_enter(move |_| {
                    Order::write().over = Some(slot);
                })
                .on_drag_leave(move || {
                    let mut order = Order::write();

                    if order.over == Some(slot) {
                        order.over = None;
                    }
                })
                .on_drag_drop(move |_| {
                    let Some(from) = Drag::get::<usize>() else {
                        return;
                    };

                    let mut order = Order::write();

                    // the chip takes the place of the one it was dropped on
                    let item = order.items.remove(*from);
                    order.items.insert(slot, item);

                    order.from = None;
                    order.over = None;
                })
                .on_drag_end(move |_| {
                    // let go anywhere else, the order stays as it was
                    let mut order = Order::write();

                    order.from = None;
                    order.over = None;
                }),
        ));
    }

    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(
        Row::new(chips).width(Parent).gap(12.0).align(Align::Center),
    )];

    // a ghost of the drag follows the pointer
    if Drag::active()
        && let Some(at) = Drag::position()
    {
        layers.push(Box::new(
            Rectangle::new()
                .width(48.0)
                .height(48.0)
                .radius(10.0)
                .border(2.0, "#cdd6f4")
                .fill("#cdd6f433")
                .translate(at.x + 10.0, at.y + 10.0),
        ));
    }

    LayerWindow::new()
        .width(Full)
        .height(110.0)
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Top)
        // takes the keyboard only while a drag is going, so escape can call it off
        .keyboard(if Drag::active() {
            Keyboard::Exclusive
        } else {
            Keyboard::OnDemand
        })
        .namespace("amane-drag")
        .on_key(|key| {
            // escape calls the drag off, the chip goes back
            if key == Key::Escape {
                Drag::cancel();
            }
        })
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .fill("#1e1e2e")
                .padding(16.0)
                .child(Stack::new(layers).width(Parent).height(Parent)),
        )
}
