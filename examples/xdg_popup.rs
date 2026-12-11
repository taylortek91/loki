use amane::{
    App, Center, Color, Menu, MenuEvent, MenuItem, Parent, Rectangle, Text, Window, open_popup,
};

// a normal window with a button that opens a real xdg popup menu
fn main() {
    App::new().normal_window("main", main_window).run();
}

fn main_window() -> Window {
    Window::new().title("xdg popup").size(480.0, 320.0).child(
        Rectangle::new()
            .width(Parent)
            .height(Parent)
            .fill("#1e1e2e")
            .align_child(Center, Center)
            .child(
                Rectangle::new()
                    .width(160.0)
                    .height(44.0)
                    .radius(8.0)
                    .fill("#89b4fa")
                    .align_child(Center, Center)
                    .child(Text::new("open menu").size(16.0).color(Color::BLACK))
                    .on_click(|_| open_popup("context menu", menu_popup)),
            ),
    )
}

// the popup is its own window, opened where the pointer clicked
fn menu_popup() -> Window {
    Window::new().size(220.0, 178.0).child(
        Menu::new("xdg-menu")
            .item(
                MenuItem::new("Copy")
                    .shortcut("Ctrl+C")
                    .on_select(|| println!("copy")),
            )
            .item(
                MenuItem::new("Cut")
                    .shortcut("Ctrl+X")
                    .on_select(|| println!("cut")),
            )
            .item(MenuItem::separator())
            .item(MenuItem::new("Hidden").disabled())
            .item(
                MenuItem::new("Quit")
                    .shortcut("Ctrl+Q")
                    .on_select(|| println!("quit")),
            )
            .on_event(|event| match event {
                MenuEvent::Select(_) => amane::close_window("context menu"),
                MenuEvent::Dismiss => amane::close_window("context menu"),
            }),
    )
}
