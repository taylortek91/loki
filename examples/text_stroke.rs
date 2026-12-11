use amane::{
    App, Center, Color, Column, LayerWindow, Parent, Rectangle, Stack, Text, Widget, children,
};

fn main() {
    App::new().window(view).run();
}

/*
 * a stroke look made of copies: the same letters drawn all the way around
 * in the stroke color, then the letters themselves on top. amane's text has
 * no stroke of its own, it draws the glyphs a font already outlines.
 */
fn outlined(content: &str, size: f32, thickness: f32, edge: Color, fill: Color) -> Stack {
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();

    const STEPS: usize = 16;

    for step in 0..STEPS {
        let angle = step as f32 / STEPS as f32 * std::f32::consts::TAU;

        layers.push(Box::new(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .align_child(Center, Center)
                .translate(angle.cos() * thickness, angle.sin() * thickness)
                .child(Text::new(content).size(size).color(edge)),
        ));
    }

    layers.push(Box::new(
        Rectangle::new()
            .width(Parent)
            .height(Parent)
            .align_child(Center, Center)
            .child(Text::new(content).size(size).color(fill)),
    ));

    Stack::new(layers)
}

fn view() -> LayerWindow {
    // one edge: white letters with a black stroke
    let single = outlined("stroke", 64.0, 3.0, Color::BLACK, Color::WHITE);

    // two edges: the same text twice, the wider stroke under the narrower one
    let double = Stack::new(children![
        outlined("double", 64.0, 8.0, Color::WHITE, Color::TRANSPARENT),
        outlined("double", 64.0, 4.0, Color::BLACK, Color::WHITE),
    ]);

    let words = Column::new(children![single, double]).gap(30.0);

    LayerWindow::new().width(420.0).height(260.0).child(
        Rectangle::new()
            .width(420.0)
            .height(260.0)
            .fill("#e5191c")
            .align_child(Center, Center)
            .child(words),
    )
}
