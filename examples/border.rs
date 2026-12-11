use amane::{
    Align, App, Center, Color, Column, Gradient, Horizontal, Layer, LayerWindow, Padding, Parent,
    Rectangle, Row, Text, Vertical, Widget,
};

// a glass panel with a gradient rim, and rows divided by one side of a border
fn main() {
    App::new().window(view).run();
}

fn view() -> LayerWindow {
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();

    for (index, (title, hint)) in [
        ("Appearance", "theme, colors, fonts"),
        ("Audio", "output, input, volume"),
        ("Network", "wifi, vpn, proxy"),
        ("Power", "battery, sleep, profile"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut row = Rectangle::new()
            .width(Parent)
            .height(44.0)
            .fill(Color::TRANSPARENT)
            .padding(Padding {
                top: 0.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            })
            .align_child(Align::Start, Align::Center)
            // the last row has nothing under it
            .border_bottom(if index == 3 { 0.0 } else { 1.0 }, "#313244")
            .child(
                Row::new(vec![
                    Box::new(Text::new(title).size(16.0).color(Color::WHITE)) as Box<dyn Widget>,
                    Box::new(Text::new(hint).size(13.0).color(Color::from("#9399b2"))),
                ])
                .width(Parent)
                .gap(10.0)
                .align(Align::Center),
            );

        // the first row wears the accent of the panel's rim
        if index == 0 {
            row = row.border_left(3.0, "#89b4fa");
        }

        rows.push(Box::new(row));
    }

    LayerWindow::new()
        .width(420.0)
        .height(260.0)
        .anchor_vertical(Vertical::Middle)
        .anchor_horizontal(Horizontal::Middle)
        .layer(Layer::Top)
        .namespace("amane-borders")
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .radius(16.0)
                .fill("#1e1e2ee6")
                // the rim fades from blue to pink across the panel
                .border_gradient(
                    2.0,
                    Gradient::linear(90.0, [(0.0, "#89b4fa"), (0.5, "#cba6f7"), (1.0, "#f38ba8")]),
                )
                .padding(16.0)
                .align_child(Center, Center)
                .child(Column::new(rows)),
        )
}
