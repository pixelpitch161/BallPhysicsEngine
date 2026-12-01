// ---- deep water and trapped air in tiles (part 9a) ---------------------------------------------
//
// The deep part's cells (deep.wgsl) and trapped air's (air.wgsl) are kept only in tiles of 32 x 32
// of the layout's cells where drops are (`tiles.rs`): each live tile has a slot, and a slot holds its
// tile's cells in every per-cell buffer (cell (x, y) of tile t at `slot * 1024 + (y % 32) * 32 +
// x % 32`) and its share of the pressure's ladder (levels 0 to 5, `SLOT_CELLS` cells, after the coarse
// levels' own grids, which cover the whole course). A cell in no live tile reads as what the whole
// grid held there: no drops (its sums 0), no pressure (`cellp` 0, not solved), full before the depth is
// worked out and no depth share after, its column as far as the reach looks, its solids worked out
// on the spot. Every cell pass runs over the live tiles' cells (`here_of`).

const TILE: u32 = 32u;
const TILE_CELLS: u32 = 1024u;
const SLOT_CELLS: u32 = 1365u;
// The pressure's levels from here up are one grid over the course.
const FIRST_DENSE: u32 = 6u;
const NONE: u32 = 0xffffffffu;

struct TileTable {
    // Each tile's slot (16 bits; 0xffff: not live), eight to a vec4.
    slots: array<vec4<u32>, 2048>,
};

struct TileList {
    // Tiles across, tiles down, live tiles, the slots there is room for.
    head: vec4<u32>,
    // Where the slots start among the pressure's cells (after the coarse levels'), 0, 0, 0.
    more: vec4<u32>,
    // The live tiles in tile order, 16 bits each (bit 15: made this frame), eight to a vec4.
    list: array<vec4<u32>, 2048>,
    // Each row of tiles' first live tile in the list (16 bits), then the live tiles.
    rows: array<vec4<u32>, 128>,
};

@group(0) @binding(35) var<uniform> tile_table: TileTable;
@group(0) @binding(36) var<uniform> tile_list: TileList;

// The 16 bits `i` of a vec4's eight.
fn half_at(v: vec4<u32>, i: u32) -> u32 {
    return (v[(i >> 1u) & 3u] >> ((i & 1u) * 16u)) & 0xffffu;
}

fn tiles_live() -> u32 {
    return tile_list.head.z;
}

// Tile `t`'s slot, or NONE.
fn slot_of_tile(t: u32) -> u32 {
    let s = half_at(tile_table.slots[t >> 3u], t);
    return select(s, NONE, s == 0xffffu);
}

// Live tile `i`'s tile number, and whether it was made this frame.
fn entry_tile(i: u32) -> u32 {
    return half_at(tile_list.list[i >> 3u], i) & 0x7fffu;
}

fn entry_fresh(i: u32) -> bool {
    return (half_at(tile_list.list[i >> 3u], i) & 0x8000u) != 0u;
}

// The first live tile of row `ty` of tiles (and the live tiles after the last row).
fn row_first(ty: u32) -> u32 {
    return half_at(tile_list.rows[ty >> 3u], ty);
}

// The slot of the tile holding cell (x, y) of tiled level `level` (0 to 5), or NONE.
fn level_slot(level: u32, x: u32, y: u32) -> u32 {
    let sh = 5u - level;
    return slot_of_tile((y >> sh) * tile_list.head.x + (x >> sh));
}

// Where node (x, y)'s cell sits in the per-cell buffers (`sums` by `SUMS`), or NONE off the grid or
// in no live tile.
fn cell_at(x: i32, y: i32) -> u32 {
    if x < 0 || y < 0 || x >= i32(fr.grid.x) || y >= i32(fr.grid.y) {
        return NONE;
    }
    let s = level_slot(0u, u32(x), u32(y));
    if s == NONE {
        return NONE;
    }
    return s * TILE_CELLS + (u32(y) & 31u) * TILE + (u32(x) & 31u);
}

// Where cell (x, y) of pressure level `level` sits in `cellp` and `coef`, or NONE (off the level, or
// in no live tile). (`fr.lv[level]`: where the level starts, within a slot on a tiled level and
// among the coarse levels' grids on the others; its columns and rows.)
fn level_at(level: u32, x: i32, y: i32) -> u32 {
    let lv = fr.lv[level];
    if x < 0 || y < 0 || u32(x) >= lv.y || u32(y) >= lv.z {
        return NONE;
    }
    if level >= FIRST_DENSE {
        return lv.x + u32(y) * lv.y + u32(x);
    }
    let s = level_slot(level, u32(x), u32(y));
    if s == NONE {
        return NONE;
    }
    let side = TILE >> level;
    return tile_list.more.x + s * SLOT_CELLS + lv.x + (u32(y) & (side - 1u)) * side + (u32(x) & (side - 1u));
}

// A cell a pass's thread works on.
struct Here {
    ok: bool,
    x: i32,
    y: i32,
    // Where it sits in the per-cell buffers (level 0 only) and in `cellp` and `coef`.
    at: u32,
    p: u32,
    // Its tile's place among the live tiles (tiled levels).
    entry: u32,
};

