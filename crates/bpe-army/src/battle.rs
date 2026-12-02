//! A battle: the fighters, the squads, the arrows in flight and the fallen, stepped 60 times a second.

use bpe_core::dice::splitmix64;
use bpe_core::maths::Maths;

use crate::act::act;
use crate::arrows::arrow_hits;
use crate::grid::Grid;
use crate::luck::{For, luck};
use crate::push::{keep_on_the_field, pushes};
use crate::setup::facing_at_start;
use crate::think::think;
use crate::{Kind, STEPS_PER_SECOND, Setup, Side};

/// One step's length in seconds.
pub(crate) const DT: f32 = 1.0 / STEPS_PER_SECOND as f32;

/// `from` turned towards `to` by at most `most` radians, the short way round.
pub(crate) fn turn_towards(from: f32, to: f32, most: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let d = ((to - from + PI) % TAU + TAU) % TAU - PI;
    from + d.clamp(-most, most)
}

/// One fighter. Fighters are never removed: a fighter that falls or leaves the field stays, not alive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fighter {
    /// Where it stands, in field units.
    pub x: f32,
    pub y: f32,
    /// The way it faces, in radians (0 is right, [`crate::DOWN`] is down the screen).
    pub facing: f32,
    pub side: Side,
    pub kind: Kind,
    /// Its squad's number in [`Battle::squads`].
    pub squad: u32,
    pub health: i32,
    pub alive: bool,
    /// Its place in the squad's block, across and back from the squad's middle.
    pub(crate) ox: f32,
    pub(crate) oy: f32,
    /// Seconds until it can strike or shoot again.
    pub(crate) cool: f32,
    /// A rider that has made the first strike of its charge.
    pub(crate) charged: bool,
}

/// What a squad is doing, the one word "Show what squads are doing" draws above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SquadState {
    Ready,
    Advance,
    Shoot,
    KeepAway,
    Wait,
    GoRound,
    Charge,
    Fight,
    Run,
    Hold,
}

impl SquadState {
    /// The word drawn above the squad.
    pub fn word(self) -> &'static str {
        match self {
            SquadState::Ready => "ready",
            SquadState::Advance => "advance",
            SquadState::Shoot => "shoot",
            SquadState::KeepAway => "keep away",
            SquadState::Wait => "wait",
            SquadState::GoRound => "go round",
            SquadState::Charge => "charge",
            SquadState::Fight => "fight",
            SquadState::Run => "run",
            SquadState::Hold => "hold",
        }
    }
}

/// One squad: where its block stands and faces (its anchor, which its fighters keep their places around), where
/// its living fighters are on average, and what it is doing.
#[derive(Clone, Debug, PartialEq)]
pub struct Squad {
    pub side: Side,
    pub kind: Kind,
    /// The anchor: where the block's middle should stand.
    pub x: f32,
    pub y: f32,
    /// The way the block faces.
    pub facing: f32,
    /// The middle of its living fighters.
    pub middle: (f32, f32),
    /// Fighters it started with.
    pub started: u32,
    /// Fighters still alive.
    pub alive: u32,
    pub state: SquadState,
    /// The enemy squad it is going for, by number.
    pub target: Option<u32>,
    /// Its first fighter's number: its fighters are `first..first + started`.
    pub(crate) first: u32,
    /// How many of its fighters had an enemy within 13 last step.
    pub(crate) contact: u32,
    /// Seconds since it last had contact, while it is still fighting.
    pub(crate) quiet: f32,
    /// Seconds it has been backing away without room to.
    pub(crate) stuck: f32,
    /// It backed away until it had no room left, and now stands.
    pub(crate) cornered: bool,
    /// The squad it is charging (riders).
    pub(crate) charging: Option<u32>,
    /// The way it runs, once it runs.
    pub(crate) run_angle: f32,
}

/// An arrow in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrow {
    /// Where it was shot from and where it comes down.
    pub from: (f32, f32),
    pub to: (f32, f32),
    /// The step it was shot on and the step it lands on.
    pub shot_at: u32,
    pub lands_at: u32,
    /// The side that shot it: it never hits that side.
    pub side: Side,
    /// The archer that shot it, by number.
    pub(crate) shooter: u32,
}

/// A fighter that fell: where, facing which way, and on which step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fallen {
    pub x: f32,
    pub y: f32,
    pub facing: f32,
    pub side: Side,
    pub kind: Kind,
    pub step: u32,
}

/// How a battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The other side has nobody left on the field.
    Won(Side),
    /// Both sides were gone in the same step.
    NobodyLeft,
}

