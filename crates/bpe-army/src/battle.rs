//! A battle: the fighters, the squads, the arrows in flight and the fallen, stepped 60 times a second.

use std::f32::consts::{PI, TAU};

use bpe_core::dice::splitmix64;
use bpe_core::maths::Maths;

use crate::act::{Deed, Hit, act};
use crate::arrows::arrow_hits;
use crate::dress::{about_turn, dress};
use crate::grid::Grid;
use crate::luck::{For, luck};
use crate::push::{keep_on_the_field, pushes};
use crate::setup::facing_at_start;
use crate::think::think;
use crate::{Kind, LUNGE, STEPS_PER_SECOND, STRIKE_SHOWN, Setup, Side};

/// One step's length in seconds.
pub(crate) const DT: f32 = 1.0 / STEPS_PER_SECOND as f32;

/// However many blows land on a fighter at once, it is knocked at most this fast, in units a second (one blow
/// knocks at most 30, the first strike of a charge).
pub(crate) const KNOCK_MOST: f32 = 40.0;

/// A knock fades by this much each step: exp(-9 / 60), written out so no platform maths is needed.
pub(crate) const KNOCK_FADE: f32 = 0.8607;

/// The angle from `from` to `to` the short way round, -PI to PI.
pub(crate) fn ang_diff(from: f32, to: f32) -> f32 {
    ((to - from + PI) % TAU + TAU) % TAU - PI
}

/// `from` turned towards `to` by at most `most` radians, the short way round.
pub(crate) fn turn_towards(from: f32, to: f32, most: f32) -> f32 {
    from + ang_diff(from, to).clamp(-most, most)
}

/// `a` to `b` by `t` (0 is `a`, 1 is `b`).
pub(crate) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The step `secs` seconds after step `n`: the first step whose time is at least that late.
pub(crate) fn later(n: u32, secs: f32) -> u32 {
    n + (secs * STEPS_PER_SECOND as f32).ceil().max(0.0) as u32
}

/// How far apart two places are.
pub(crate) fn dist(a: (f32, f32), z: (f32, f32)) -> f32 {
    let (dx, dy) = (z.0 - a.0, z.1 - a.1);
    (dx * dx + dy * dy).sqrt()
}

/// One fighter. Fighters are never removed: a fighter that falls or leaves the field stays, not alive.
///
/// Each fighter acts on its own under its squad's intent: its own pace, reaction time (`wit`), legs, eyes, enemy
/// and timing. The public fields are what the editor draws; the rest is the battle's own.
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
    /// The step it was last hurt (by a strike or an arrow), for the drawing's flash.
    pub struck_at: Option<u32>,
    /// It stands at its place with no enemy of its own (the drawing sways it a little).
    pub at_rest: bool,
    /// Its own pace, 0.88 to 1.12 of its kind's speed.
    pub pace: f32,
    /// Where its sway starts, 0 to TAU: drawing only, never read by the battle.
    pub phase: f32,
    /// Its rank (0 is the front) and file (0 is the squad's left as it faces) in the block.
    pub(crate) rank: u32,
    pub(crate) file: u32,
    /// Its place in the squad's block, across and back from the squad's anchor.
    pub(crate) ox: f32,
    pub(crate) oy: f32,
    /// Its own legs' velocity, and the knock it is carried by (fading), in units a second.
    pub(crate) vx: f32,
    pub(crate) vy: f32,
    pub(crate) kvx: f32,
    pub(crate) kvy: f32,
    /// A rider's speed along its heading.
    pub(crate) ride: f32,
    /// Its reaction time, 0.08 to 0.48 s.
    pub(crate) wit: f32,
    /// Seconds until it can strike or shoot again.
    pub(crate) cool: f32,
    /// Seconds it is still staggered (it can't start a lunge).
    pub(crate) stun: f32,
    /// Seconds left of its lunge (0 when not lunging), whether the lunge's strike has been settled, and at whom.
    pub(crate) lunge_left: f32,
    pub(crate) struck: bool,
    pub(crate) lunge_at: Option<u32>,
    /// An archer drawing its bow: seconds left of the draw, and its mark.
    pub(crate) aim_left: f32,
    pub(crate) mark: Option<u32>,
    /// Its own enemy, and the nearest enemy within 60 it looks at.
    pub(crate) foe: Option<u32>,
    pub(crate) look: Option<u32>,
    /// The step it next chooses an enemy, and the step it next learns which way its squad faces.
    pub(crate) pick_at: u32,
    pub(crate) see_at: u32,
    /// The way its squad faced when it last looked.
    pub(crate) known_facing: f32,
    /// Seconds without an enemy of its own while its squad fights.
    pub(crate) idle: f32,
    /// The step it sets off for its place, once it has seen it must.
    pub(crate) start_at: Option<u32>,
    /// Its own small wander from its place, and the step it next wanders.
    pub(crate) wander: (f32, f32),
    pub(crate) wander_at: u32,
    /// A rider that has made the first strike of its charge.
    pub(crate) charged: bool,
}