// Thread `g` of a pass over level `level`'s cells: on a tiled level cell `g % n` of live tile `g / n`
// (`n` the tile's cells there, row by row), on a coarse level cell `g` of its grid. Not `ok` past
// them, and on a tile's part past the course's edge.
fn here_of(g: u32, level: u32) -> Here {
    var h: Here;
    h.ok = false;
    let lv = fr.lv[level];
    if level >= FIRST_DENSE {
        if g >= lv.y * lv.z {
            return h;
        }
        h.x = i32(g % lv.y);
        h.y = i32(g / lv.y);
        h.at = NONE;
        h.p = lv.x + g;
        h.entry = 0u;
        h.ok = true;
        return h;
    }
    let side = TILE >> level;
    let n = side * side;
    let i = g / n;
    if i >= tiles_live() {
        return h;
    }
    let t = entry_tile(i);
    let s = slot_of_tile(t);
    let c = g % n;
    let x = (t % tile_list.head.x) * side + c % side;
    let y = (t / tile_list.head.x) * side + c / side;
    if x >= lv.y || y >= lv.z || s == NONE {
        return h;
    }
    h.x = i32(x);
    h.y = i32(y);
    h.at = select(NONE, s * TILE_CELLS + c, level == 0u);
    h.p = tile_list.more.x + s * SLOT_CELLS + lv.x + c;
    h.entry = i;
    h.ok = true;
    return h;
}

// ---- what a cell holds, a live one or not -------------------------------------------------------

// Word `w` of the sums at `k` (`cell_at`'s), 0 in no live tile.
fn sum_word(k: u32, w: u32) -> i32 {
    if k == NONE {
        return 0;
    }
    return atomicLoad(&sums[SUMS * k + w]);
}

// Node (x, y)'s solids by cell (on the grid): its own, or worked out on the spot.
fn wallc_of(x: i32, y: i32) -> vec4<f32> {
    let k = cell_at(x, y);
    if k == NONE {
        return walls_of(x, y);
    }
    return wallc[k];
}

// Cell (x, y)'s `dfa` as the column and across passes read it (on the grid): 1 (full: the depth is
// not measured from it) in no live tile, but on the course's last column and row of nodes, which are
// full only when its edges are shut.
fn full_flag(x: i32, y: i32) -> f32 {
    let k = cell_at(x, y);
    if k != NONE {
        return dfa[k];
    }
    if x >= i32(fr.grid.x) - 1 || y >= i32(fr.grid.y) - 1 {
        return select(0.0, 1.0, edges_shut());
    }
    return 1.0;
}

// After the across pass: cell (x, y)'s depth share (0 in no live tile).
fn depth_share_at(x: i32, y: i32) -> f32 {
    let k = cell_at(x, y);
    if k == NONE {
        return 0.0;
    }
    return dfa[k];
}

// How far down or up its column the nearest cell that is not full is (as far as the reach looks,
// and one more, in no live tile).
fn column_of(x: i32, y: i32) -> f32 {
    let k = cell_at(x, y);
    if k == NONE {
        return f32(fr.dgrid.y + 1u);
    }
    return dfb[k];
}

// Cell (x, y) of `level`'s pressure (0, not solved, in no live tile).
fn pressure_of(level: u32, x: i32, y: i32) -> vec4<f32> {
    let k = level_at(level, x, y);
    if k == NONE {
        return vec4<f32>(0.0);
    }
    return cellp[k];
}

// Cell (x, y) of level 0's faces' open shares (worked out from the solids in no live tile, as the
// cells pass would have).
fn faces_of(x: i32, y: i32) -> vec4<f32> {
    let k = level_at(0u, x, y);
    if k != NONE {
        return coef[k];
    }
    if x >= i32(fr.grid.x) - 1 || y >= i32(fr.grid.y) - 1 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(open_left_field(x, y), open_left_field(x + 1, y), open_top_field(x, y), open_top_field(x, y + 1));
}

// Cell (x, y)'s mass and volume at its middle (none in no live tile).
fn mass_of(x: i32, y: i32) -> vec2<f32> {
    let k = cell_at(x, y);
    if k == NONE {
        return vec2<f32>(0.0);
    }
    return dmass[k];
}

// ---- the tiles' own passes -------------------------------------------------------------------------

// The tiles made this frame, first: emptied (no drops, no pressure, no depth share) and their solids
// by cell worked out.
@compute @workgroup_size(256)
fn cs_deep_fresh(@builtin(global_invocation_id) gid: vec3<u32>) {
    let g = gid.x;
    let i = g / TILE_CELLS;
    if i >= tiles_live() || !entry_fresh(i) {
        return;
    }
    let t = entry_tile(i);
    let s = slot_of_tile(t);
    if s == NONE {
        return;
    }
    let c = g % TILE_CELLS;
    let k = s * TILE_CELLS + c;
    for (var w = 0u; w < SUMS; w = w + 1u) {
        atomicStore(&sums[SUMS * k + w], 0);
    }
    dfa[k] = 0.0;
    let p = tile_list.more.x + s * SLOT_CELLS;
    cellp[p + c] = vec4<f32>(0.0);
    coef[p + c] = vec4<f32>(0.0);
    if c < SLOT_CELLS - TILE_CELLS {
        cellp[p + TILE_CELLS + c] = vec4<f32>(0.0);
        coef[p + TILE_CELLS + c] = vec4<f32>(0.0);
    }
    let x = (t % tile_list.head.x) * TILE + c % TILE;
    let y = (t / tile_list.head.x) * TILE + c / TILE;
    if x < fr.grid.x && y < fr.grid.y {
        wallc[k] = walls_of(i32(x), i32(y));
    } else {
        wallc[k] = vec4<f32>(0.0);
    }
}