/// A battle from a setup. It steps itself; the same setup always gives the same battle.
#[derive(Clone, Debug)]
pub struct Battle {
    /// The mended setup it started from.
    setup: Setup,
    pub(crate) step: u32,
    pub(crate) fighters: Vec<Fighter>,
    pub(crate) squads: Vec<Squad>,
    pub(crate) arrows: Vec<Arrow>,
    pub(crate) fallen: Vec<Fallen>,
    outcome: Option<Outcome>,
    /// Both sides had fighters at the start: only then is an outcome ever decided.
    both_sides: bool,
    /// Living fighters of each side in squads that aren't running (Blue, Red).
    counts: [u32; 2],
    /// The census: every living fighter's number, squad by squad; squad `q`'s are
    /// `living[living_from[q]..living_from[q + 1]]`.
    pub(crate) living: Vec<u32>,
    pub(crate) living_from: Vec<u32>,
    /// The living fighters of each side (Blue, Red) by where they stand, as the last stage that built them left
    /// them.
    pub(crate) grids: [Grid; 2],
}

/// Where a fighter's place in its squad's block is, with the block standing where its anchor is.
pub(crate) fn slot(q: &Squad, ox: f32, oy: f32) -> (f32, f32) {
    let (sa, ca) = q.facing.det_sin_cos();
    (q.x - sa * ox - ca * oy, q.y + ca * ox - sa * oy)
}

impl Battle {
    /// The battle at step 0: every squad facing its nearest enemy, every fighter in its place with full health.
    pub fn new(setup: &Setup) -> Battle {
        let setup = setup.mended();
        let facings = facing_at_start(&setup.squads);
        let mut fighters = Vec::with_capacity(setup.fighters() as usize);
        let mut squads = Vec::with_capacity(setup.squads.len());
        for (n, (s, &facing)) in setup.squads.iter().zip(&facings).enumerate() {
            let k = s.kind.values();
            let started = s.wide * s.deep;
            let q = Squad {
                side: s.side,
                kind: s.kind,
                x: s.x,
                y: s.y,
                facing,
                middle: (s.x, s.y),
                started,
                alive: started,
                state: SquadState::Ready,
                target: None,
                first: fighters.len() as u32,
                contact: 0,
                quiet: 0.0,
                stuck: 0.0,
                cornered: false,
                charging: None,
                run_angle: 0.0,
            };
            for rank in 0..s.deep {
                for col in 0..s.wide {
                    let ox = (col as f32 - (s.wide - 1) as f32 / 2.0) * k.spacing;
                    let oy = (rank as f32 - (s.deep - 1) as f32 / 2.0) * k.spacing;
                    let (x, y) = slot(&q, ox, oy);
                    let cool = luck(setup.luck, 0, fighters.len() as u32, For::StartWait) * 1.2;
                    fighters.push(Fighter {
                        x,
                        y,
                        facing,
                        side: s.side,
                        kind: s.kind,
                        squad: n as u32,
                        health: k.health,
                        alive: true,
                        ox,
                        oy,
                        cool,
                        charged: false,
                    });
                }
            }
            squads.push(q);
        }
        let setup_field = setup.field;
        let mut b = Battle {
            setup,
            step: 0,
            fighters,
            squads,
            arrows: Vec::new(),
            fallen: Vec::new(),
            outcome: None,
            both_sides: false,
            counts: [0; 2],
            living: Vec::new(),
            living_from: Vec::new(),
            grids: [Grid::new(setup_field), Grid::new(setup_field)],
        };
        b.census();
        b.both_sides = b.counts.iter().all(|&n| n > 0);
        b
    }

