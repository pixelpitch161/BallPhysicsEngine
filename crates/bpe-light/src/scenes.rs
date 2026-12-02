//! The test scenes (spec "Parts", item 1): every one a 9:16 table 1 m tall unless it says otherwise.

use crate::path::pcg;
use crate::scene::*;
use glam::Vec2;
use std::f32::consts::{PI, TAU};

/// The table's size: 9:16, 1 m tall.
pub const TABLE: Vec2 = Vec2::new(0.5625, 1.0);

fn dark_table() -> LightScene {
    LightScene::new(Table::new(TABLE, Wall::Black))
}

/// An equilateral prism of circumradius `r`, a corner pointing along `up` radians.
pub fn prism_outline(r: f32, up: f32) -> Outline {
    Outline::regular(3, r, up)
}

/// A white beam through a 60° crown-glass prism (corner up), 20° up into its left face.
pub fn prism() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(prism_outline(0.08, PI / 2.0), Glass::Crown, Pose::at(0.0, 0.0)));
    s.lights.push(Light::beam(Vec2::new(-0.25, -0.1), 20f32.to_radians(), 0.02, 1.0));
    s.table.walls[1] = Wall::White { albedo: 0.0, glow: 1.0 };
    s
}

/// A wide beam brought to a focus by a crown-glass lens.
pub fn lens_focus() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::biconvex(0.15, 0.03), Glass::Crown, Pose::at(-0.1, 0.0)));
    s.lights.push(Light::beam(Vec2::new(-0.27, 0.0), 0.0, 0.12, 1.0));
    s
}

/// A crown-glass ball in air.
pub fn ball_in_air() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::circle(0.05), Glass::Crown, Pose::at(0.0, 0.0)));
    s.lights.push(Light::beam(Vec2::new(-0.27, 0.0), 0.0, 0.08, 1.0));
    s
}

/// The same ball under water: listed above a tank of water, so it holds its own place inside the tank.
pub fn ball_in_water() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::circle(0.05), Glass::Crown, Pose::at(0.0, 0.0)));
    s.pieces.push(Piece::glass(Outline::rect(0.52, 0.6), Glass::Water, Pose::at(0.0, 0.0)));
    s.lights.push(Light::beam(Vec2::new(-0.27, 0.0), 0.0, 0.08, 1.0));
    s
}

/// An air bubble inside a block of crown glass.
pub fn bubble_in_block() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::circle(0.03), Glass::Air, Pose::at(0.0, 0.0)));
    s.pieces.push(Piece::glass(Outline::rect(0.3, 0.3), Glass::Crown, Pose::at(0.0, 0.0)));
    s.lights.push(Light::beam(Vec2::new(-0.27, 0.0), 0.0, 0.1, 1.0));
    s
}

/// Two blocks of the same crown glass touching along x = 0, and a beam crossing the join slantwise.
pub fn touching_blocks() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::rect(0.1, 0.3), Glass::Crown, Pose::at(-0.05, 0.0)));
    s.pieces.push(Piece::glass(Outline::rect(0.1, 0.3), Glass::Crown, Pose::at(0.05, 0.0)));
    s.lights.push(Light::beam(Vec2::new(-0.27, -0.12), 30f32.to_radians(), 0.03, 1.0));
    s
}

/// A ball resting against the inside of a tank's right wall.
pub fn ball_on_tank_wall() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::circle(0.04), Glass::Crown, Pose::at(0.16, 0.0)));
    s.pieces.push(Piece::glass(Outline::rect(0.4, 0.6), Glass::Water, Pose::at(0.0, 0.0)));
    s.lights.push(Light::beam(Vec2::new(-0.27, 0.0), 0.0, 0.1, 1.0));
    s
}

/// A glass block half under the surface of a tank of water.
pub fn half_out_of_water() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::rect(0.12, 0.12), Glass::Crown, Pose::at(0.0, 0.0)));
    s.pieces.push(Piece::glass(Outline::rect(0.5, 0.45), Glass::Water, Pose::at(0.0, -0.225)));
    s.lights.push(Light::beam(Vec2::new(-0.2, 0.3), -50f32.to_radians(), 0.1, 1.0));
    s
}

/// A lamp under water in the middle of a tank.
pub fn lamp_in_tank() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::rect(0.3, 0.3), Glass::Water, Pose::at(0.0, 0.0)));
    s.lights.push(Light::lamp(Vec2::ZERO, 0.0, 1.0));
    s
}

/// The keys of a wheel turned `start` turns at the shutter's opening and `shutter` more turns by its closing.
fn wheel_keys(start: f32, shutter: f32, place: impl Fn(f32) -> Pose) -> Motion {
    if shutter == 0.0 {
        return Motion::still(place(start * TAU));
    }
    let n = 8;
    Motion { keys: (0..n).map(|k| place((start + shutter * k as f32 / (n - 1) as f32) * TAU)).collect() }
}

/// The Lighthouse: a small white lamp in the middle of a ring of six flint prisms, the ring turned `start` turns and
/// turning `shutter` turns more while the shutter is open.
pub fn lighthouse(start: f32, shutter: f32) -> LightScene {
    let mut s = dark_table();
    let ring = 0.16;
    for i in 0..6 {
        let slot = i as f32 / 6.0 * TAU;
        let place = move |turn: f32| {
            let a = slot + turn;
            // A flat face towards the lamp: corner pointing straight out.
            Pose { pos: Vec2::new(ring * a.cos(), ring * a.sin()), angle: a, scale: 1.0 }
        };
        let mut piece = Piece::glass(prism_outline(0.05, 0.0), Glass::Flint, Pose::IDENTITY);
        piece.motion = wheel_keys(start, shutter, place);
        s.pieces.push(piece);
    }
    s.lights.push(Light::lamp(Vec2::ZERO, 0.004, 1.0));
    s
}

