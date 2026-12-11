use std::time::Duration;

use amane::{
    App, Color, Full, Layer, LayerWindow, Menu, MenuEvent, MenuItem, Parent, Popup, Rectangle,
    Service, Text, Vertical,
};

// what the demo keeps between frames: whether the menu is open, where, and the last pick
struct MenuDemo {
    open: bool,
    at: (f32, f32),
    picked: String,
}

impl Service for MenuDemo {
    fn new() -> Self {
        Self {
            open: false,
            at: (12.0, 44.0),
            picked: String::from("nothing yet"),
        }
    }

    // nothing changes on its own, only through clicks and keys
    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

fn main() {
    App::new().window(bar).window(menu_window).run();
}

fn bar() -> LayerWindow {
    let demo = MenuDemo::read();

    LayerWindow::new()
        .width(Full)
        .height(36.0)
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Top)
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .fill("#1e1e2e")
                .padding(8.0)
                .child(
                    Text::new(format!("picked: {}", demo.picked))
                        .size(16.0)
                        .color(Color::WHITE),
                )
                .on_click(|_| open()),
        )
}

fn menu_window() -> LayerWindow {
    let demo = MenuDemo::read();

    LayerWindow::popup(
        Popup::new(menu())
            .at(demo.at.0, demo.at.1)
            .dim(Color::rgba(0, 0, 0, 90))
            .on_dismiss(close),
    )
    .visible(demo.open)
    .on_key(|key| {
        Menu::key("demo-menu", key);
    })
}

fn menu() -> Menu {
    Menu::new("demo-menu")
        .item(
            MenuItem::new("Copy")
                .shortcut("Ctrl+C")
                .on_select(|| pick("copy")),
        )
        .item(
            MenuItem::new("Cut")
                .shortcut("Ctrl+X")
                .on_select(|| pick("cut")),
        )
        .item(MenuItem::separator())
        .item(
            MenuItem::new("Open with").submenu(
                Menu::new("open-with")
                    .item(MenuItem::new("Text editor").on_select(|| pick("editor")))
                    .item(MenuItem::new("Terminal").on_select(|| pick("terminal")))
                    .item(MenuItem::separator())
                    .item(
                        MenuItem::new("More").submenu(
                            Menu::new("more")
                                .item(MenuItem::new("Image viewer").on_select(|| pick("viewer")))
                                .item(MenuItem::new("Archive").on_select(|| pick("archive"))),
                        ),
                    ),
            ),
        )
        .item(MenuItem::new("Hidden").disabled())
        .item(
            MenuItem::new("Quit")
                .shortcut("Ctrl+Q")
                .on_select(|| pick("quit")),
        )
        .on_event(|event| match event {
            MenuEvent::Select(_) => close(),
            MenuEvent::Dismiss => close(),
        })
}

fn open() {
    let mut demo = MenuDemo::write();

    demo.open = true;

    Menu::reset("demo-menu");
}

fn close() {
    MenuDemo::write().open = false;
}

fn pick(choice: &str) {
    let mut demo = MenuDemo::write();

    demo.picked = choice.to_owned();
}
