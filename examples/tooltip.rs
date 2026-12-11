use amane::{
    App, Color, Full, Layer, LayerWindow, Parent, Rectangle, Row, Text, Tooltip, Vertical,
};

// a bar whose buttons explain themselves after the pointer rests on them
fn main() {
    App::new().window(bar).window(Tooltip::window).run();
}

fn bar() -> LayerWindow {
    let mut buttons: Vec<Box<dyn amane::Widget>> = Vec::new();

    for (label, hint) in [
        ("Copy", "Copy the selection"),
        ("Settings", "Open the settings"),
        ("Quit", "Close the shell"),
    ] {
        buttons.push(Box::new(
            Rectangle::new()
                .width(120.0)
                .height(24.0)
                .radius(6.0)
                .fill("#313244")
                .align_child(amane::Align::Center, amane::Align::Center)
                .tooltip(hint)
                .child(Text::new(label).size(14.0).color(Color::WHITE)),
        ));
    }

    LayerWindow::new()
        .width(Full)
        .height(36.0)
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Top)
        .namespace("amane-tooltips")
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .fill("#1e1e2e")
                .padding(6.0)
                .child(Row::new(buttons).width(Parent).gap(8.0)),
        )
}