impl Fighter {
    /// How far through its lunge it is, 0 to 1 (0 when it isn't lunging).
    pub fn lunge(&self) -> f32 {
        if self.lunge_left > 0.0 { (1.0 - self.lunge_left / LUNGE).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// An archer with its bow drawn, about to loose.
    pub fn drawing_bow(&self) -> bool {
        self.aim_left > 0.0
    }

    /// Holds its knock to at most [`KNOCK_MOST`].
    pub(crate) fn hold_knock(&mut self) {
        let k = (self.kvx * self.kvx + self.kvy * self.kvy).sqrt();
        if k > KNOCK_MOST {
            self.kvx *= KNOCK_MOST / k;
            self.kvy *= KNOCK_MOST / k;
        }
    }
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

/// One squad: where its block of places stands and faces (its anchor, which its fighters keep their places
/// around), where its living fighters are on average, and what it is doing.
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
    /// How tightly it keeps its ranks, 0 to 1 (the setup's `order`).
    pub order: f32,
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
    /// The depth its front rank is measured from (the setup's Deep, or its depth at its last about turn), and how
    /// many files it has.
    pub(crate) deep: u32,
    pub(crate) files: u32,
    /// From the census: the widest living place from the anchor, how far its living fighters' middle is from the
    /// middle of their places, and how far its fighters with an enemy stand behind their places on average.
    pub(crate) half_width: f32,
    pub(crate) lag: f32,
    pub(crate) held: f32,
    /// Whether its places moved this step, and how fast, in units a second.
    pub(crate) moving: bool,
    pub(crate) velocity: (f32, f32),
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

/// A strike that was settled: where it met the struck fighter's body, on which step, and whether it landed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub x: f32,
    pub y: f32,
    pub step: u32,
    pub landed: bool,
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
    /// The strikes settled in the last [`STRIKE_SHOWN`] steps, oldest first.
    pub(crate) strikes: Vec<Strike>,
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
    /// The battle at step 0: every squad facing its nearest enemy, every fighter at its place (plus its own small
    /// wander, for a squad that doesn't keep its ranks tightly) with full health, its own pace and reaction time.
    pub fn new(setup: &Setup) -> Battle {
        let setup = setup.mended();
        let field = setup.field;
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
                order: s.order,
                first: fighters.len() as u32,
                contact: 0,
                quiet: 0.0,
                stuck: 0.0,
                cornered: false,
                charging: None,
                run_angle: 0.0,
                deep: s.deep,
                files: s.wide,
                half_width: 0.0,
                lag: 0.0,
                held: 0.0,
                moving: false,
                velocity: (0.0, 0.0),
            };
            let amp = (1.0 - s.order) * k.spacing * 0.8;
            for rank in 0..s.deep {
                for file in 0..s.wide {
                    let i = fighters.len() as u32;
                    let draw = |what| luck(setup.luck, 0, i, what);
                    let ox = (file as f32 - (s.wide - 1) as f32 / 2.0) * k.spacing;
                    let oy = (rank as f32 - (s.deep - 1) as f32 / 2.0) * k.spacing;
                    let wander = ((draw(For::WanderX) - 0.5) * 2.0 * amp, (draw(For::WanderY) - 0.5) * 2.0 * amp);
                    let (px, py) = slot(&q, ox, oy);
                    fighters.push(Fighter {
                        x: (px + wander.0).clamp(k.body, field.0 - k.body),
                        y: (py + wander.1).clamp(k.body, field.1 - k.body),
                        facing,
                        side: s.side,
                        kind: s.kind,
                        squad: n as u32,
                        health: k.health,
                        alive: true,
                        struck_at: None,
                        at_rest: true,
                        pace: 0.88 + draw(For::Pace) * 0.24,
                        phase: draw(For::Phase) * TAU,
                        rank,
                        file,
                        ox,
                        oy,
                        vx: 0.0,
                        vy: 0.0,
                        kvx: 0.0,
                        kvy: 0.0,
                        ride: 0.0,
                        wit: 0.08 + draw(For::Wit) * 0.4,
                        cool: draw(For::StartWait) * 1.2,
                        stun: 0.0,
                        lunge_left: 0.0,
                        struck: true,
                        lunge_at: None,
                        aim_left: 0.0,
                        mark: None,
                        foe: None,
                        look: None,
                        pick_at: later(0, draw(For::FirstPick) * 0.5),
                        see_at: 0,
                        known_facing: facing,
                        idle: 0.0,
                        start_at: None,
                        wander,
                        wander_at: later(0, draw(For::FirstWanderAt) * 3.0),
                        charged: false,
                    });
                }
            }
            squads.push(q);
        }
        let mut b = Battle {
            setup,
            step: 0,
            fighters,
            squads,
            arrows: Vec::new(),
            fallen: Vec::new(),
            strikes: Vec::new(),
            outcome: None,
            both_sides: false,
            counts: [0; 2],
            living: Vec::new(),
            living_from: Vec::new(),
            grids: [Grid::new(field), Grid::new(field)],
        };
        b.census();
        b.both_sides = b.counts.iter().all(|&n| n > 0);
        b
    }

