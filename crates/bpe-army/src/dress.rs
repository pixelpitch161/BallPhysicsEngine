//! Ranks close up (stage e, after the falls) and a squad turns about (stage c). Both only renumber a squad's
//! living fighters' ranks and files and move their places in the block; each fighter then walks to its new place on
//! its own.

use crate::battle::{Fighter, Squad};

/// How deep the block is now: its deepest living fighter's rank, plus one (0 when nobody is alive). Once ranks
/// have closed up this is the deepest living file.
pub(crate) fn depth_now(fighters: &[Fighter], q: &Squad) -> u32 {
    fighters[q.first as usize..(q.first + q.started) as usize]
        .iter()
        .filter(|f| f.alive)
        .map(|f| f.rank + 1)
        .max()
        .unwrap_or(0)
}

/// Closes up squad `q`'s ranks: in every file the living step forward to fill gaps, empty files close towards the
/// middle, and while the deepest file is two or more deeper than the shallowest its last fighter goes to the back
/// of the shallowest (the first such file each time). The front rank's distance ahead of the anchor never changes.
pub(crate) fn dress(fighters: &mut [Fighter], q: &mut Squad) {
    let mut living: Vec<u32> = (q.first..q.first + q.started).filter(|&i| fighters[i as usize].alive).collect();
    if living.is_empty() {
        return;
    }
    living.sort_by_key(|&i| (fighters[i as usize].file, fighters[i as usize].rank, i));
    let mut files: Vec<Vec<u32>> = Vec::new();
    let mut last = None;
    for i in living {
        let file = fighters[i as usize].file;
        if last != Some(file) {
            files.push(Vec::new());
            last = Some(file);
        }
        files.last_mut().expect("just pushed").push(i);
    }
    // Each move makes the deepest file shallower, so this always ends; the bound only guards against a mistake.
    for _ in 0..400 {
        let (mut lo, mut hi) = (0, 0);
        for c in 1..files.len() {
            if files[c].len() < files[lo].len() {
                lo = c;
            }
            if files[c].len() > files[hi].len() {
                hi = c;
            }
        }
        if files[hi].len() - files[lo].len() < 2 {
            break;
        }
        let moved = files[hi].pop().expect("the deepest file has fighters");
        files[lo].push(moved);
    }
    let spacing = q.kind.values().spacing;
    let front = -(q.deep as f32 - 1.0) / 2.0 * spacing;
    let across = files.len() as f32;
    for (c, file) in files.iter().enumerate() {
        for (r, &i) in file.iter().enumerate() {
            let f = &mut fighters[i as usize];
            f.file = c as u32;
            f.rank = r as u32;
            f.ox = (c as f32 - (across - 1.0) / 2.0) * spacing;
            f.oy = front + r as f32 * spacing;
        }
    }
    q.files = files.len() as u32;
}

