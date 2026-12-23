//! Paints a drawing into a window. Straight runs and boxes are quads, which the renderer draws by
//! the thousand; paths are kept for the few marks that need them. What is out of view is skipped.

use gpui::{
    App, BorderStyle, Bounds, Corners, Edges, Hsla, PathBuilder, Pixels, Point, SharedString, TextAlign, TextRun,
    Window, fill, point, px, quad, size, transparent_black,
};
use sdi_ui::theme::Palette;

use super::geometry::{Area, Pt, pt};
use super::light::{Light, Lights, tint};
use super::scene::{Align, Dash, Ink, LAYERS, Mark, Scene, Step, Tip};
use super::text::Face;
use super::viewport::Viewport;

/// How round a wire turns.
pub const BEND: f32 = 7.;
/// Smaller words are left out: they are grey dust, and most of the work.
const LEGIBLE: f32 = 4.5;

/// From the drawing to pixels of the window.
struct Lens {
    origin: Point<Pixels>,
    view: Viewport,
    zoom: f32,
    /// Pixels of the display in one of the window.
    dots: f32,
}

impl Lens {
    fn scale(&self) -> f32 {
        self.view.scale * self.zoom
    }

    fn at(&self, p: Pt) -> Pt {
        let p = self.view.to_screen(p);
        pt(
            f32::from(self.origin.x) + p.x * self.zoom,
            f32::from(self.origin.y) + p.y * self.zoom,
        )
    }

    fn snap(&self, v: f32) -> f32 {
        (v * self.dots).round() / self.dots
    }

    /// Where a line 1 px wide around `v` begins, on whole dots of the display: else it is blurred.
    fn lane(&self, v: f32) -> f32 {
        self.snap(v - 0.5)
    }

    fn bounds(&self, a: &Area) -> Bounds<Pixels> {
        let (from, to) = (self.at(pt(a.x, a.y)), self.at(pt(a.right(), a.bottom())));
        between(self.snap(from.x), self.snap(from.y), self.snap(to.x), self.snap(to.y))
    }

    fn point(&self, p: Pt) -> Point<Pixels> {
        let p = self.at(p);
        point(px(self.lane(p.x) + 0.5), px(self.lane(p.y) + 0.5))
    }
}

fn between(left: f32, top: f32, right: f32, bottom: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(left), px(top)), size(px(right - left), px(bottom - top)))
}

