//! A grid of 10-unit cells over the field, listing which fighters stand in each, so a fighter finds its
//! neighbours without looking at every fighter. Fighters outside the field go to the edge cells.

use crate::Fighter;

/// A cell's size in field units.
const CELL: f32 = 10.0;
/// Cells across and down: the field plus one cell all round (the field is 270 x 480).
const ACROSS: usize = 29;
const DOWN: usize = 50;

/// The fighters in each cell, cell by cell, each cell's in fighter order. Rebuilt in place (no new memory once it
/// has grown).
#[derive(Clone, Debug, Default)]
pub(crate) struct Grid {
    /// Where each cell's fighters start in `items` (one more entry than there are cells).
    start: Vec<u32>,
    /// Fighter numbers.
    items: Vec<u32>,
    /// Where the next fighter of each cell goes while building.
    fill: Vec<u32>,
}

fn cell_x(x: f32) -> usize {
    ((x / CELL).floor() as i32 + 1).clamp(0, ACROSS as i32 - 1) as usize
}

fn cell_y(y: f32) -> usize {
    ((y / CELL).floor() as i32 + 1).clamp(0, DOWN as i32 - 1) as usize
}

impl Grid {
    /// Lists every fighter that `keep` accepts.
    pub(crate) fn build(&mut self, fighters: &[Fighter], keep: impl Fn(&Fighter) -> bool) {
        let cells = ACROSS * DOWN;
        self.start.clear();
        self.start.resize(cells + 1, 0);
        for f in fighters.iter().filter(|f| keep(f)) {
            self.start[cell_y(f.y) * ACROSS + cell_x(f.x) + 1] += 1;
        }
        for c in 0..cells {
            self.start[c + 1] += self.start[c];
        }
        self.items.clear();
        self.items.resize(self.start[cells] as usize, 0);
        self.fill.clear();
        self.fill.extend_from_slice(&self.start[..cells]);
        for (i, f) in fighters.iter().enumerate().filter(|(_, f)| keep(f)) {
            let c = cell_y(f.y) * ACROSS + cell_x(f.x);
            self.items[self.fill[c] as usize] = i as u32;
            self.fill[c] += 1;
        }
    }

    /// Every listed fighter in the cells that a circle of radius `r` round (`x`, `y`) touches (and more: the caller
    /// checks the distance), row by row, each cell's in fighter order.
    pub(crate) fn near(&self, x: f32, y: f32, r: f32) -> impl Iterator<Item = u32> + '_ {
        let (x0, x1) = (cell_x(x - r), cell_x(x + r));
        let (y0, y1) = (cell_y(y - r), cell_y(y + r));
        (y0..=y1).flat_map(move |cy| {
            let (a, z) = (self.start[cy * ACROSS + x0] as usize, self.start[cy * ACROSS + x1 + 1] as usize);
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
        let mut g = Grid::default();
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
}
