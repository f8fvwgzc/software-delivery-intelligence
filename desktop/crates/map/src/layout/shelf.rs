//! Rows of boxes, for what no wire touches.

use crate::board::geometry::{Pt, pt};

/// Sets boxes in rows no wider than `limit`, and gives the width and height of them all. Without a
/// limit the rows are about twice as wide as they are high together, like a screen.
pub fn shelve(sizes: &[(f32, f32)], limit: f32, gap: f32) -> (Vec<Pt>, f32, f32) {
    let covered: f32 = sizes.iter().map(|(w, h)| (w + gap) * (h + gap)).sum();
    let limit = if limit > 0. { limit } else { (covered * 2.2).sqrt() };
    let (mut x, mut y, mut row, mut wide) = (0_f32, 0_f32, 0_f32, 0_f32);
    let mut spots = Vec::with_capacity(sizes.len());
    for (w, h) in sizes {
        if x > 0. && x + w > limit {
            y += row + gap;
            (x, row) = (0., 0.);
        }
        spots.push(pt(x, y));
        wide = wide.max(x + w);
        row = row.max(*h);
        x += w + gap;
    }
    (spots, wide, y + row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_break_at_the_limit() {
        let (spots, w, h) = shelve(&[(100., 40.); 5], 230., 10.);
        assert_eq!(spots[1], pt(110., 0.));
        assert_eq!(spots[2], pt(0., 50.));
        assert_eq!((w, h), (210., 140.));
    }

    #[test]
    fn without_a_limit_rows_are_wider_than_high() {
        let (spots, w, h) = shelve(&[(200., 48.); 20], 0., 20.);
        assert!(w > h && spots.iter().filter(|s| s.x == 0.).count() > 1);
    }

    #[test]
    fn a_box_wider_than_the_limit_has_its_own_row() {
        let (spots, ..) = shelve(&[(300., 40.), (100., 40.)], 200., 10.);
        assert_eq!(spots, vec![pt(0., 0.), pt(0., 50.)]);
    }
}