/// Squad `q` turns about: its rear rank becomes its front and its files are mirrored (`deep` and `files` are the
/// block's depth and width as they were when it decided), then its ranks close up. `think` has already moved the
/// anchor to the block's middle, set its depth to `deep` and turned it half a turn, so no place moves on the ground
/// by more than one spacing.
pub(crate) fn about_turn(fighters: &mut [Fighter], q: &mut Squad, deep: u32, files: u32) {
    for f in fighters[q.first as usize..(q.first + q.started) as usize].iter_mut().filter(|f| f.alive) {
        f.rank = (deep - 1).saturating_sub(f.rank);
        f.file = (files - 1).saturating_sub(f.file);
    }
    dress(fighters, q);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::slot;
    use crate::{Battle, Kind, Setup, Side, SquadSetup};

    fn block(wide: u32, deep: u32) -> Battle {
        Battle::new(&Setup {
            squads: vec![SquadSetup {
                order: 1.0,
                ..SquadSetup::new(Side::Blue, Kind::Spearmen, 135.0, 240.0, wide, deep)
            }],
            luck: 1,
            ..Default::default()
        })
    }

    /// The number of fighter `(file, rank)` as the block was set up, `wide` across.
    fn at(wide: u32, file: u32, rank: u32) -> usize {
        (rank * wide + file) as usize
    }

    #[test]
    fn dressing_closes_gaps_balances_files_and_keeps_the_front() {
        let mut b = block(6, 4);
        for (file, rank) in [(2, 0), (2, 1), (2, 2), (2, 3), (4, 0)] {
            b.fighters[at(6, file, rank)].alive = false;
        }
        let (fighters, squads) = (&mut b.fighters, &mut b.squads);
        dress(fighters, &mut squads[0]);
        let q = &b.squads[0];
        assert_eq!(q.files, 5, "the empty file closed up");
        let living: Vec<&Fighter> = b.fighters.iter().filter(|f| f.alive).collect();
        assert_eq!(living.len(), 19);
        let mut lengths = vec![0u32; 5];
        for f in &living {
            assert!(f.file < 5);
            lengths[f.file as usize] += 1;
        }
        for (file, &len) in lengths.iter().enumerate() {
            let mut ranks: Vec<u32> = living.iter().filter(|f| f.file == file as u32).map(|f| f.rank).collect();
            ranks.sort_unstable();
            assert_eq!(ranks, (0..len).collect::<Vec<_>>(), "file {file} has no gaps and no two in one place");
        }
        let (lo, hi) = (lengths.iter().min().unwrap(), lengths.iter().max().unwrap());
        assert!(hi - lo <= 1, "{lengths:?}");
        let front = -(4.0 - 1.0) / 2.0 * 5.2;
        for f in living.iter().filter(|f| f.rank == 0) {
            assert!((f.oy - front).abs() < 1e-5, "the front rank stays where it was");
        }
        // Files are spread evenly about the middle.
        for f in &living {
            assert!((f.ox - (f.file as f32 - 2.0) * 5.2).abs() < 1e-5);
        }
    }

    #[test]
    fn an_about_turn_moves_no_place_more_than_one_spacing() {
        let mut b = block(7, 5);
        for (file, rank) in [(0, 4), (1, 4), (2, 4), (3, 3), (5, 0), (6, 1), (6, 4), (4, 2)] {
            b.fighters[at(7, file, rank)].alive = false;
        }
        {
            let (fighters, squads) = (&mut b.fighters, &mut b.squads);
            dress(fighters, &mut squads[0]);
        }
        let before: Vec<Option<(f32, f32)>> =
            b.fighters.iter().map(|f| f.alive.then(|| slot(&b.squads[0], f.ox, f.oy))).collect();
        // What `think` does to the squad, then what writing its thought does to the fighters.
        let deep = depth_now(&b.fighters, &b.squads[0]);
        let files = b.squads[0].files;
        {
            let q = &mut b.squads[0];
            let spacing = 5.2;
            let shift = ((q.deep as f32 - 1.0) / 2.0 - (deep as f32 - 1.0) / 2.0) * spacing;
            use bpe_core::maths::Maths;
            let (sin, cos) = q.facing.det_sin_cos();
            q.x += cos * shift;
            q.y += sin * shift;
            q.deep = deep;
            q.facing += std::f32::consts::PI;
        }
        let (fighters, squads) = (&mut b.fighters, &mut b.squads);
        about_turn(fighters, &mut squads[0], deep, files);
        let mut moved_at_all = 0;
        for (f, was) in b.fighters.iter().zip(&before) {
            let Some(was) = was else { continue };
            let now = slot(&b.squads[0], f.ox, f.oy);
            let moved = crate::battle::dist(now, *was);
            assert!(moved <= 5.2 + 1e-3, "a place moved {moved}");
            if moved > 1e-3 {
                moved_at_all += 1;
            }
        }
        assert!(moved_at_all < 7, "only fighters in the shorter files step up ({moved_at_all})");
    }
}
