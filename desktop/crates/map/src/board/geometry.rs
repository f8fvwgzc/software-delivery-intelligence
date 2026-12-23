//! Points and areas of a drawing, in design pixels. Plain numbers, so layouts are tested without a window.

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

pub fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

impl Pt {
    pub fn distance(self, to: Pt) -> f32 {
        (to.x - self.x).hypot(to.y - self.y)
    }

    /// The point `length` away on the way to `to`.
    pub fn towards(self, to: Pt, length: f32) -> Pt {
        let whole = self.distance(to);
        if whole == 0. {
            return self;
        }
        let share = length / whole;
        pt(self.x + (to.x - self.x) * share, self.y + (to.y - self.y) * share)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}

impl Area {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> Pt {
        pt(self.x + self.w / 2., self.y + self.h / 2.)
    }

    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    pub fn overlaps(&self, other: &Area) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }

    pub fn grow(&self, by: f32) -> Area {
        area(self.x - by, self.y - by, self.w + by * 2., self.h + by * 2.)
    }

    pub fn union(&self, other: &Area) -> Area {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        area(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    /// The smallest area around all of them.
    pub fn around<'a>(areas: impl IntoIterator<Item = &'a Area>) -> Option<Area> {
        areas.into_iter().copied().reduce(|all, one| all.union(&one))
    }

    pub fn around_points(points: &[Pt]) -> Option<Area> {
        let spots = points.iter().map(|p| area(p.x, p.y, 0., 0.)).collect::<Vec<_>>();
        Area::around(&spots)
    }
}

/// Drops repeated points and those on a straight run, so that every point left is a bend.
pub fn simplify(points: &[Pt]) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::with_capacity(points.len());
    for &p in points {
        if out.last().is_some_and(|last| last.distance(p) < 0.5) {
            continue;
        }
        while let [.., a, b] = out[..] {
            // Zero when `b` lies on the line from `a` to `p`.
            let cross = (b.x - a.x) * (p.y - b.y) - (b.y - a.y) * (p.x - b.x);
            if cross.abs() >= 0.5 {
                break;
            }
            out.pop();
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_run_keeps_only_its_ends() {
        let line = [pt(0., 0.), pt(10., 0.), pt(10., 0.), pt(20., 0.), pt(20., 30.)];
        assert_eq!(simplify(&line), vec![pt(0., 0.), pt(20., 0.), pt(20., 30.)]);
    }

    #[test]
    fn areas_touching_at_an_edge_do_not_overlap() {
        let a = area(0., 0., 10., 10.);
        assert!(!a.overlaps(&area(10., 0., 10., 10.)));
        assert!(a.overlaps(&area(9., 9., 10., 10.)));
        assert_eq!(a.union(&area(20., -5., 5., 5.)), area(0., -5., 25., 15.));
    }
}
