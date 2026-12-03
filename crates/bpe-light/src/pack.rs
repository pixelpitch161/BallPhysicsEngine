//! A scene and a frame turned into the card's tables: pieces, their outlines and pose keys, a search tree over the
//! pieces' bounds swept across the shutter, materials, lights and the colour tables. The structs here match
//! `trace/params.wgsl` field for field.

use crate::geom::{self, Pose64, V2};
use crate::optics::spectrum::{SpectrumTable, TABLE};
use crate::optics::{self, IndexCurve, cie};
use crate::scene::{Finish, Glass, LightKind, LightScene, Material, Metal, Piece, Seg, View, Wall};
use bytemuck::{Pod, Zeroable};
use glam::Vec2;

/// Where the colour tables start in [`Packed::tables`]: the CIE curves (times the luminance scale) every nanometre
/// from 380 to 780 as x, y, z.
pub const TABLE_CIE: usize = 0;
/// Silver's, aluminium's and gold's reflectance every nanometre.
pub const TABLE_SILVER: usize = 401 * 3;
pub const TABLE_ALUMINIUM: usize = TABLE_SILVER + 401;
pub const TABLE_GOLD: usize = TABLE_ALUMINIUM + 401;
/// The lights' inverse cumulative spectra, `TABLE` entries each, then each coloured piece's absorption every 4 nm
/// ([`ABSORB_ENTRIES`] entries).
pub const TABLE_SPECTRA: usize = TABLE_GOLD + 401;
/// Entries in a coloured glass's absorption table (380 to 780 nm every 4 nm).
pub const ABSORB_ENTRIES: usize = 101;

/// Material kinds on the card.
pub mod kind {
    pub const GLASS: u32 = 0;
    pub const GRADED: u32 = 1;
    pub const MIRROR: u32 = 2;
    pub const BLACK: u32 = 3;
    pub const WHITE: u32 = 4;
    pub const SMOKE: u32 = 5;
    pub const HALF: u32 = 6;
}

/// Light kinds on the card.
pub mod light_kind {
    pub const BEAM: u32 = 0;
    pub const LASER: u32 = 1;
    pub const LAMP: u32 = 2;
    pub const SPOT: u32 = 3;
    pub const STRIP: u32 = 4;
    pub const PANEL: u32 = 5;
}

