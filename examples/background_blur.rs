use amane::{App, Color, Horizontal, Layer, LayerWindow, Parent, Rectangle, Text, Vertical};

/*
 * a translucent panel with real backdrop blur: the compositor blurs what is
 * behind the window, so the wallpaper and windows under it show through soft.
 * needs a compositor with ext-background-effect-v1 (niri, Hyprland 0.56+);
 * without it the panel is just translucent.
 */
fn main() {
    App::new().window(view).run();
}

fn view() -> LayerWindow {
    LayerWindow::new()
        .width(400.0)
        .height(200.0)
        .anchor_vertical(Vertical::Middle)
        .anchor_horizontal(Horizontal::Middle)
        .layer(Layer::Top)
        .namespace("amane-glass")
        .background_blur()
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .radius(16.0)
                .border(1.0, "#ffffff22")
                .fill(Color::rgba(20, 20, 30, 140))
                .padding(24.0)
                .child(Text::new("blurred glass").size(24.0).color(Color::WHITE)),
        )
}
