use amane::{
    Align, App, Center, Color, Column, Horizontal, Image, Layer, LayerWindow, Path, Rectangle, Row,
    Text, Vertical, Widget,
};

/*
 * one picture, shown five ways: a plain rounded corner, a squircle, a circle
 * mask, a star mask and a rounded panel with a squircle border
 */
fn main() {
    App::new().window(view).run();
}

fn picture() -> Image {
    Image::cover("examples/wallpaper.png").thumbnail(320, 320)
}

fn star() -> Path {
    let mut path = Path::new();

    // a five pointed star within a 120 by 120 box
    for point in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + point as f32 * std::f32::consts::PI / 5.0;

        let radius = if point % 2 == 0 { 60.0 } else { 26.0 };

        let x = 60.0 + radius * angle.cos();
        let y = 60.0 + radius * angle.sin();

        if point == 0 {
            path = path.move_to(x, y);
        } else {
            path = path.line_to(x, y);
        }
    }

    path.close()
}

fn tile(caption: &str, art: impl Widget + 'static) -> Rectangle {
    Rectangle::new()
        .width(160.0)
        .height(190.0)
        .radius(12.0)
        .fill("#313244")
        .padding(10.0)
        .align_child(Center, Align::Start)
        .child(
            Column::new(vec![
                Box::new(
                    Rectangle::new()
                        .width(140.0)
                        .height(140.0)
                        .align_child(Center, Center)
                        .child(art),
                ) as Box<dyn Widget>,
                Box::new(
                    Rectangle::new()
                        .width(140.0)
                        .height(30.0)
                        .align_child(Center, Center)
                        .child(Text::new(caption).size(14.0).color(Color::WHITE)),
                ),
            ])
            .gap(6.0),
        )
}

fn view() -> LayerWindow {
    // the corners are a quarter circle
    let rounded = Rectangle::new()
        .width(140.0)
        .height(140.0)
        .radius(36.0)
        .fill(picture());

    // and these bend continuously into the edges
    let squircle = Rectangle::new()
        .width(140.0)
        .height(140.0)
        .radius(36.0)
        .squircle()
        .fill(picture());

    // a mask keeps only the picture inside the shape
    let circle = Rectangle::new()
        .width(140.0)
        .height(140.0)
        .mask(amane::Circle::new().center(70.0, 70.0).radius(70.0))
        .fill(picture());

    let starred = Rectangle::new()
        .width(140.0)
        .height(140.0)
        .mask(star())
        .fill(picture());

    // a squircle panel with a gradient rim, its corners cutting the picture inside
    let glass = Rectangle::new()
        .width(140.0)
        .height(140.0)
        .radius(30.0)
        .squircle()
        .border_gradient(
            3.0,
            amane::Gradient::linear(90.0, [(0.0, "#89b4fa"), (1.0, "#f38ba8")]),
        )
        .padding(6.0)
        .fill("#1e1e2e")
        .align_child(Center, Center)
        .clip()
        .child(
            Rectangle::new()
                .width(128.0)
                .height(128.0)
                .radius(24.0)
                .squircle()
                .fill(picture()),
        );

    LayerWindow::new()
        .width(900.0)
        .height(230.0)
        .anchor_vertical(Vertical::Middle)
        .anchor_horizontal(Horizontal::Middle)
        .layer(Layer::Top)
        .namespace("amane-image-shapes")
        .child(
            Rectangle::new()
                .width(amane::Parent)
                .height(amane::Parent)
                .fill("#11111b")
                .padding(20.0)
                .align_child(Center, Center)
                .child(
                    Row::new(vec![
                        Box::new(tile("radius", rounded)),
                        Box::new(tile("squircle", squircle)),
                        Box::new(tile("circle mask", circle)),
                        Box::new(tile("star mask", starred)),
                        Box::new(tile("squircle rim", glass)),
                    ])
                    .gap(14.0),
                ),
        )
}