/// The frame-wide numbers (`P` in the program). Every field 4 bytes; the size a multiple of 16.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GParams {
    pub width: u32,
    pub height: u32,
    pub view_x: f32,
    pub view_y: f32,
    /// Metres a pixel.
    pub pixel: f32,
    pub half_w: f32,
    pub half_h: f32,
    pub haze_vis: f32,
    pub haze_thin: f32,
    pub n_pieces: u32,
    pub n_lights: u32,
    pub n_nodes: u32,
    pub max_events: u32,
    pub scatter_budget: u32,
    pub colour_split: f32,
    /// Deposits are `value * k_scale` whole units.
    pub k_scale: f32,
    /// Walls: 0 open, 1 black, 2 white, 3 mirror; left, right, bottom, top.
    pub wall_kind: [u32; 4],
    pub wall_albedo: [f32; 4],
    pub wall_glow: [f32; 4],
    /// 0 strips, 1 lines, 2 probe.
    pub mode: u32,
    /// 0 blend pose keys, 1 nearest key.
    pub nearest: u32,
    pub samples: u32,
    pub slices: u32,
    pub paths_per_root: u32,
    pub scatter_samples: u32,
    pub pass_seed: u32,
    /// The first root of this batch.
    pub root_offset: u32,
    pub total_roots: u32,
    pub n_rays: u32,
    /// Where test rays start in the tables.
    pub ray_offset: u32,
    /// Records the fill pass adds to the picture (drawing only).
    pub n_records: u32,
    /// Records the tracing pass may write; past it the processor sends the batch again in halves.
    pub record_cap: u32,
    /// Handed-on tasks the tracing passes may write after the records' room; past it the processor sends the batch
    /// again in halves.
    pub spill_cap: u32,
    /// Roots in this batch (the last workgroup's spare threads do nothing).
    pub batch_roots: u32,
    /// Where the poses start in the tables (four numbers each: position, angle, scale).
    pub pose_base: u32,
    /// Speed-ups turned off, for the tests that compare with them (`OPT_*` in `trace/params.wgsl`).
    pub options: u32,
    pub _pad: [u32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GPiece {
    pub seg_first: u32,
    pub seg_count: u32,
    pub pose_first: u32,
    pub pose_count: u32,
    pub material: u32,
    pub closed: u32,
    pub acting: u32,
    pub see_through: u32,
    /// Frosted roughness (0 smooth).
    pub rough: f32,
    pub edge_catch: f32,
    pub _pad: [u32; 2],
}

/// A segment: kind 0 line `(p0, p1)`–`(p2, p3)`; kind 1 arc centre `(p0, p1)`, radius `p2`, start `p3`, sweep `p4`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GSeg {
    pub kind: u32,
    pub p: [f32; 5],
    pub _pad: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GPose {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub scale: f32,
}

/// A search tree node: bounds, then children (`left >= 0`) or a leaf (`left = -(piece + 1)`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GNode {
    pub lo: [f32; 2],
    pub hi: [f32; 2],
    pub left: i32,
    pub right: i32,
    pub _pad: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GMaterial {
    pub kind: u32,
    /// 0 Sellmeier, 1 Cauchy (`b[0] + b[1] / λ²`, λ in µm).
    pub index_kind: u32,
    /// The index at the d line (the colour split's middle).
    pub nd: f32,
    /// How strongly the material shows light passing, per metre.
    pub visibility: f32,
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub density: f32,
    pub albedo: f32,
    pub glow: f32,
    pub n0: f32,
    pub gx: f32,
    pub gy: f32,
    /// Where its tint absorption starts in the tables (0: clear).
    pub absorb: u32,
    /// Where its mirror reflectance starts in the tables.
    pub reflect: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GLight {
    /// [`light_kind`]. A strip's or panel's length is its `width`.
    pub kind: u32,
    pub width: f32,
    pub softness: f32,
    pub radius: f32,
    pub power: f32,
    pub pose_first: u32,
    pub pose_count: u32,
    pub spectrum: u32,
    pub discrete: u32,
    pub root_first: u32,
    pub roots: u32,
    /// Slices each sample of this light is cut into.
    pub slices: u32,
    /// A beam's rays (1: one solid beam).
    pub rays: u32,
    /// A spotlight's cone, radians either side.
    pub angle: f32,
    /// Fades with distance: the near distance in metres (0: no fade).
    pub fade: f32,
    /// 1: paths that start outside the room begin where they enter it.
    pub enter: u32,
}

/// Everything the card needs for one frame.
pub struct Packed {
    pub params: GParams,
    pub pieces: Vec<GPiece>,
    pub segs: Vec<GSeg>,
    pub poses: Vec<GPose>,
    pub nodes: Vec<GNode>,
    pub materials: Vec<GMaterial>,
    pub lights: Vec<GLight>,
    pub tables: Vec<f32>,
}

/// How a frame is split into roots: `samples` samples of every light, each cut into `slices` slices (0: each light
/// its own number from the picture's size, [`slices_for`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roots {
    pub samples: u32,
    pub slices: u32,
}

/// How wide a slice of a light's spread is, in pixels, when the picture's size picks the slices.
pub const SLICE_PX: f64 = 4.0;
/// The fewest and most slices a light's sample is cut into when the picture's size picks them.
pub const SLICES_FEWEST: u32 = 32;
pub const SLICES_MOST: u32 = 4096;

/// The slices a light's sample is cut into for a picture with `pixel` metres a pixel: about [`SLICE_PX`] pixels of
/// its spread each (a beam's or laser's width; a lamp's circle at half the table's diagonal), so one root's work stays
/// about the same at every picture size and a big picture keeps the whole card busy.
pub fn slices_for(light: &crate::scene::Light, table: Vec2, pixel: f64) -> u32 {
    let around = 0.5 * f64::from(table.length());
    let spread = match light.kind {
        LightKind::Beam { width, softness, .. } => f64::from(width + 2.0 * softness),
        LightKind::Laser { width } => f64::from(width),
        LightKind::Lamp { .. } | LightKind::Strip { .. } => std::f64::consts::TAU * around,
        LightKind::Spot { half_angle, softness, .. } => 2.0 * f64::from(half_angle + softness).max(0.0) * around,
        LightKind::Panel { .. } => std::f64::consts::PI * around,
    };
    let n = (spread / pixel.max(1e-12) / SLICE_PX).ceil();
    whole_rays(light, (n.clamp(f64::from(SLICES_FEWEST), f64::from(SLICES_MOST))) as u32)
}

/// `slices` made a whole number to each ray of a beam of rays (rounded up, or down past [`SLICES_MOST`]), so no slice
/// straddles a gap between rays.
fn whole_rays(light: &crate::scene::Light, slices: u32) -> u32 {
    let LightKind::Beam { rays, .. } = light.kind else { return slices };
    if rays <= 1 {
        return slices;
    }
    let up = slices.div_ceil(rays) * rays;
    if up <= SLICES_MOST { up } else { (slices / rays).max(1) * rays }
}

/// The slices of one light in this frame.
fn light_slices(light: &crate::scene::Light, scene: &LightScene, roots: Roots, pixel: f64) -> u32 {
    if roots.slices > 0 { whole_rays(light, roots.slices) } else { slices_for(light, scene.table.size, pixel) }
}

/// The colour tables (CIE, the metals) and each light's spectrum table appended.
fn tables(scene: &LightScene) -> (Vec<f32>, Vec<(u32, bool)>) {
    let scale = cie::luma_scale();
    let mut t = Vec::with_capacity(TABLE_SPECTRA + TABLE * scene.lights.len());
    for i in 0..=400 {
        let b = cie::xyz_bar(380.0 + f64::from(i));
        t.extend(b.map(|v| (v * scale) as f32));
    }
    for metal in [Metal::Silver, Metal::Aluminium, Metal::Gold] {
        for i in 0..=400 {
            t.push(optics::metal_reflectance(metal, 380.0 + f64::from(i)) as f32);
        }
    }
    let mut spectra = Vec::new();
    for light in &scene.lights {
        let table = SpectrumTable::new(&light.spectrum);
        spectra.push((t.len() as u32, table.discrete));
        t.extend_from_slice(&table.inv_cdf);
    }
    (t, spectra)
}

/// Where metal `metal`'s reflectance starts in the tables.
pub fn metal_table(metal: Metal) -> u32 {
    (match metal {
        Metal::Silver => TABLE_SILVER,
        Metal::Aluminium => TABLE_ALUMINIUM,
        Metal::Gold => TABLE_GOLD,
    }) as u32
}

/// A tint's absorption every 4 nm from 380, per metre.
pub fn absorb_table(tint: crate::scene::Tint) -> Vec<f32> {
    (0..ABSORB_ENTRIES)
        .map(|i| optics::tint_absorption(tint.filter, f64::from(tint.depth), 380.0 + 4.0 * i as f64) as f32)
        .collect()
}

fn material(piece: &Piece, tables: &mut Vec<f32>) -> GMaterial {
    let mut m = GMaterial { albedo: 1.0, reflect: TABLE_SILVER as u32, ..GMaterial::default() };
    let curve = |m: &mut GMaterial, c: IndexCurve| {
        match c {
            IndexCurve::Sellmeier { b, c } => {
                m.index_kind = 0;
                m.b = b.map(|v| v as f32);
                m.c = c.map(|v| v as f32);
            }
            IndexCurve::Cauchy { a, b } => {
                m.index_kind = 1;
                m.b = [a as f32, b as f32, 0.0, 0.0];
            }
        }
        m.nd = c.raw(optics::D_LINE) as f32;
    };
    match piece.material {
        Material::Glass { kind: k, glow_inside, tint } => {
            m.kind = kind::GLASS;
            m.visibility = glow_inside;
            curve(&mut m, optics::glass_curve(k));
            if let Some(tint) = tint.filter(|t| t.depth > 0.0) {
                m.absorb = tables.len() as u32;
                tables.extend(absorb_table(tint));
            }
        }
        Material::Graded { n0, gradient } => {
            m.kind = kind::GRADED;
            m.n0 = n0;
            m.gx = gradient.x;
            m.gy = gradient.y;
        }
        Material::Mirror(metal) => {
            m.kind = kind::MIRROR;
            m.reflect = metal_table(metal);
        }
        Material::HalfMirror { reflect } => {
            m.kind = kind::HALF;
            m.albedo = reflect.clamp(0.0, 1.0);
        }
        Material::Black => m.kind = kind::BLACK,
        Material::White { albedo, glow } => {
            m.kind = kind::WHITE;
            m.albedo = albedo;
            m.glow = glow;
        }
        Material::Smoke { density, visibility } => {
            m.kind = kind::SMOKE;
            m.density = density;
            m.visibility = visibility;
            curve(&mut m, optics::glass_curve(Glass::Air));
        }
    }
    m
}

fn seg(s: &Seg) -> GSeg {
    match *s {
        Seg::Line { a, b } => GSeg { kind: 0, p: [a.x, a.y, b.x, b.y, 0.0], _pad: [0; 2] },
        Seg::Arc { centre, radius, start, sweep } => {
            GSeg { kind: 1, p: [centre.x, centre.y, radius, start, sweep], _pad: [0; 2] }
        }
    }
}

/// A piece's bounds on the table over the whole shutter: its own bounds placed at every key, grown by the most a
/// straight blend between two keys can bow out from them (a turn of `Δa` over a radius `r` bows by about
/// `r (1 - cos(Δa/2))`).
pub fn swept_bounds(piece: &Piece) -> (V2, V2) {
    let (lo, hi) = geom::bounds(&piece.outline);
    let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
    let mut out_lo = [f64::INFINITY; 2];
    let mut out_hi = [f64::NEG_INFINITY; 2];
    let reach = corners.iter().map(|c| geom::len(*c)).fold(0.0, f64::max);
    let keys: Vec<Pose64> = piece.motion.keys.iter().map(|&k| k.into()).collect();
    let mut grow = 0.0f64;
    for (i, pose) in keys.iter().enumerate() {
        for c in corners {
            let p = pose.to_world(c);
            out_lo = [out_lo[0].min(p[0]), out_lo[1].min(p[1])];
            out_hi = [out_hi[0].max(p[0]), out_hi[1].max(p[1])];
        }
        if let Some(next) = keys.get(i + 1) {
            let turn = (next.angle - pose.angle).abs();
            let r = reach * pose.scale.max(next.scale);
            grow = grow.max(r * (1.0 - (turn * 0.5).cos()) + (next.scale - pose.scale).abs() * reach);
        }
    }
    // The box of the corners holds the outline at each key; a turned box's corners are on the outline's bounds' box,
    // so the blend's bow is the only extra.
    let g = grow + 1e-6;
    ([out_lo[0] - g, out_lo[1] - g], [out_hi[0] + g, out_hi[1] + g])
}

/// A tree over boxes: median split on the longer side of their centres. Returns the nodes, root first.
pub fn build_tree(boxes: &[(V2, V2)]) -> Vec<GNode> {
    let mut nodes = Vec::with_capacity(boxes.len() * 2);
    if boxes.is_empty() {
        return nodes;
    }
    let mut items: Vec<usize> = (0..boxes.len()).collect();
    build(boxes, &mut items, &mut nodes);
    nodes
}

fn build(boxes: &[(V2, V2)], items: &mut [usize], nodes: &mut Vec<GNode>) -> usize {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for &i in items.iter() {
        let (a, b) = boxes[i];
        lo = [lo[0].min(a[0]), lo[1].min(a[1])];
        hi = [hi[0].max(b[0]), hi[1].max(b[1])];
    }
    let at = nodes.len();
    nodes.push(GNode {
        lo: [lo[0] as f32, lo[1] as f32],
        hi: [hi[0] as f32, hi[1] as f32],
        left: 0,
        right: 0,
        _pad: [0; 2],
    });
    // Widen by a hair after rounding to single precision so a box never shrinks.
    let n = &mut nodes[at];
    n.lo = [next_down(n.lo[0]), next_down(n.lo[1])];
    n.hi = [next_up(n.hi[0]), next_up(n.hi[1])];
    if items.len() == 1 {
        nodes[at].left = -(items[0] as i32 + 1);
        nodes[at].right = -1;
        return at;
    }
    let centre = |i: usize| {
        let (a, b) = boxes[i];
        [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
    };
    let mut clo = [f64::INFINITY; 2];
    let mut chi = [f64::NEG_INFINITY; 2];
    for &i in items.iter() {
        let c = centre(i);
        clo = [clo[0].min(c[0]), clo[1].min(c[1])];
        chi = [chi[0].max(c[0]), chi[1].max(c[1])];
    }
    let axis = if chi[0] - clo[0] >= chi[1] - clo[1] { 0 } else { 1 };
    items.sort_by(|&a, &b| centre(a)[axis].total_cmp(&centre(b)[axis]).then(a.cmp(&b)));
    let mid = items.len() / 2;
    let (l, r) = items.split_at_mut(mid);
    let left = build(boxes, l, nodes);
    let right = build(boxes, r, nodes);
    nodes[at].left = left as i32;
    nodes[at].right = right as i32;
    at
}

fn next_up(v: f32) -> f32 {
    v + v.abs() * 2e-7 + 1e-7
}
fn next_down(v: f32) -> f32 {
    v - v.abs() * 2e-7 - 1e-7
}

/// The weight a light's path can have at most (its share density, see `reference::emit`).
fn most_weight(kind: LightKind) -> f64 {
    match kind {
        LightKind::Beam { width, softness, rays, .. } if rays > 1 => {
            let cells = 2.0 * f64::from(rays) - 1.0;
            let e = (f64::from(softness) * cells / f64::from(width).max(1e-12)).clamp(0.0, 0.5);
            1.0 / (1.0 - e)
        }
        LightKind::Beam { width, softness, .. } => {
            f64::from(width + 2.0 * softness) / f64::from(width + softness).max(1e-9)
        }
        LightKind::Spot { half_angle, softness, .. } => {
            f64::from(2.0 * (half_angle + softness)) / f64::from(2.0 * half_angle + softness).max(1e-9)
        }
        LightKind::Laser { .. } | LightKind::Lamp { .. } | LightKind::Strip { .. } | LightKind::Panel { .. } => 1.0,
    }
}

/// The scale of the whole-number sums: the most one root can add to one pixel in a single deposit stays under 2^30.
pub fn k_scale(scene: &LightScene, roots: Roots, view: View, height: u32) -> f32 {
    let pixel = f64::from(view.height) / f64::from(height.max(1));
    let area = pixel * pixel;
    let cie_most = 2.6 * cie::luma_scale() / 2.3; // the largest x̄, ȳ, z̄ times the luminance scale, with room
    let mut vis: f64 = f64::from(scene.table.haze.visibility);
    let mut glow: f64 = 1.0;
    for p in &scene.pieces {
        match p.material {
            Material::Glass { glow_inside, .. } => vis = vis.max(f64::from(glow_inside)),
            Material::Smoke { visibility, .. } => vis = vis.max(f64::from(visibility)),
            Material::White { glow: g, .. } => glow = glow.max(f64::from(g)),
            _ => {}
        }
        glow = glow.max(f64::from(p.edge_catch));
    }
    for w in scene.table.walls {
        if let Wall::White { glow: g, .. } = w {
            glow = glow.max(f64::from(g));
        }
    }
    let per_pixel = (vis * 1.5 * pixel).max(glow);
    let mut most = 0.0f64;
    for light in &scene.lights {
        let slices = light_slices(light, scene, roots, pixel);
        let root = f64::from(light.power.max(0.0)) / f64::from(roots.samples.max(1)) / f64::from(slices);
        most = most.max(root * most_weight(light.kind));
    }
    if most <= 0.0 {
        return 1.0;
    }
    let bound = most * cie_most * per_pixel / area;
    (f64::from(1u32 << 30) / bound) as f32
}

/// The frame's card tables. `mode`: 0 strips, 1 lines, 2 probe.
pub fn pack(scene: &LightScene, view: View, width: u32, height: u32, roots: Roots) -> Packed {
    let (mut tables, spectra) = tables(scene);
    let mut pieces = Vec::new();
    let mut segs = Vec::new();
    let mut poses = Vec::new();
    let mut materials = Vec::new();
    for (i, piece) in scene.pieces.iter().enumerate() {
        let seg_first = segs.len() as u32;
        segs.extend(piece.outline.segs.iter().map(seg));
        let pose_first = poses.len() as u32;
        let keys =
            if piece.motion.keys.is_empty() { vec![crate::scene::Pose::IDENTITY] } else { piece.motion.keys.clone() };
        poses.extend(keys.iter().map(|k| GPose { x: k.pos.x, y: k.pos.y, angle: k.angle, scale: k.scale }));
        materials.push(material(piece, &mut tables));
        let acting = !piece.outline.closed
            || matches!(
                piece.material,
                Material::Mirror(_) | Material::HalfMirror { .. } | Material::Black | Material::White { .. }
            );
        pieces.push(GPiece {
            seg_first,
            seg_count: piece.outline.segs.len() as u32,
            pose_first,
            pose_count: keys.len() as u32,
            material: i as u32,
            closed: u32::from(piece.outline.closed),
            acting: u32::from(acting),
            see_through: u32::from(piece.see_through()),
            rough: match piece.finish {
                Finish::Smooth => 0.0,
                Finish::Frosted { roughness } => roughness.max(1e-4),
            },
            edge_catch: piece.edge_catch.clamp(0.0, 1.0),
            _pad: [0; 2],
        });
    }
    let boxes: Vec<(V2, V2)> = scene.pieces.iter().map(swept_bounds).collect();
    let nodes = build_tree(&boxes);
    let mut lights = Vec::new();
    let mut root_first = 0;
    for (light, (spectrum, discrete)) in scene.lights.iter().zip(spectra) {
        let pose_first = poses.len() as u32;
        let keys =
            if light.motion.keys.is_empty() { vec![crate::scene::Pose::IDENTITY] } else { light.motion.keys.clone() };
        poses.extend(keys.iter().map(|k| GPose { x: k.pos.x, y: k.pos.y, angle: k.angle, scale: k.scale }));
        use light_kind as lk;
        let (mut rays, mut angle, mut enter_room) = (1, 0.0, 0);
        let (kind, width, softness, radius) = match light.kind {
            LightKind::Beam { width, softness, rays: n, enter } => {
                rays = n.max(1);
                enter_room = u32::from(enter);
                (lk::BEAM, width, softness, 0.0)
            }
            LightKind::Laser { width } => (lk::LASER, width, 0.0, 0.0),
            LightKind::Lamp { radius } => (lk::LAMP, 0.0, 0.0, radius),
            LightKind::Spot { radius, half_angle, softness } => {
                angle = half_angle.clamp(0.0, std::f32::consts::PI);
                (lk::SPOT, 0.0, softness.max(0.0), radius)
            }
            LightKind::Strip { length } => (lk::STRIP, length, 0.0, 0.0),
            LightKind::Panel { length } => (lk::PANEL, length, 0.0, 0.0),
        };
        let fade = if matches!(light.kind, LightKind::Lamp { .. } | LightKind::Spot { .. }) {
            light.fade.max(0.0)
        } else {
            0.0
        };
        let slices = light_slices(light, scene, roots, f64::from(view.height) / f64::from(height.max(1)));
        let n = if light.power > 0.0 { roots.samples * slices } else { 0 };
        lights.push(GLight {
            kind,
            width,
            softness,
            radius,
            power: light.power.max(0.0),
            pose_first,
            pose_count: keys.len() as u32,
            spectrum,
            discrete: u32::from(discrete),
            root_first,
            roots: n,
            slices,
            rays,
            angle,
            fade,
            enter: enter_room,
        });
        root_first += n;
    }
    let walls = scene.table.walls;
    let wall_kind = walls.map(|w| match w {
        Wall::Open => 0,
        Wall::Black => 1,
        Wall::White { .. } => 2,
        Wall::Mirror => 3,
    });
    let wall_albedo = walls.map(|w| if let Wall::White { albedo, .. } = w { albedo } else { 0.0 });
    let wall_glow = walls.map(|w| if let Wall::White { glow, .. } = w { glow } else { 0.0 });
    let params = GParams {
        width,
        height,
        view_x: view.centre.x,
        view_y: view.centre.y,
        pixel: view.height / height.max(1) as f32,
        half_w: scene.table.size.x / 2.0,
        half_h: scene.table.size.y / 2.0,
        haze_vis: scene.table.haze.visibility,
        haze_thin: scene.table.haze.thinning,
        n_pieces: pieces.len() as u32,
        n_lights: lights.len() as u32,
        n_nodes: nodes.len() as u32,
        max_events: scene.engine.max_events.min(crate::scene::MOST_EVENTS),
        scatter_budget: scene.engine.scatter_bounces.min(crate::scene::MOST_SCATTER_BOUNCES),
        colour_split: scene.engine.colour_split,
        k_scale: k_scale(scene, roots, view, height),
        wall_kind,
        wall_albedo,
        wall_glow,
        samples: roots.samples,
        slices: roots.slices,
        total_roots: root_first,
        pose_base: tables.len() as u32,
        ..GParams::default()
    };
    // The poses go at the end of the tables: the card has room for eight storage buffers in one program.
    tables.extend(poses.iter().flat_map(|p| [p.x, p.y, p.angle, p.scale]));
    Packed { params, pieces, segs, poses, nodes, materials, lights, tables }
}

#[cfg(all(test, feature = "test-scenes"))]
mod tests {
    use super::*;
    use crate::path::pcg;
    use crate::scenes;

    /// The card's walk, on the processor: every piece whose box the ray's line crosses before `t_max`.
    fn walk(nodes: &[GNode], o: V2, d: V2, t_max: f64) -> Vec<usize> {
        let mut out = Vec::new();
        if nodes.is_empty() {
            return out;
        }
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = nodes[n];
            let (mut t0, mut t1) = (0.0f64, t_max);
            for a in 0..2 {
                let inv = 1.0 / d[a];
                let (mut ta, mut tb) = ((f64::from(node.lo[a]) - o[a]) * inv, (f64::from(node.hi[a]) - o[a]) * inv);
                if ta > tb {
                    std::mem::swap(&mut ta, &mut tb);
                }
                t0 = t0.max(ta);
                t1 = t1.min(tb);
            }
            if t0 > t1 {
                continue;
            }
            if node.left < 0 {
                out.push((-node.left - 1) as usize);
            } else {
                stack.push(node.left as usize);
                stack.push(node.right as usize);
            }
        }
        out
    }

    #[test]
    fn bvh_finds_every_piece_a_ray_could_hit() {
        let scene = scenes::mirror_room(200);
        let boxes: Vec<(V2, V2)> = scene.pieces.iter().map(swept_bounds).collect();
        let nodes = build_tree(&boxes);
        assert_eq!(nodes.len(), 2 * 200 - 1);
        for i in 0..2000u32 {
            let r = |k: u32| f64::from(pcg(i * 5 + k) >> 8) / 16_777_216.0;
            let o = [(r(1) - 0.5) * 0.5, (r(2) - 0.5) * 0.9];
            let a = r(3) * std::f64::consts::TAU;
            let d = [a.cos(), a.sin()];
            let found = walk(&nodes, o, d, f64::INFINITY);
            for (p, piece) in scene.pieces.iter().enumerate() {
                let pose = geom::pose_at(&piece.motion, 0.0, false);
                let mut hits = Vec::new();
                for s in &piece.outline.segs {
                    geom::hit_seg(s, pose.to_local(o), pose.dir_to_local(d), 0.0, &mut hits);
                }
                if !hits.is_empty() {
                    assert!(found.contains(&p), "ray {i} hits piece {p} but the tree skipped it");
                }
            }
        }
    }

    #[test]
    fn swept_bounds_cover_every_moment() {
        let scene = scenes::lighthouse(0.0, 0.02);
        for piece in &scene.pieces {
            let (lo, hi) = swept_bounds(piece);
            for m in 0..=50 {
                let pose = geom::pose_at(&piece.motion, f64::from(m) / 50.0, false);
                for seg in &piece.outline.segs {
                    if let Seg::Line { a, .. } = seg {
                        let p = pose.to_world([f64::from(a.x), f64::from(a.y)]);
                        assert!(p[0] >= lo[0] && p[0] <= hi[0] && p[1] >= lo[1] && p[1] <= hi[1], "{p:?} outside");
                    }
                }
            }
        }
    }

    #[test]
    fn k_scale_keeps_one_root_under_2_pow_30() {
        for (name, scene) in scenes::all() {
            let roots = Roots { samples: 16, slices: 32 };
            let view = scene.whole_table();
            let k = f64::from(k_scale(&scene, roots, view, 1920));
            assert!(k.is_finite() && k > 0.0, "{name}");
            // The biggest single deposit: a root's whole light (its share of the light's slices), as a point, at the
            // brightest colour.
            let pixel = f64::from(view.height) / 1920.0;
            for light in &scene.lights {
                let slices = f64::from(light_slices(light, &scene, roots, pixel));
                let root = f64::from(light.power) / 16.0 / slices * most_weight(light.kind);
                let point = root * 2.6 * cie::luma_scale() / 2.3 / (pixel * pixel);
                assert!(point * k <= f64::from(1u32 << 30) * 1.0001, "{name}: {}", point * k);
            }
        }
    }

    #[test]
    fn tables_are_plain_old_data() {
        assert_eq!(std::mem::size_of::<GParams>() % 16, 0);
        assert_eq!(std::mem::size_of::<GPiece>(), 48);
        assert_eq!(std::mem::size_of::<GSeg>(), 32);
        assert_eq!(std::mem::size_of::<GPose>(), 16);
        assert_eq!(std::mem::size_of::<GNode>(), 32);
        assert_eq!(std::mem::size_of::<GMaterial>(), 80);
        assert_eq!(std::mem::size_of::<GLight>(), 64);
    }
}