    /// One step of 1/60 s.
    ///
    /// Each stage reads the battle as the stage before left it and gathers its writes, which land after the whole
    /// stage, in fighter order: (a) the grids of the living; (b) the census (each squad's living count and middle,
    /// kept from the end of the last step); (c) squads think; (d) fighters act; (e) hits land and fighters fall;
    /// (f) bodies push apart and stay on the field; (g) arrows due this step land; (h) the census again, and the
    /// outcome.
    pub fn step(&mut self) {
        let n = self.step + 1;
        // (a)
        self.build_grids();
        // (c)
        let thoughts: Vec<_> = (0..self.squads.len()).map(|q| think(self, q)).collect();
        for (q, t) in thoughts.into_iter().enumerate() {
            if t.fresh_charges {
                let (first, started) = (self.squads[q].first as usize, self.squads[q].started as usize);
                for f in &mut self.fighters[first..first + started] {
                    f.charged = false;
                }
            }
            self.squads[q] = t.squad;
        }
        // (d)
        let deeds: Vec<_> = (0..self.fighters.len()).map(|i| self.fighters[i].alive.then(|| act(self, i, n))).collect();
        for q in &mut self.squads {
            q.contact = 0;
        }
        let mut hits = Vec::new();
        for (i, deed) in deeds.into_iter().enumerate() {
            let Some(d) = deed else { continue };
            let f = &mut self.fighters[i];
            (f.x, f.y, f.facing, f.cool, f.charged) = (d.x, d.y, d.facing, d.cool, d.charged);
            if d.contact {
                self.squads[f.squad as usize].contact += 1;
            }
            if d.backfired {
                hits.push((i as u32, 2));
            }
            hits.extend(d.hit);
            self.arrows.extend(d.arrow);
        }
        // (e)
        self.land(&hits, n);
        // (f)
        self.build_grids();
        let pushed = pushes(self);
        for (f, (px, py)) in self.fighters.iter_mut().zip(pushed) {
            f.x += px;
            f.y += py;
        }
        keep_on_the_field(self);
        // (g)
        if self.arrows.iter().any(|w| w.lands_at <= n) {
            self.build_grids();
            let hits = arrow_hits(self, n);
            self.arrows.retain(|w| w.lands_at > n);
            self.land(&hits, n);
        }
        // (h)
        self.step = n;
        self.census();
        if self.outcome.is_none() && self.both_sides {
            self.outcome = match self.counts {
                [0, 0] => Some(Outcome::NobodyLeft),
                [0, _] => Some(Outcome::Won(Side::Red)),
                [_, 0] => Some(Outcome::Won(Side::Blue)),
                _ => None,
            };
        }
    }

    /// Hits land (summed per fighter), then every fighter at 0 health or less falls, in fighter order.
    fn land(&mut self, hits: &[(u32, i32)], n: u32) {
        for &(j, takes) in hits {
            self.fighters[j as usize].health -= takes;
        }
        for f in self.fighters.iter_mut().filter(|f| f.alive && f.health <= 0) {
            f.alive = false;
            self.fallen.push(Fallen { x: f.x, y: f.y, facing: f.facing, side: f.side, kind: f.kind, step: n });
        }
    }

    /// Steps until the battle is at `step`. Forwards it steps on; backwards it starts again from the setup, which
    /// gives exactly the battle a fresh run gives.
    pub fn run_to(&mut self, step: u32) {
        if step < self.step {
            *self = Battle::new(&self.setup);
        }
        while self.step < step {
            self.step();
        }
    }

    /// Steps taken since the start.
    pub fn step_no(&self) -> u32 {
        self.step
    }

    /// Seconds since the start.
    pub fn time(&self) -> f32 {
        self.step as f32 / STEPS_PER_SECOND as f32
    }

    /// The (mended) setup the battle started from.
    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// Every fighter ever placed, in setup order, each squad rank by rank from the front.
    pub fn fighters(&self) -> &[Fighter] {
        &self.fighters
    }

    /// Every squad, in setup order.
    pub fn squads(&self) -> &[Squad] {
        &self.squads
    }

    /// The arrows in flight.
    pub fn arrows(&self) -> &[Arrow] {
        &self.arrows
    }

    /// The fallen, oldest first.
    pub fn fallen(&self) -> &[Fallen] {
        &self.fallen
    }

    /// A side's living fighters in squads that aren't running away.
    pub fn count(&self, side: Side) -> u32 {
        self.counts[side as usize]
    }

    /// How the battle ended, once it has. It never changes after.
    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// A number that changes when anything about any fighter changes: the step, then every fighter's place,
    /// facing, health and whether it is alive, then how many arrows are in flight and how many have fallen.
    pub fn hash(&self) -> u64 {
        let fold = |h: u64, v: u64| splitmix64(h ^ v).wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut h = fold(0, self.step as u64);
        for f in &self.fighters {
            for v in [f.x.to_bits(), f.y.to_bits(), f.facing.to_bits(), f.health as u32, f.alive as u32] {
                h = fold(h, v as u64);
            }
        }
        h = fold(h, self.arrows.len() as u64);
        fold(h, self.fallen.len() as u64)
    }

    /// Lists each side's living fighters by where they stand.
    fn build_grids(&mut self) {
        for side in Side::ALL {
            self.grids[side as usize].build(&self.fighters, |f| f.alive && f.side == side);
        }
    }

