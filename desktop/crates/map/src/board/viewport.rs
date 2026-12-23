//! Where one looks at a drawing: how far it is moved and how large it is shown. Lengths are design
//! pixels, so the app's own zoom enlarges a board like everything else.

use super::geometry::{Area, Pt, area, pt};

pub const SMALLEST: f32 = 0.12;
pub const LARGEST: f32 = 2.5;
/// Under this words are too small to read, so a large drawing starts at its beginning instead.
const READABLE: f32 = 0.62;
/// Free room around a drawing that was fitted. The top holds the way back.
const ROOM: Pt = pt_const(36., 48.);

const fn pt_const(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

/// Which part of a drawing is shown when it is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fit {
    /// All of it, however small.
    Whole,
    /// All of it while it can be read, else its beginning.
    #[default]
    Readable,
}

/// On screen a point `p` of the drawing is at `pan + p * scale`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub pan: Pt,
    pub scale: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            pan: Pt::default(),
            scale: 1.,
        }
    }
}

impl Viewport {
    pub fn to_screen(self, p: Pt) -> Pt {
        pt(self.pan.x + p.x * self.scale, self.pan.y + p.y * self.scale)
    }

    pub fn to_drawing(self, p: Pt) -> Pt {
        pt((p.x - self.pan.x) / self.scale, (p.y - self.pan.y) / self.scale)
    }

    /// The part of the drawing that a window of `size` shows.
    pub fn shows(self, size: Pt) -> Area {
        let from = self.to_drawing(Pt::default());
        area(from.x, from.y, size.x / self.scale, size.y / self.scale)
    }

    pub fn moved(self, by: Pt) -> Self {
        Self {
            pan: pt(self.pan.x + by.x, self.pan.y + by.y),
            ..self
        }
    }

    /// Larger or smaller around the point `at` of the screen, which stays where it is.
    pub fn zoomed(self, at: Pt, factor: f32) -> Self {
        let scale = (self.scale * factor).clamp(SMALLEST, LARGEST);
        let fixed = self.to_drawing(at);
        Self {
            pan: pt(at.x - fixed.x * scale, at.y - fixed.y * scale),
            scale,
        }
    }

    pub fn fitted(content: Area, size: Pt, fit: Fit) -> Self {
        let free = pt((size.x - ROOM.x * 2.).max(1.), (size.y - ROOM.y * 2.).max(1.));
        let whole = (free.x / content.w.max(1.)).min(free.y / content.h.max(1.));
        let scale = match fit {
            Fit::Whole => whole,
            // Up to its size: a small drawing is not blown up.
            Fit::Readable => whole.max(READABLE),
        }
        .clamp(SMALLEST, 1.);
        // In the middle when there is room, else from its beginning.
        let start = |free: f32, room: f32, from: f32, length: f32| {
            let spare = free - length * scale;
            room + (spare / 2.).max(0.) - from * scale
        };
        Self {
            pan: pt(
                start(free.x, ROOM.x, content.x, content.w),
                start(free.y, ROOM.y, content.y, content.h),
            ),
            scale,
        }
    }

    /// Keeps a corner of the drawing in the window: nobody scrolls into nothing.
    pub fn held(self, content: Area, size: Pt) -> Self {
        const KEEP: f32 = 60.;
        let hold = |pan: f32, from: f32, length: f32, size: f32| {
            let (first, last) = (from * self.scale, (from + length) * self.scale);
            pan.clamp((KEEP - last).min(size - KEEP - first), size - KEEP - first)
        };
        Self {
            pan: pt(
                hold(self.pan.x, content.x, content.w, size.x),
                hold(self.pan.y, content.y, content.h, size.y),
            ),
            ..self
        }
    }

    /// The least move that brings `wanted` into view, a little away from the edges.
    pub fn showing(self, wanted: Area, size: Pt) -> Self {
        const AWAY: f32 = 56.;
        let shift = |pan: f32, from: f32, length: f32, size: f32| {
            let (first, last) = (pan + from * self.scale, pan + (from + length) * self.scale);
            if first < AWAY {
                AWAY - first
            } else if last > size - AWAY {
                (size - AWAY - last).max(AWAY - first)
            } else {
                0.
            }
        };
        self.moved(pt(
            shift(self.pan.x, wanted.x, wanted.w, size.x),
            shift(self.pan.y, wanted.y, wanted.h, size.y),
        ))
    }

    /// A share of the way to `to`, slower towards its end.
    pub fn glide(self, to: Self, share: f32) -> Self {
        let eased = 1. - (1. - share.clamp(0., 1.)).powi(3);
        let mix = |a: f32, b: f32| a + (b - a) * eased;
        Self {
            pan: pt(mix(self.pan.x, to.pan.x), mix(self.pan.y, to.pan.y)),
            scale: mix(self.scale, to.scale),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Pt = pt_const(1000., 600.);

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let view = Viewport::default().moved(pt(30., -20.));
        let at = pt(400., 300.);
        let before = view.to_drawing(at);
        let after = view.zoomed(at, 1.4).to_drawing(at);
        assert!(near(before.x, after.x) && near(before.y, after.y));
        assert!(near(view.zoomed(at, 100.).scale, LARGEST));
        assert!(near(view.zoomed(at, 0.0001).scale, SMALLEST));
    }

    #[test]
    fn a_small_drawing_is_shown_in_the_middle_in_its_size() {
        let view = Viewport::fitted(area(10., 10., 200., 100.), SIZE, Fit::Readable);
        assert!(near(view.scale, 1.));
        let middle = view.to_screen(area(10., 10., 200., 100.).center());
        assert!(near(middle.x, 500.) && near(middle.y, 300.));
    }

    #[test]
    fn a_large_drawing_starts_at_its_beginning_or_is_shown_whole() {
        let content = area(-50., 0., 8000., 300.);
        let readable = Viewport::fitted(content, SIZE, Fit::Readable);
        assert!(near(readable.scale, READABLE));
        assert!(near(readable.to_screen(pt(-50., 0.)).x, ROOM.x));
        let whole = Viewport::fitted(content, SIZE, Fit::Whole);
        assert!(whole.shows(SIZE).right() > content.right());
    }

    #[test]
    fn the_drawing_cannot_be_lost() {
        let content = area(0., 0., 400., 400.);
        let far = Viewport::default().moved(pt(9000., -9000.)).held(content, SIZE);
        assert!(far.shows(SIZE).overlaps(&content));
        let fine = Viewport::default().moved(pt(20., 20.));
        assert_eq!(fine.held(content, SIZE), fine);
    }

    #[test]
    fn showing_moves_no_more_than_needed() {
        let view = Viewport::default();
        assert_eq!(view.showing(area(200., 200., 100., 50.), SIZE), view);
        let moved = view.showing(area(1200., 200., 100., 50.), SIZE);
        assert!(near(moved.to_screen(pt(1300., 200.)).x, 944.) && near(moved.pan.y, 0.));
    }

    #[test]
    fn a_glide_begins_and_ends_where_it_should() {
        let (a, b) = (Viewport::default(), Viewport::default().moved(pt(100., 0.)));
        assert_eq!(a.glide(b, 0.), a);
        assert_eq!(a.glide(b, 1.), b);
        assert!(a.glide(b, 0.5).pan.x > 50.);
    }
}