fn spot(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// Triangles of one colour, painted together: hundreds of small paths would each cost as much.
type Heads = Vec<(Hsla, Vec<[Point<Pixels>; 3]>)>;

pub fn paint(
    scene: &Scene,
    view: Viewport,
    lights: &Lights,
    bounds: Bounds<Pixels>,
    p: &Palette,
    window: &mut Window,
    cx: &mut App,
) {
    let zoom = sdi_ui::theme::zoom(cx);
    let lens = Lens {
        origin: bounds.origin,
        view,
        zoom,
        dots: window.scale_factor(),
    };
    let shown = view.shows(pt(
        f32::from(bounds.size.width) / zoom,
        f32::from(bounds.size.height) / zoom,
    ));
    for layer in LAYERS {
        let items = scene
            .items
            .iter()
            .filter(|item| item.layer == layer && item.bounds.overlaps(&shown.grow(8.)))
            .map(|item| (item, lights.of(item.owner, scene)))
            .collect::<Vec<_>>();
        // What is lit comes last, over the wires that stepped back.
        for lit in [false, true] {
            let mut heads: Heads = Vec::new();
            window.paint_layer(|window| {
                for (item, light) in items.iter().filter(|(_, light)| stands_out(*light) == lit) {
                    for mark in &item.marks {
                        paint_mark(mark, *light, &lens, p, &mut heads, window, cx);
                    }
                }
                paint_heads(heads, window);
            });
        }
    }
}

fn stands_out(light: Light) -> bool {
    matches!(light, Light::Near | Light::Chosen | Light::Under)
}

fn paint_mark(
    mark: &Mark,
    light: Light,
    lens: &Lens,
    p: &Palette,
    heads: &mut Heads,
    window: &mut Window,
    cx: &mut App,
) {
    let color = |ink: Ink| tint(ink, light, p);
    match mark {
        Mark::Box {
            area,
            radius,
            fill: ground,
            line,
        } => {
            if area.w == 0. || area.h == 0. {
                if let Some(ink) = line {
                    let (from, to) = (lens.at(pt(area.x, area.y)), lens.at(pt(area.right(), area.bottom())));
                    let (x, y) = (lens.lane(from.x), lens.lane(from.y));
                    let along = between(x, y, lens.snap(to.x).max(x + 1.), lens.snap(to.y).max(y + 1.));
                    window.paint_quad(fill(along, color(*ink)));
                }
                return;
            }
            window.paint_quad(quad(
                lens.bounds(area),
                px(radius * lens.scale()),
                ground.map_or(transparent_black(), color),
                px(if line.is_some() { 1. } else { 0. }),
                line.map_or(transparent_black(), color),
                BorderStyle::Solid,
            ));
        }
        Mark::Shape { steps, fill, line } => {
            if let Some(ground) = fill {
                paint_shape(steps, PathBuilder::fill(), color(*ground), lens, window);
            }
            paint_shape(steps, PathBuilder::stroke(px(1.)), color(*line), lens, window);
        }
        Mark::Wire {
            points,
            dash,
            ink,
            tail,
            head,
        } => {
            let ink = color(*ink);
            paint_wire(points, *dash, (*tail, *head), ink, lens, window);
            if let [first, second, ..] = points[..] {
                paint_tip(*tail, second, first, ink, lens, heads, window);
            }
            if let [.., before, last] = points[..] {
                paint_tip(*head, before, last, ink, lens, heads, window);
            }
        }
        Mark::Text {
            text,
            at,
            align,
            face,
            ink,
        } => paint_text(text, (*at, *align), *face, color(*ink), lens, window, cx),
    }
}

fn paint_shape(steps: &[Step], mut path: PathBuilder, color: Hsla, lens: &Lens, window: &mut Window) {
    for step in steps {
        match step {
            Step::Move(to) => path.move_to(lens.point(*to)),
            Step::Line(to) => path.line_to(lens.point(*to)),
            Step::Curve(a, b, to) => path.cubic_bezier_to(lens.point(*to), lens.point(*a), lens.point(*b)),
            Step::Close => path.close(),
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// How far a wire stops before its end, so that it does not stick out of the tip.
fn short(tip: Tip) -> f32 {
    if tip == Tip::Arrow { 4. } else { 0. }
}

fn paint_wire(points: &[Pt], dash: Dash, tips: (Tip, Tip), color: Hsla, lens: &Lens, window: &mut Window) {
    let mut points = points.iter().map(|p| lens.at(*p)).collect::<Vec<_>>();
    let tip_scale = tip_scale(lens);
    if let [first, second, ..] = points[..] {
        points[0] = first.towards(second, short(tips.0) * tip_scale);
    }
    if let [.., before, last] = points[..] {
        let end = points.len() - 1;
        points[end] = last.towards(before, short(tips.1) * tip_scale);
    }
    let bend = BEND * lens.scale();
    let square = |w: &[Pt]| (w[0].x - w[1].x).abs() < 0.6 || (w[0].y - w[1].y).abs() < 0.6;
    match dash.lengths() {
        None if points.windows(2).all(square) => paint_runs(&points, bend, color, lens, window),
        lengths => {
            let mut path = PathBuilder::stroke(px(1.));
            if let Some(lengths) = lengths {
                path = path.dash_array(&lengths.map(|l| px(l * lens.scale().max(0.6))));
            }
            let lane = |p: Pt| spot(lens.lane(p.x) + 0.5, lens.lane(p.y) + 0.5);
            for (ix, p) in points.iter().enumerate() {
                match (
                    ix.checked_sub(1).and_then(|before| points.get(before)),
                    points.get(ix + 1),
                ) {
                    (None, _) => path.move_to(lane(*p)),
                    (_, None) => path.line_to(lane(*p)),
                    (Some(before), Some(after)) => {
                        let r = bend.min(p.distance(*before) / 2.).min(p.distance(*after) / 2.);
                        path.line_to(lane(p.towards(*before, r)));
                        path.curve_to(lane(p.towards(*after, r)), lane(*p));
                    }
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }
}

/// A line along the axes: thin quads, and for every bend a quad with two borders and one round corner.
fn paint_runs(points: &[Pt], bend: f32, color: Hsla, lens: &Lens, window: &mut Window) {
    let radius = |ix: usize| -> f32 {
        let (Some(before), Some(here), Some(after)) = (
            ix.checked_sub(1).and_then(|i| points.get(i)),
            points.get(ix),
            points.get(ix + 1),
        ) else {
            return 0.;
        };
        bend.min(here.distance(*before) / 2.).min(here.distance(*after) / 2.)
    };
    for (ix, run) in points.windows(2).enumerate() {
        let (from, to) = (run[0], run[1]);
        let (from, to) = (from.towards(to, radius(ix)), to.towards(from, radius(ix + 1)));
        let along = if (from.y - to.y).abs() <= (from.x - to.x).abs() {
            let y = lens.lane(from.y);
            between(lens.snap(from.x.min(to.x)), y, lens.snap(from.x.max(to.x)), y + 1.)
        } else {
            let x = lens.lane(from.x);
            between(x, lens.snap(from.y.min(to.y)), x + 1., lens.snap(from.y.max(to.y)))
        };
        window.paint_quad(fill(along, color));
    }
    for ix in 1..points.len().saturating_sub(1) {
        let r = radius(ix);
        if r < 0.5 {
            continue;
        }
        let (before, here, after) = (points[ix - 1], points[ix], points[ix + 1]);
        let (a, b) = (here.towards(before, r), here.towards(after, r));
        // The corner lies to the left of its middle when both ends are to the right of it.
        let left = a.x.max(b.x) > here.x + 0.01;
        let top = a.y.max(b.y) > here.y + 0.01;
        let (x, y) = (lens.lane(here.x), lens.lane(here.y));
        // Twice the radius: a corner is never rounder than half its quad. The runs are that long.
        let (far_x, far_y) = (
            lens.snap(if left { here.x + r * 2. } else { here.x - r * 2. }),
            lens.snap(if top { here.y + r * 2. } else { here.y - r * 2. }),
        );
        let place = between(
            if left { x } else { far_x },
            if top { y } else { far_y },
            if left { far_x } else { x + 1. },
            if top { far_y } else { y + 1. },
        );
        let one = |yes: bool| if yes { px(1.) } else { px(0.) };
        let round = |yes: bool| if yes { px(r) } else { px(0.) };
        window.paint_quad(quad(
            place,
            Corners {
                top_left: round(left && top),
                top_right: round(!left && top),
                bottom_left: round(left && !top),
                bottom_right: round(!left && !top),
            },
            transparent_black(),
            Edges {
                left: one(left),
                right: one(!left),
                top: one(top),
                bottom: one(!top),
            },
            color,
            BorderStyle::Solid,
        ));
    }
}

/// Tips shrink with the drawing, but not to nothing.
fn tip_scale(lens: &Lens) -> f32 {
    (lens.scale()).clamp(0.5 * lens.zoom, 1.3 * lens.zoom)
}

fn paint_tip(tip: Tip, before: Pt, end: Pt, color: Hsla, lens: &Lens, heads: &mut Heads, window: &mut Window) {
    if tip == Tip::Plain {
        return;
    }
    let (before, end) = (lens.at(before), lens.at(end));
    let end = pt(lens.lane(end.x) + 0.5, lens.lane(end.y) + 0.5);
    let k = tip_scale(lens);
    // Along the wire and across it.
    let back = end.towards(before, 1.);
    let (dx, dy) = (back.x - end.x, back.y - end.y);
    let at = |along: f32, across: f32| {
        let (along, across) = (along * k, across * k);
        spot(end.x + dx * along - dy * across, end.y + dy * along + dx * across)
    };
    let mut strokes = PathBuilder::stroke(px(1.));
    match tip {
        Tip::Plain => return,
        Tip::Arrow => {
            let triangle = [at(0., 0.), at(6., 3.), at(6., -3.)];
            match heads.iter_mut().find(|(c, _)| *c == color) {
                // Wires that end at one place have one tip: a second on it would cut it out.
                Some((_, all)) if all.contains(&triangle) => {}
                Some((_, all)) => all.push(triangle),
                None => heads.push((color, vec![triangle])),
            }
            return;
        }
        Tip::Open => {
            strokes.move_to(at(6., 3.5));
            strokes.line_to(at(0., 0.));
            strokes.line_to(at(6., -3.5));
        }
        Tip::Many => {
            strokes.move_to(at(0., 5.));
            strokes.line_to(at(9., 0.));
            strokes.line_to(at(0., -5.));
        }
        Tip::One => {
            strokes.move_to(at(7., 5.));
            strokes.line_to(at(7., -5.));
        }
    }
    if let Ok(path) = strokes.build() {
        window.paint_path(path, color);
    }
}

fn paint_heads(heads: Heads, window: &mut Window) {
    for (color, triangles) in heads {
        let mut path = PathBuilder::fill();
        for [a, b, c] in triangles {
            path.move_to(a);
            path.line_to(b);
            path.line_to(c);
            path.close();
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
}

fn paint_text(
    text: &SharedString,
    (at, align): (Pt, Align),
    face: Face,
    color: Hsla,
    lens: &Lens,
    window: &mut Window,
    cx: &mut App,
) {
    let wanted = face.size * lens.scale();
    if wanted < LEGIBLE {
        return;
    }
    // Rounded down, so words that fit their box in the drawing also fit it on screen; and few sizes
    // keep the glyphs that are held while one zooms few.
    let font_size = px((wanted * 4.).floor() / 4.);
    let run = TextRun {
        len: text.len(),
        font: face.letters.font(cx),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(text.clone(), font_size, &[run], None);
    let height = font_size * 1.3;
    let at = lens.at(at);
    let width = f32::from(line.width());
    let x = match align {
        Align::Left => at.x,
        Align::Center => at.x - width / 2.,
        Align::Right => at.x - width,
    };
    let origin = spot(lens.snap(x), lens.snap(at.y - f32::from(height) / 2.));
    // A glyph that cannot be drawn leaves a gap; there is nobody to tell.
    let _ = line.paint(origin, height, TextAlign::Left, None, window, cx);
}
