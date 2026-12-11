/*
 * golden tests of what widgets draw: a widget tree is built into the command
 * stream a frame would hand the gpu, written out as short lines, and compared
 * with the file kept under tests/snapshots. a change that draws differently
 * shows up as a diff, and UPDATE_SNAPSHOTS=1 rewrites the files.
 */
use std::fs;
use std::path::PathBuf;

use crate::frame;
use crate::graphics::Area;
use crate::graphics::{Corners, Gradient, Transform};
use crate::scale::ScaleFactor;
use crate::{Cap, Color, Widget};

use super::Command;

// a number as short as it stays exact: 12 instead of 12.000, 12.5 instead of 12.500
fn num(value: f32) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;

    // a negative zero reads as zero
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };

    let text = format!("{rounded}");

    if text == "-0" {
        String::from("0")
    } else {
        text
    }
}

fn area_text(area: Area) -> String {
    format!(
        "{},{} {}x{}",
        num(area.x),
        num(area.y),
        num(area.width),
        num(area.height)
    )
}

fn corners_text(corners: Corners) -> String {
    let Corners {
        top_left,
        top_right,
        bottom_right,
        bottom_left,
    } = corners;

    if top_left == top_right && top_left == bottom_right && top_left == bottom_left {
        return num(top_left);
    }

    format!(
        "{} {} {} {}",
        num(top_left),
        num(top_right),
        num(bottom_right),
        num(bottom_left)
    )
}

// only written when it does something, the identity is on every plain widget
fn xform(transform: Transform) -> String {
    if transform == Transform::IDENTITY {
        return String::new();
    }

    format!(
        " xform[{} {} {} {} {} {}]",
        num(transform.sx),
        num(transform.ky),
        num(transform.kx),
        num(transform.sy),
        num(transform.tx),
        num(transform.ty)
    )
}

fn color_text(color: Color) -> String {
    color.hex()
}

fn gradient_text(gradient: &Gradient) -> String {
    let (kind, stops) = match gradient {
        Gradient::Linear { angle, stops } => (format!("linear({})", num(*angle)), stops),
        Gradient::Radial { stops } => (String::from("radial"), stops),
    };

    let stops: Vec<String> = stops
        .iter()
        .map(|(at, color)| format!("{}:{}", num(*at), color.hex()))
        .collect();

    format!("{kind} {}", stops.join(" "))
}

fn path_text(path: &crate::graphics::BezierPath) -> String {
    use crate::graphics::path::Segment;

    let segments: Vec<String> = path
        .segments
        .iter()
        .map(|segment| match segment {
            Segment::MoveTo(x, y) => format!("M({},{})", num(*x), num(*y)),
            Segment::LineTo(x, y) => format!("L({},{})", num(*x), num(*y)),
            Segment::QuadTo(cx, cy, x, y) => {
                format!("Q({},{} {},{})", num(*cx), num(*cy), num(*x), num(*y))
            }
            Segment::CubicTo(c1x, c1y, c2x, c2y, x, y) => format!(
                "C({},{} {},{} {},{})",
                num(*c1x),
                num(*c1y),
                num(*c2x),
                num(*c2y),
                num(*x),
                num(*y)
            ),
            Segment::Close => String::from("Z"),
        })
        .collect();

    format!("path[{}] {}", segments.len(), segments.join(" "))
}

fn cap_text(cap: Cap) -> &'static str {
    match cap {
        Cap::Butt => "butt",
        Cap::Round => "round",
        Cap::Square => "square",
    }
}

