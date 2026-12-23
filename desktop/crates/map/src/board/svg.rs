//! Writes a drawing as an SVG file that stands alone: light colours on white, whatever the app shows.

use std::fmt::Write as _;

use gpui::Hsla;
use sdi_ui::theme::Palette;

use super::geometry::{Pt, pt};
use super::light::{Light, tint};
use super::paint::BEND;
use super::scene::{Align, Ink, LAYERS, Mark, Scene, Step, Tip};
use super::text::Letters;

const MARGIN: f32 = 32.;
const WORDS: &str = "Inter, -apple-system, 'Segoe UI', Roboto, sans-serif";
const MONO: &str = "'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, monospace";

pub fn export(scene: &Scene, title: &str) -> String {
    let p = Palette::light();
    let page = scene.bounds.grow(MARGIN);
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"{x} {y} {w} {h}\">\n<title>{}</title>\n",
        escaped(title),
        w = num(page.w),
        h = num(page.h),
        x = num(page.x),
        y = num(page.y),
    );
    put(
        &mut out,
        format_args!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
            num(page.x),
            num(page.y),
            num(page.w),
            num(page.h),
            hex(p.window)
        ),
    );
    for layer in LAYERS {
        for item in scene.items.iter().filter(|item| item.layer == layer) {
            for mark in &item.marks {
                write_mark(&mut out, mark, &p);
            }
        }
    }
    out.push_str("</svg>\n");
    out
}

fn put(out: &mut String, text: std::fmt::Arguments) {
    // Writing into a string cannot fail.
    let _ = out.write_fmt(text);
}

fn num(v: f32) -> String {
    let rounded = (v * 100.).round() / 100.;
    // No "-0".
    (rounded + 0.).to_string()
}

fn hex(color: Hsla) -> String {
    let c = color.to_rgb();
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(c.r), byte(c.g), byte(c.b))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn write_mark(out: &mut String, mark: &Mark, p: &Palette) {
    let color = |ink: Ink| hex(tint(ink, Light::Plain, p));
    let paint = |fill: Option<Ink>, line: Option<Ink>| {
        format!(
            "fill=\"{}\" stroke=\"{}\"",
            fill.map_or("none".into(), color),
            line.map_or("none".into(), color)
        )
    };
    match mark {
        Mark::Box { area, line, .. } if area.w == 0. || area.h == 0. => put(
            out,
            format_args!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" {}/>\n",
                num(area.x),
                num(area.y),
                num(area.right()),
                num(area.bottom()),
                paint(None, *line)
            ),
        ),
        Mark::Box {
            area,
            radius,
            fill,
            line,
        } => put(
            out,
            format_args!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" {}/>\n",
                num(area.x),
                num(area.y),
                num(area.w),
                num(area.h),
                num(radius.min(area.h / 2.).min(area.w / 2.)),
                paint(*fill, *line)
            ),
        ),
        Mark::Shape { steps, fill, line } => put(
            out,
            format_args!("<path d=\"{}\" {}/>\n", outline(steps), paint(*fill, Some(*line))),
        ),
        Mark::Wire {
            points,
            dash,
            ink,
            tail,
            head,
        } => {
            let ink = color(*ink);
            let dash = dash
                .lengths()
                .map_or(String::new(), |[on, off]| format!(" stroke-dasharray=\"{on} {off}\""));
            let line = with_bends(points);
            put(
                out,
                format_args!("<path d=\"{line}\" fill=\"none\" stroke=\"{ink}\"{dash}/>\n"),
            );
            if let [first, second, ..] = points[..] {
                write_tip(out, *tail, second, first, &ink);
            }
            if let [.., before, last] = points[..] {
                write_tip(out, *head, before, last, &ink);
            }
        }
        Mark::Text {
            text,
            at,
            align,
            face,
            ink,
        } => {
            let anchor = match align {
                Align::Left => "start",
                Align::Center => "middle",
                Align::Right => "end",
            };
            let family = if face.letters == Letters::Mono { MONO } else { WORDS };
            put(
                out,
                format_args!(
                    "<text x=\"{}\" y=\"{}\" text-anchor=\"{anchor}\" font-family=\"{family}\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\">{}</text>\n",
                    num(at.x),
                    // From the middle of the line to where its letters stand.
                    num(at.y + face.size * 0.36),
                    num(face.size),
                    face.letters.weight(),
                    color(*ink),
                    escaped(text)
                ),
            );
        }
    }
}