    /// One step of 1/60 s.
    ///
    /// Each stage reads the battle as the stage before left it and gathers its writes, which land after the whole
    /// stage, in fighter order: (a) the grids of the living, and how many fighters are on each enemy; (b) the
    /// census (each squad's living count, middle, width, lag and hold, kept from the end of the last step);
    /// (c) squads think, and turn about; (d) fighters act; (e) hits land (with their knocks and staggers),
    /// fighters fall and ranks close up; (f) bodies push apart and stay on the field; (g) arrows due this step land;
    /// (h) the census again, the outcome, and strikes older than a quarter second are let go.
    pub fn step(&mut self) {
        let n = self.step + 1;
        // (a)
        self.build_grids();
        let on = self.on_counts();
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
            if let Some(about) = t.about {
                about_turn(&mut self.fighters, &mut self.squads[q], about.deep, about.files);
            }
        }
        // (d)
        let deeds: Vec<Option<Deed>> =
            (0..self.fighters.len()).map(|i| self.fighters[i].alive.then(|| act(self, &on, i, n))).collect();
        for q in &mut self.squads {
            q.contact = 0;
        }
        let mut hits = Vec::new();
        for (i, deed) in deeds.into_iter().enumerate() {
            let Some(d) = deed else { continue };
            self.fighters[i] = d.me;
            if d.contact {
                self.squads[d.me.squad as usize].contact += 1;
            }
            if d.backfired {
                hits.push(Hit { on: i as u32, takes: 2, knock: (0.0, 0.0), stagger: 0.0 });
            }
            hits.extend(d.hit);
            self.arrows.extend(d.arrow);
            self.strikes.extend(d.strike);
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
        self.strikes.retain(|s| s.step + STRIKE_SHOWN > n);
        if self.outcome.is_none() && self.both_sides {
            self.outcome = match self.counts {
                [0, 0] => Some(Outcome::NobodyLeft),
                [0, _] => Some(Outcome::Won(Side::Red)),
                [_, 0] => Some(Outcome::Won(Side::Blue)),
                _ => None,
            };
        }
    }

