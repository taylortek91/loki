use amane::{Align, App, Full, Icon, Layer, LayerWindow, Parent, Rectangle, Row, Vertical, Widget};

// a bar of icons taken from the desktop's icon theme
fn main() {
    App::new().window(bar).run();
}

fn bar() -> LayerWindow {
    let mut icons: Vec<Box<dyn Widget>> = Vec::new();

    for name in [
        "folder",
        "edit-copy",
        "audio-volume-high",
        "application-exit",
    ] {
        icons.push(Box::new(
            Rectangle::new()
                .width(28.0)
                .height(28.0)
                .radius(6.0)
                .fill("#313244")
                .align_child(Align::Center, Align::Center)
                .child(Icon::new(name).size(18.0)),
        ));
    }

    LayerWindow::new()
        .width(Full)
        .height(36.0)
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Top)
        .namespace("amane-icons")
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .fill("#1e1e2e")
                .padding(4.0)
                .child(Row::new(icons).width(Parent).gap(6.0).align(Align::Center)),
        )
}