fn spot(p: Pt) -> String {
    format!("{} {}", num(p.x), num(p.y))
}

fn outline(steps: &[Step]) -> String {
    let parts = steps.iter().map(|step| match step {
        Step::Move(to) => format!("M {}", spot(*to)),
        Step::Line(to) => format!("L {}", spot(*to)),
        Step::Curve(a, b, to) => format!("C {} {} {}", spot(*a), spot(*b), spot(*to)),
        Step::Close => "Z".to_owned(),
    });
    parts.collect::<Vec<_>>().join(" ")
}

fn with_bends(points: &[Pt]) -> String {
    let mut out = String::new();
    for (ix, p) in points.iter().enumerate() {
        let before = ix.checked_sub(1).and_then(|i| points.get(i));
        match (before, points.get(ix + 1)) {
            (None, _) => put(&mut out, format_args!("M {}", spot(*p))),
            (_, None) => put(&mut out, format_args!(" L {}", spot(*p))),
            (Some(before), Some(after)) => {
                let r = BEND.min(p.distance(*before) / 2.).min(p.distance(*after) / 2.);
                put(
                    &mut out,
                    format_args!(
                        " L {} Q {} {}",
                        spot(p.towards(*before, r)),
                        spot(*p),
                        spot(p.towards(*after, r))
                    ),
                );
            }
        }
    }
    out
}

fn write_tip(out: &mut String, tip: Tip, before: Pt, end: Pt, ink: &str) {
    let back = end.towards(before, 1.);
    let (dx, dy) = (back.x - end.x, back.y - end.y);
    let at = |along: f32, across: f32| spot(pt(end.x + dx * along - dy * across, end.y + dy * along + dx * across));
    let (path, fill) = match tip {
        Tip::Plain => return,
        Tip::Arrow => (format!("M {} L {} L {} Z", at(0., 0.), at(6., 3.), at(6., -3.)), ink),
        Tip::Open => (format!("M {} L {} L {}", at(6., 3.5), at(0., 0.), at(6., -3.5)), "none"),
        Tip::Many => (format!("M {} L {} L {}", at(0., 5.), at(9., 0.), at(0., -5.)), "none"),
        Tip::One => (format!("M {} L {}", at(7., 5.), at(7., -5.)), "none"),
    };
    put(
        out,
        format_args!("<path d=\"{path}\" fill=\"{fill}\" stroke=\"{ink}\"/>\n"),
    );
}

/// A file name for a title: "Payments: overview" is "payments-overview.svg".
pub fn file_name(title: &str) -> String {
    let words = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join("-");
    let name = if words.is_empty() { "diagram" } else { &words };
    format!("{name}.svg")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::geometry::area;
    use crate::board::scene::{Dash, Layer, Owner, words};
    use crate::board::text::face;

    #[test]
    fn a_drawing_becomes_a_file_with_its_marks() {
        let mut scene = Scene::default();
        let a = area(0., 0., 100., 40.);
        let name = words(
            "R&D <web>",
            a.center(),
            Align::Center,
            face(Letters::Medium, 12.),
            Ink::Text,
        );
        let card = Mark::Box {
            area: a,
            radius: 8.,
            fill: Some(Ink::Ground),
            line: Some(Ink::Edge),
        };
        scene.put(Owner::Node(0), Layer::Nodes, a, vec![card, name]);
        let wire = Mark::Wire {
            points: vec![pt(100., 20.), pt(140., 20.), pt(140., 60.)],
            dash: Dash::Dashed,
            ink: Ink::Wire,
            tail: Tip::Plain,
            head: Tip::Arrow,
        };
        scene.put(Owner::Wire(0), Layer::Wires, area(100., 20., 40., 40.), vec![wire]);
        let svg = export(&scene, "A & B");
        assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>\n"));
        assert!(svg.contains("viewBox=\"-32 -32 204 124\""), "{svg}");
        assert!(svg.contains("R&amp;D &lt;web&gt;") && svg.contains("<title>A &amp; B</title>"));
        assert!(svg.contains("M 100 20 L 133 20 Q 140 20 140 27 L 140 60"), "{svg}");
        assert!(svg.contains("stroke-dasharray=\"5 4\""));
        // Wires lie under the nodes.
        assert!(svg.find("dasharray") < svg.find("rx=\"8\""));
    }

    #[test]
    fn a_title_makes_a_file_name() {
        assert_eq!(file_name("Payments: overview (v2)"), "payments-overview-v2.svg");
        assert_eq!(file_name("  "), "diagram.svg");
    }
}