    /// Hits land, in fighter order: each takes its health, adds its knock and its stagger, and marks the fighter
    /// struck; a fighter's knock is then held to [`KNOCK_MOST`]. Every fighter at 0 health or less falls, and each
    /// squad that lost someone closes up its ranks (when it keeps them, above 0.35, and isn't running).
    pub(crate) fn land(&mut self, hits: &[Hit], n: u32) {
        for h in hits {
            let f = &mut self.fighters[h.on as usize];
            f.health -= h.takes;
            f.kvx += h.knock.0;
            f.kvy += h.knock.1;
            f.stun = f.stun.max(h.stagger);
            f.struck_at = Some(n);
        }
        for h in hits {
            self.fighters[h.on as usize].hold_knock();
        }
        let mut lost = vec![false; self.squads.len()];
        for f in self.fighters.iter_mut().filter(|f| f.alive && f.health <= 0) {
            f.alive = false;
            lost[f.squad as usize] = true;
            self.fallen.push(Fallen { x: f.x, y: f.y, facing: f.facing, side: f.side, kind: f.kind, step: n });
        }
        for (q, lost) in lost.into_iter().enumerate() {
            let s = &self.squads[q];
            if lost && s.state != SquadState::Run && s.order > 0.35 {
                dress(&mut self.fighters, &mut self.squads[q]);
            }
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

    /// The strikes settled in the last quarter second ([`STRIKE_SHOWN`] steps), oldest first.
    pub fn strikes(&self) -> &[Strike] {
        &self.strikes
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
    pub(crate) fn build_grids(&mut self) {
        for side in Side::ALL {
            self.grids[side as usize].build(&self.fighters, |f| f.alive && f.side == side);
        }
    }

    /// How many living fighters have each fighter as their enemy, as the last step left them.
    fn on_counts(&self) -> Vec<u16> {
        let mut on = vec![0u16; self.fighters.len()];
        for f in self.fighters.iter().filter(|f| f.alive) {
            if let Some(j) = f.foe
                && self.fighters[j as usize].alive
            {
                on[j as usize] = on[j as usize].saturating_add(1);
            }
        }
        on
    }

    /// Counts each squad's living fighters, finds their middle, how wide the block is, how far the fighters lag
    /// behind their places and how far those that have an enemy are held back; lists them; and counts each side.
    pub(crate) fn census(&mut self) {
        self.living.clear();
        self.living_from.clear();
        self.counts = [0; 2];
        for q in &mut self.squads {
            self.living_from.push(self.living.len() as u32);
            let (sa, ca) = q.facing.det_sin_cos();
            let (mut n, mut sx, mut sy, mut ax, mut ay, mut wide) = (0u32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let (mut fighting, mut held) = (0u32, 0.0f32);
            for i in q.first..q.first + q.started {
                let f = &self.fighters[i as usize];
                if !f.alive {
                    continue;
                }
                n += 1;
                sx += f.x;
                sy += f.y;
                ax += f.ox;
                ay += f.oy;
                wide = wide.max(f.ox.abs());
                if f.foe.is_some() {
                    fighting += 1;
                    let (px, py) = (q.x - sa * f.ox - ca * f.oy, q.y + ca * f.ox - sa * f.oy);
                    held += (px - f.x) * ca + (py - f.y) * sa;
                }
                self.living.push(i);
            }
            q.alive = n;
            q.held = if fighting > 0 { held / fighting as f32 } else { 0.0 };
            if n > 0 {
                let n = n as f32;
                q.middle = (sx / n, sy / n);
                q.half_width = wide;
                let (ax, ay) = (ax / n, ay / n);
                q.lag = dist((q.x - sa * ax - ca * ay, q.y + ca * ax - sa * ay), q.middle);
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
        // Blue's front rank's places are nearer the enemy than its back rank's, 5.2 apart, 10 across.
        let places: Vec<(f32, f32)> = b.fighters()[..30].iter().map(|f| slot(&b.squads()[0], f.ox, f.oy)).collect();
        let ys: Vec<f32> = places.iter().map(|p| p.1).collect();
        let (front, back) = (ys.iter().cloned().fold(f32::MAX, f32::min), ys.iter().cloned().fold(f32::MIN, f32::max));
        assert!((back - front - 2.0 * 5.2).abs() < 1e-3);
        // The first ten fighters are the front rank, left to right.
        let (first, tenth) = (places[0], places[9]);
        assert!((tenth.0 - first.0 - 9.0 * 5.2).abs() < 1e-3 && (tenth.1 - front).abs() < 1e-3);
        // Each stands within its own small wander of its place: a tenth of a spacing loose, times 0.8, each way.
        for (f, p) in b.fighters()[..30].iter().zip(&places) {
            assert!((f.x - p.0).abs() <= 0.42 && (f.y - p.1).abs() <= 0.42, "{:?} {p:?}", (f.x, f.y));
        }
        assert!(b.fighters().iter().all(|f| f.alive && f.health == f.kind.values().health));
        assert!(b.fighters()[..30].iter().all(|f| f.squad == 0 && f.side == Side::Blue && f.kind == Kind::Spearmen));
        assert_eq!(b.squads()[0].state, SquadState::Ready);
        assert_eq!((b.squads()[0].started, b.squads()[0].alive), (30, 30));
        assert!(b.outcome().is_none() && b.arrows().is_empty() && b.fallen().is_empty());
    }

    #[test]
    fn with_no_enemy_blue_faces_up_and_red_down() {
        for (side, want) in [(Side::Blue, UP), (Side::Red, DOWN)] {
            let s =
                Setup { squads: vec![SquadSetup::new(side, Kind::Archers, 135.0, 240.0, 4, 2)], ..Default::default() };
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