fn describe_command(command: &Command, depth: usize, lines: &mut Vec<String>) {
    let indent = "  ".repeat(depth);

    let line = match command {
        Command::Glyph {
            id,
            size,
            color: glyph_color,
            x,
            y,
            ..
        } => format!(
            "glyph #{id} {} at {},{} {}",
            num(*size),
            num(*x),
            num(*y),
            color_text(*glyph_color)
        ),

        Command::Rectangle {
            area: rect,
            radius,
            transform,
            color: rect_color,
        } => format!(
            "rectangle {} radius {} {}{}",
            area_text(*rect),
            corners_text(*radius),
            color_text(*rect_color),
            xform(*transform)
        ),

        Command::Border {
            area: rect,
            radius,
            thickness,
            transform,
            color: border_color,
        } => format!(
            "border {} radius {} width {} {}{}",
            area_text(*rect),
            corners_text(*radius),
            num(*thickness),
            color_text(*border_color),
            xform(*transform)
        ),

        Command::BorderGradient {
            area: rect,
            radius,
            thickness,
            transform,
            gradient,
        } => format!(
            "border-gradient {} radius {} width {} {}{}",
            area_text(*rect),
            corners_text(*radius),
            num(*thickness),
            gradient_text(gradient),
            xform(*transform)
        ),

        Command::Fill {
            path: fill_path,
            transform,
            color: fill_color,
        } => format!(
            "fill {} {}{}",
            path_text(fill_path),
            color_text(*fill_color),
            xform(*transform)
        ),

        Command::Gradient {
            path: gradient_path,
            area: rect,
            transform,
            gradient,
        } => format!(
            "gradient-fill {} in {} {}{}",
            path_text(gradient_path),
            area_text(*rect),
            gradient_text(gradient),
            xform(*transform)
        ),

        Command::StrokeGradient {
            path: stroke_path,
            area: rect,
            transform,
            thickness,
            gradient,
            cap,
        } => format!(
            "stroke-gradient {} in {} width {} cap {} {}{}",
            path_text(stroke_path),
            area_text(*rect),
            num(*thickness),
            cap_text(*cap),
            gradient_text(gradient),
            xform(*transform)
        ),

        Command::Stroke {
            path: stroke_path,
            transform,
            thickness,
            color: stroke_color,
            cap,
        } => format!(
            "stroke {} width {} cap {} {}{}",
            path_text(stroke_path),
            num(*thickness),
            cap_text(*cap),
            color_text(*stroke_color),
            xform(*transform)
        ),

        Command::Image {
            image,
            transform,
            area: rect,
            radius,
            clip_transform,
        } => format!(
            "image {}x{} in {} radius {}{} clip{}",
            image.width(),
            image.height(),
            area_text(*rect),
            corners_text(*radius),
            xform(*transform),
            xform(*clip_transform)
        ),

        Command::Shadow {
            area: rect,
            radius,
            transform,
            color: shadow_color,
            blur,
        } => format!(
            "shadow {} radius {} blur {} {}{}",
            area_text(*rect),
            corners_text(*radius),
            num(*blur),
            color_text(*shadow_color),
            xform(*transform)
        ),

        Command::InnerShadow {
            clip,
            hole,
            radius,
            transform,
            color: shadow_color,
            blur,
        } => format!(
            "inner-shadow {} hole {} radius {} blur {} {}{}",
            path_text(clip),
            area_text(*hole),
            corners_text(*radius),
            num(*blur),
            color_text(*shadow_color),
            xform(*transform)
        ),

        Command::Shader {
            shader,
            values,
            area: rect,
            path: shader_path,
            transform,
        } => format!(
            "shader {} {} values {} {} in {}{}",
            shader.display(),
            shader_path
                .as_ref()
                .map(self::path_text)
                .unwrap_or_else(|| String::from("none")),
            values.len(),
            values
                .iter()
                .map(|row| format!(
                    "[{} {} {} {}]",
                    num(row[0]),
                    num(row[1]),
                    num(row[2]),
                    num(row[3])
                ))
                .collect::<Vec<String>>()
                .join(" "),
            area_text(*rect),
            xform(*transform)
        ),

        Command::Blur {
            path: blur_path,
            transform,
            amount,
        } => format!(
            "blur {} {} px{}",
            path_text(blur_path),
            num(*amount),
            xform(*transform)
        ),

        Command::Cut {
            area: rect,
            radius,
            transform,
            strength,
        } => format!(
            "cut {} radius {} strength {}{}",
            area_text(*rect),
            corners_text(*radius),
            num(*strength),
            xform(*transform)
        ),

        Command::Group { commands, opacity } => {
            lines.push(format!("{indent}group opacity {}", num(*opacity)));

            for command in commands {
                describe_command(command, depth + 1, lines);
            }

            return;
        }

        Command::Clip {
            area: rect,
            radius,
            transform,
            commands,
        } => {
            lines.push(format!(
                "{indent}clip {} radius {}{}",
                area_text(*rect),
                corners_text(*radius),
                xform(*transform)
            ));

            for command in commands {
                describe_command(command, depth + 1, lines);
            }

            return;
        }

        Command::ClipPath {
            path: clip_path,
            transform,
            commands,
        } => {
            lines.push(format!(
                "{indent}clip-path {}{}",
                self::path_text(clip_path),
                xform(*transform)
            ));

            for command in commands {
                describe_command(command, depth + 1, lines);
            }

            return;
        }
    };

    lines.push(format!("{indent}{line}"));
}