/// A room with mirror walls, `n` small silver mirrors scattered in it, and a red laser.
pub fn mirror_room(n: usize) -> LightScene {
    let mut s = LightScene::new(Table::new(TABLE, Wall::Mirror));
    for i in 0..n {
        let r = |k: u32| f32::from(u16::try_from(pcg(i as u32 * 7 + k) >> 16).unwrap_or(0)) / 65_535.0;
        let pos = Vec2::new((r(1) - 0.5) * 0.5, (r(2) - 0.5) * 0.9);
        let angle = r(3) * PI;
        s.pieces.push(Piece::new(
            Outline::line(Vec2::new(-0.015, 0.0), Vec2::new(0.015, 0.0)),
            Material::Mirror(Metal::Silver),
            Pose::at(pos.x, pos.y).turned(angle),
        ));
    }
    s.lights.push(Light::laser(Vec2::new(-0.27, 0.013), 0.37, 638.0, 1.0));
    s.engine.max_events = 64;
    s
}

/// The hard cases: a white beam through a frosted slab, then a smoke patch, landing on a white wall.
pub fn frosted_smoke_wall() -> LightScene {
    let mut s = dark_table();
    let mut slab = Piece::glass(Outline::rect(0.03, 0.2), Glass::Crown, Pose::at(-0.15, 0.2));
    slab.finish = Finish::Frosted { roughness: 0.4 };
    s.pieces.push(slab);
    s.pieces.push(Piece::new(
        Outline::circle(0.08),
        Material::Smoke { density: 8.0, visibility: 3.0 },
        Pose::at(0.05, -0.15),
    ));
    s.lights.push(Light::beam(Vec2::new(-0.27, 0.2), 0.0, 0.05, 1.0));
    s.lights.push(Light::beam(Vec2::new(-0.27, -0.15), 0.0, 0.04, 1.0));
    s.table.walls[1] = Wall::White { albedo: 0.8, glow: 1.0 };
    s
}

/// Red, green and blue lasers, and a white beam split into a rainbow by a flint prism.
pub fn rgb_lasers() -> LightScene {
    let mut s = dark_table();
    for (i, nm) in [638.0, 532.0, 450.0].into_iter().enumerate() {
        s.lights.push(Light::laser(Vec2::new(-0.27, 0.35 - 0.06 * i as f32), -0.05 * i as f32, nm, 0.3));
    }
    s.pieces.push(Piece::glass(prism_outline(0.09, PI / 2.0), Glass::Flint, Pose::at(0.0, -0.2)));
    s.lights.push(Light::beam(Vec2::new(-0.27, -0.32), 25f32.to_radians(), 0.015, 1.0));
    s
}

/// A laser bending into an arc through the graded test medium (index rising upwards).
pub fn graded_arc() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::new(
        Outline::rect(0.4, 0.5),
        Material::Graded { n0: 1.4, gradient: Vec2::new(0.0, 0.6) },
        Pose::at(0.0, 0.0),
    ));
    s.lights.push(Light::laser(Vec2::new(-0.27, -0.1), 0.0, 550.0, 1.0));
    s
}

/// A dim lamp in thin haze: a smooth glow for spotting banding.
pub fn dim_glow() -> LightScene {
    let mut s = dark_table();
    s.lights.push(Light::lamp(Vec2::new(0.0, -0.2), 0.01, 0.05));
    s
}

/// A wide green laser beam brought to a point by a lens: the brightest place a picture can have.
pub fn laser_focus() -> LightScene {
    let mut s = dark_table();
    s.pieces.push(Piece::glass(Outline::biconvex(0.15, 0.03), Glass::Crown, Pose::at(-0.1, 0.0)));
    s.lights.push(Light {
        kind: LightKind::Beam { width: 0.1, softness: 0.005 },
        spectrum: Spectrum::Lines(vec![532.0]),
        power: 1.0,
        motion: Motion::still(Pose::at(-0.27, 0.0)),
    });
    s
}

/// Every test scene by name (the still Lighthouse at no turn).
pub fn all() -> Vec<(&'static str, LightScene)> {
    vec![
        ("prism", prism()),
        ("lens_focus", lens_focus()),
        ("ball_in_air", ball_in_air()),
        ("ball_in_water", ball_in_water()),
        ("bubble_in_block", bubble_in_block()),
        ("touching_blocks", touching_blocks()),
        ("ball_on_tank_wall", ball_on_tank_wall()),
        ("half_out_of_water", half_out_of_water()),
        ("lamp_in_tank", lamp_in_tank()),
        ("lighthouse", lighthouse(0.0, 0.0)),
        ("lighthouse_moving", lighthouse(0.0, 0.01)),
        ("mirror_room", mirror_room(20)),
        ("frosted_smoke_wall", frosted_smoke_wall()),
        ("rgb_lasers", rgb_lasers()),
        ("graded_arc", graded_arc()),
        ("dim_glow", dim_glow()),
        ("laser_focus", laser_focus()),
    ]
}