    /// Counts each squad's living fighters and finds their middle, lists them, and counts each side.
    fn census(&mut self) {
        self.living.clear();
        self.living_from.clear();
        self.counts = [0; 2];
        for q in &mut self.squads {
            self.living_from.push(self.living.len() as u32);
            let (mut n, mut sx, mut sy) = (0u32, 0.0f32, 0.0f32);
            for i in q.first..q.first + q.started {
                let f = &self.fighters[i as usize];
                if f.alive {
                    n += 1;
                    sx += f.x;
                    sy += f.y;
                    self.living.push(i);
                }
            }
            q.alive = n;
            if n > 0 {
                q.middle = (sx / n as f32, sy / n as f32);
            }
            if q.state != SquadState::Run {
                self.counts[q.side as usize] += n;
            }
        }
        self.living_from.push(self.living.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DOWN, Kind, Setup, Side, SquadSetup, UP, setups};

    #[test]
    fn a_squad_stands_in_ranks_facing_its_nearest_enemy() {
        let b = Battle::new(&setups::get("spears_riders"));
        assert_eq!((b.fighters().len(), b.squads().len(), b.step_no()), (30 + 16, 2, 0));
        assert_eq!((b.count(Side::Blue), b.count(Side::Red)), (30, 16));
        assert!((b.squads()[0].facing - UP).abs() < 1e-5 && (b.squads()[1].facing - DOWN).abs() < 1e-5);
        // Blue's front rank is nearer the enemy than its back rank, 5.2 apart, 10 across.
        let ys: Vec<f32> = b.fighters()[..30].iter().map(|f| f.y).collect();
        let (front, back) = (ys.iter().cloned().fold(f32::MAX, f32::min), ys.iter().cloned().fold(f32::MIN, f32::max));
        assert!((back - front - 2.0 * 5.2).abs() < 1e-3);
        // The first ten fighters are the front rank, left to right.
        let (first, tenth) = (&b.fighters()[0], &b.fighters()[9]);
        assert!((tenth.x - first.x - 9.0 * 5.2).abs() < 1e-3 && (tenth.y - front).abs() < 1e-3);
        assert!(b.fighters().iter().all(|f| f.alive && f.health == f.kind.values().health));
        assert!(b.fighters()[..30].iter().all(|f| f.squad == 0 && f.side == Side::Blue && f.kind == Kind::Spearmen));
        assert_eq!(b.squads()[0].state, SquadState::Ready);
        assert_eq!((b.squads()[0].started, b.squads()[0].alive), (30, 30));
        assert!(b.outcome().is_none() && b.arrows().is_empty() && b.fallen().is_empty());
    }

    #[test]
    fn with_no_enemy_blue_faces_up_and_red_down() {
        for (side, want) in [(Side::Blue, UP), (Side::Red, DOWN)] {
            let s = Setup {
                squads: vec![SquadSetup { side, kind: Kind::Archers, x: 135.0, y: 240.0, wide: 4, deep: 2 }],
                ..Default::default()
            };
            let b = Battle::new(&s);
            assert!((b.squads()[0].facing - want).abs() < 1e-6, "{side:?}");
            assert!(b.fighters().iter().all(|f| (f.facing - want).abs() < 1e-6));
        }
    }

    #[test]
    fn the_first_wait_comes_from_luck() {
        let cools = |luck| -> Vec<f32> {
            Battle::new(&Setup { luck, ..setups::get("spears_spears") }).fighters.iter().map(|f| f.cool).collect()
        };
        let one = cools(1);
        assert!(one.iter().all(|c| (0.0..1.2).contains(c)));
        assert!(one.iter().any(|&c| c != one[0]), "each fighter waits its own time");
        assert_eq!(one, cools(1));
        assert_ne!(one, cools(2));
    }

    #[test]
    fn a_battle_can_cross_threads() {
        fn is_send<T: Send>() {}
        is_send::<Battle>();
    }

    #[test]
    fn the_eight_setups_are_the_sketchs() {
        let all = setups::all();
        assert_eq!(all.len(), 8);
        let names: Vec<&str> = all.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            names,
            [
                "example",
                "spears_riders",
                "spears_archers",
                "riders_archers",
                "archers_archers",
                "riders_riders",
                "spears_spears",
                "lone_rider"
            ]
        );
        let count = |name: &str| {
            let b = Battle::new(&setups::get(name));
            (b.count(Side::Blue), b.count(Side::Red))
        };
        assert_eq!(count("example"), (85, 98));
        assert_eq!(count("lone_rider"), (1, 200));
        assert!(all.iter().all(|(_, s)| s.luck == 1 && !s.can_run_away));
    }
}