// the whole drawing of a frame as short lines
pub fn describe(commands: &[Command]) -> String {
    let mut lines = Vec::new();

    for command in commands {
        describe_command(command, 0, &mut lines);
    }

    lines.join("\n") + "\n"
}

fn snapshot_path_text(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.txt"))
}

use std::path::Path;

// draws the tree and compares it with its kept snapshot, writing it when asked to update
fn check(name: &str, root: &dyn Widget, width: u32, height: u32) {
    let frame = frame::build(root, width, height, 1.0, ScaleFactor::default());

    let drawn = describe(&frame.renderer.finish());

    let path = snapshot_path_text(name);

    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &drawn).unwrap();

        return;
    }

    let kept = fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "no snapshot for {name}: run UPDATE_SNAPSHOTS=1 cargo test to write {}",
            path.display()
        )
    });

    assert_eq!(
        drawn, kept,
        "{name} draws differently now: check the diff, then UPDATE_SNAPSHOTS=1 cargo test accepts it"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Align, Center, Circle, Column, Gradient, Parent, Rectangle, Row, ScrollArea, children,
    };

    #[test]
    fn rectangle_and_border() {
        let root = Rectangle::new()
            .width(120.0)
            .height(40.0)
            .radius(10.0)
            .border(2.0, "#ffffff")
            .fill("#1e1e2e");

        check("rectangle", &root, 200, 100);
    }

    #[test]
    fn layout_places_children() {
        let root = Row::new(children![
            Rectangle::new().width(30.0).height(20.0).fill("#ff0000"),
            Rectangle::new().width(Parent).height(20.0).fill("#00ff00"),
            Rectangle::new().width(30.0).height(20.0).fill("#0000ff"),
        ])
        .width(Parent)
        .gap(5.0)
        .align(Align::Center);

        check("layout", &root, 200, 60);
    }

    #[test]
    fn gradients() {
        let linear = Gradient::linear(90.0, [(0.0, "#89b4fa"), (1.0, "#f38ba8")]);
        let radial = Gradient::radial([(0.0, "#ffffff"), (1.0, "#000000")]);

        let root = Column::new(children![
            Rectangle::new()
                .width(100.0)
                .height(40.0)
                .fill(linear)
                .radius(8.0),
            Rectangle::new()
                .width(100.0)
                .height(40.0)
                .fill(radial)
                .radius(8.0),
        ])
        .gap(10.0);

        check("gradients", &root, 150, 120);
    }

    #[test]
    fn clipped_child() {
        let root = Rectangle::new()
            .width(80.0)
            .height(40.0)
            .radius(8.0)
            .clip()
            .fill("#313244")
            .child(Rectangle::new().width(160.0).height(80.0).fill("#f38ba8"));

        check("clip", &root, 200, 100);
    }

    #[test]
    fn scrolled_area() {
        let root = ScrollArea::new(
            "snapshot-scroll",
            Column::new(children![
                Rectangle::new().width(Parent).height(30.0).fill("#a6e3a1"),
                Rectangle::new().width(Parent).height(30.0).fill("#f9e2af"),
                Rectangle::new().width(Parent).height(30.0).fill("#f38ba8"),
            ]),
        )
        .width(100.0)
        .height(50.0);

        check("scroll", &root, 120, 70);
    }

    #[test]
    fn squircle_and_mask() {
        let root = Row::new(children![
            Rectangle::new()
                .width(60.0)
                .height(60.0)
                .radius(20.0)
                .squircle()
                .fill("#89b4fa"),
            Rectangle::new()
                .width(60.0)
                .height(60.0)
                .mask(Circle::new().center(30.0, 30.0).radius(30.0))
                .fill("#f38ba8"),
        ])
        .gap(10.0);

        check("squircle-and-mask", &root, 150, 80);
    }

    #[test]
    fn nested_containers() {
        let root = Rectangle::new()
            .width(200.0)
            .height(100.0)
            .padding(10.0)
            .fill("#11111b")
            .align_child(Center, Align::Start)
            .child(
                Column::new(children![
                    Rectangle::new().width(80.0).height(20.0).fill("#cdd6f4"),
                    Row::new(children![
                        Rectangle::new().width(20.0).height(20.0).fill("#89b4fa"),
                        Rectangle::new().width(20.0).height(20.0).fill("#a6e3a1"),
                    ])
                    .gap(4.0),
                ])
                .gap(8.0)
                .align(Align::Center),
            );

        check("nested", &root, 240, 140);
    }
}
