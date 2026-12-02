//! A grid of 10-unit cells over the field, listing which fighters stand in each, so a fighter finds its
//! neighbours without looking at every fighter. Fighters outside the field go to the edge cells.

use crate::Fighter;

/// A cell's size in field units.
const CELL: f32 = 10.0;

/// The fighters in each cell, cell by cell, each cell's in fighter order. Rebuilt in place (no new memory once it
/// has grown).
#[derive(Clone, Debug)]
pub(crate) struct Grid {
    /// Cells across and down: the field plus one cell all round (a one-screen field of 270 x 480 is 29 x 50).
    across: usize,
    down: usize,
    /// Where each cell's fighters start in `items` (one more entry than there are cells).
    start: Vec<u32>,
    /// Fighter numbers.
    items: Vec<u32>,
    /// Where the next fighter of each cell goes while building.
    fill: Vec<u32>,
}

impl Grid {
    /// An empty grid over a field of `field` (width, height) field units.
    pub(crate) fn new(field: (f32, f32)) -> Grid {
        let cells = |size: f32| (size.max(0.0) / CELL).ceil() as usize + 2;
        Grid { across: cells(field.0), down: cells(field.1), start: Vec::new(), items: Vec::new(), fill: Vec::new() }
    }

    fn cell_x(&self, x: f32) -> usize {
        ((x / CELL).floor() as i32 + 1).clamp(0, self.across as i32 - 1) as usize
    }

    fn cell_y(&self, y: f32) -> usize {
        ((y / CELL).floor() as i32 + 1).clamp(0, self.down as i32 - 1) as usize
    }

    /// Lists every fighter that `keep` accepts.
    pub(crate) fn build(&mut self, fighters: &[Fighter], keep: impl Fn(&Fighter) -> bool) {
        let (across, cells) = (self.across, self.across * self.down);
        self.start.clear();
        self.start.resize(cells + 1, 0);
        for f in fighters.iter().filter(|f| keep(f)) {
            let c = self.cell_y(f.y) * across + self.cell_x(f.x);
            self.start[c + 1] += 1;
        }
        for c in 0..cells {
            self.start[c + 1] += self.start[c];
        }
        self.items.clear();
        self.items.resize(self.start[cells] as usize, 0);
        self.fill.clear();
        self.fill.extend_from_slice(&self.start[..cells]);
        for (i, f) in fighters.iter().enumerate().filter(|(_, f)| keep(f)) {
            let c = self.cell_y(f.y) * across + self.cell_x(f.x);
            self.items[self.fill[c] as usize] = i as u32;
            self.fill[c] += 1;
        }
    }

    /// Every listed fighter in the cells that a circle of radius `r` round (`x`, `y`) touches (and more: the caller
    /// checks the distance), row by row, each cell's in fighter order.
    pub(crate) fn near(&self, x: f32, y: f32, r: f32) -> impl Iterator<Item = u32> + '_ {
        let (x0, x1) = (self.cell_x(x - r), self.cell_x(x + r));
        let (y0, y1) = (self.cell_y(y - r), self.cell_y(y + r));
        let across = self.across;
        (y0..=y1).flat_map(move |cy| {
            let (a, z) = (self.start[cy * across + x0] as usize, self.start[cy * across + x1 + 1] as usize);
            self.items[a..z].iter().copied()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Battle, setups};

    #[test]
    fn the_grid_finds_every_fighter_within_reach() {
        let mut b = Battle::new(&setups::get("example"));
        // Scatter them, some off the field.
        for (i, f) in b.fighters.iter_mut().enumerate() {
            f.x = (i * 37 % 300) as f32 - 15.0;
            f.y = (i * 53 % 520) as f32 - 20.0;
        }
        let mut g = Grid::new(crate::FIELD);
        assert_eq!((g.across, g.down), (29, 50));
        g.build(&b.fighters, |f| f.alive);
        for (x, y, r) in [(0.0, 0.0, 30.0), (135.0, 240.0, 20.0), (265.0, 475.0, 13.0), (-10.0, 300.0, 30.0)] {
            let mut found: Vec<u32> = g.near(x, y, r).collect();
            found.sort();
            let want: Vec<u32> = (0..b.fighters.len() as u32)
                .filter(|&i| {
                    let f = &b.fighters[i as usize];
                    (f.x - x) * (f.x - x) + (f.y - y) * (f.y - y) <= r * r
                })
                .collect();
            assert!(want.iter().all(|w| found.contains(w)), "near ({x}, {y}) within {r}");
        }
    }

    #[test]
    fn a_big_field_has_cells_all_over_it() {
        let mut b = Battle::new(&setups::get("example"));
        for (i, f) in b.fighters.iter_mut().enumerate() {
            f.x = (i * 377 % 2750) as f32 - 25.0;
            f.y = (i * 531 % 4850) as f32 - 25.0;
        }
        let mut g = Grid::new(crate::MAX_FIELD);
        assert_eq!((g.across, g.down), (272, 482));
        g.build(&b.fighters, |f| f.alive);
        for (x, y, r) in [(2690.0, 4790.0, 30.0), (1350.0, 2400.0, 20.0), (2710.0, 10.0, 30.0)] {
            let found: Vec<u32> = g.near(x, y, r).collect();
            for (i, f) in b.fighters.iter().enumerate() {
                if (f.x - x) * (f.x - x) + (f.y - y) * (f.y - y) <= r * r {
                    assert!(found.contains(&(i as u32)), "near ({x}, {y}) within {r}");
                }
            }
        }
    }
}
