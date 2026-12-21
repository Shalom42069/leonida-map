//! Readable marker density without cluster bubbles.
//!
//! The world is cut into square cells whose size follows the zoom in powers of two. In every
//! cell the highest-ranked place is drawn as a full icon; all others stay visible as small
//! dots. Because the cells are anchored in the world and nest when zooming, markers do not
//! jump while panning and zooming in only ever turns dots into icons.

use std::collections::HashMap;

/// World size of a cell: the power of two that puts cells at `target_px` .. `2 * target_px` on screen.
pub fn cell_size(zoom: f32, target_px: f32) -> f32 {
    2f32.powi((target_px / zoom).log2().ceil() as i32)
}

#[derive(Debug, Default, PartialEq)]
pub struct Shown {
    pub icons: Vec<usize>,
    pub dots: Vec<usize>,
}

/// `points` yields (index, x, y, rank); the better rank wins, then the lower index.
/// Cell winners closer than `min_gap` (at most one cell) to a better winner next door
/// would overlap it, so they are shown as dots too.
pub fn declutter(points: impl Iterator<Item = (usize, f32, f32, u32)>, cell: f32, min_gap: f32) -> Shown {
    type Winner = (std::cmp::Reverse<u32>, usize, f32, f32);
    let mut winners: HashMap<(i32, i32), Winner> = HashMap::new();
    let mut shown = Shown::default();
    for (index, x, y, rank) in points {
        let candidate = (std::cmp::Reverse(rank), index, x, y);
        let best = winners.entry(((x / cell).floor() as i32, (y / cell).floor() as i32)).or_insert(candidate);
        if (candidate.0, candidate.1) < (best.0, best.1) {
            shown.dots.push(std::mem::replace(best, candidate).1);
        } else if candidate.1 != best.1 {
            shown.dots.push(index);
        }
    }
    let mut order: Vec<((i32, i32), Winner)> = winners.into_iter().collect();
    order.sort_by_key(|(_, w)| (w.0, w.1));
    let mut kept: HashMap<(i32, i32), (f32, f32)> = HashMap::new();
    for ((cx, cy), (_, index, x, y)) in order {
        let mut neighbours = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (cx + dx, cy + dy)));
        if neighbours.any(|key| kept.get(&key).is_some_and(|k| (k.0 - x).hypot(k.1 - y) < min_gap)) {
            shown.dots.push(index);
        } else {
            kept.insert((cx, cy), (x, y));
            shown.icons.push(index);
        }
    }
    shown.icons.sort_unstable();
    shown.dots.sort_unstable();
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINTS: [(usize, f32, f32, u32); 6] =
        [(0, 10.0, 10.0, 1), (1, 20.0, 20.0, 4), (2, 30.0, 5.0, 4), (3, 300.0, 10.0, 0), (4, -5.0, -5.0, 2), (5, 70.0, 70.0, 3)];

    #[test]
    fn best_rank_wins_the_cell_and_the_rest_become_dots() {
        let shown = declutter(POINTS.into_iter(), 64.0, 0.0);
        assert_eq!(shown.icons, [1, 3, 4, 5]); // 1 beats 2 on the tie by index, 0 loses on rank
        assert_eq!(shown.dots, [0, 2]);
    }

    #[test]
    fn every_point_is_shown_exactly_once() {
        for cell in [1.0, 16.0, 64.0, 1024.0] {
            let shown = declutter(POINTS.into_iter(), cell, 0.0);
            let mut all: Vec<usize> = shown.icons.iter().chain(&shown.dots).copied().collect();
            all.sort_unstable();
            assert_eq!(all, [0, 1, 2, 3, 4, 5]);
        }
    }

    #[test]
    fn zooming_in_never_hides_an_icon() {
        let mut previous: Vec<usize> = Vec::new();
        for cell in [1024.0, 512.0, 256.0, 128.0, 64.0, 32.0, 16.0, 8.0] {
            let icons = declutter(POINTS.into_iter(), cell, 0.0).icons;
            assert!(previous.iter().all(|i| icons.contains(i)), "cell {cell}");
            previous = icons;
        }
        assert_eq!(previous.len(), POINTS.len());
    }

    #[test]
    fn close_winners_of_neighbouring_cells_do_not_overlap() {
        // 60 and 68 lie in different 64-unit cells but only 8 apart.
        let points = [(0, 60.0, 10.0, 1), (1, 68.0, 10.0, 3), (2, 120.0, 10.0, 1)];
        assert_eq!(declutter(points.into_iter(), 64.0, 0.0).icons, [0, 1]);
        let shown = declutter(points.into_iter(), 64.0, 30.0);
        assert_eq!((shown.icons, shown.dots), (vec![1], vec![0, 2]));
        // Far enough apart, both stay.
        assert_eq!(declutter(points.into_iter(), 64.0, 7.0).icons, [0, 1]);
    }

    #[test]
    fn cells_follow_the_zoom_in_powers_of_two() {
        assert_eq!(cell_size(1.0, 100.0), 128.0);
        assert_eq!(cell_size(2.0, 100.0), 64.0);
        assert_eq!(cell_size(0.05, 100.0), 2048.0);
        let (zoom, target) = (0.37, 150.0);
        let on_screen = cell_size(zoom, target) * zoom;
        assert!((target..2.0 * target).contains(&on_screen));
    }
}
