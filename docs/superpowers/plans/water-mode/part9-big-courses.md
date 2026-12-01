# Water mode part 9: Big courses (plan)

> **For agentic workers:** built natively in one thread (Aedan's project rules: one Opus review per part, no
> approval stops after the design, and since 2026-11-27 **one merge per part**: every piece below is built on the
> branch `claude/project-thread-hwous0`, backed up as a git bundle in the project files, and pushed only at the end
> for the one full check, the one review and the merge). Steps use checkbox (`- [ ]`) syntax.

**Goal:** a course several screens tall or wide is as good to work on as a one-screen course. The water costs
what the water is, not what the course is: an empty stretch of a long course costs neither time nor room on the
card. Every course size the Water card allows (8 screens a side, 16 in all) runs at every Draft and Final detail
on the owner's card, and a course that is still too big for some other card says so in plain words instead of
failing. The camera travels: the **Camera path** tool lays its path by clicking along the course, and **Follow**
keeps the shot on the water's front, the busiest water, all the water, or a thing, with Lead and Smoothness, the
same in the stage, in scrubbing the final and in the export. The Whole course view zooms and pans, so a long course
can be carved and pieced at a comfortable size.

**Architecture:** `bpe-water`'s deep water (the grid's pressure under deep pools, part C2) and its trapped air
(part 2c) move from grids over the whole course to **tiles** of 32 x 32 cells kept only where drops are: a tile
table and a list of live tiles in a uniform, a pool of tile slots on the card, chosen by the host at each frame
boundary from the report's map of where drops were (two frames back) and how fast they move. The card's real limits
are asked for (`bpe_gfx::wanted_limits`), so the solid field and the drawing's course-wide pictures fit at every
course size. The report also gives a coarse **follow map** of the water each frame (64 world px blocks: amount,
speed, centre), which a final keeps beside its chunks; the kit turns it into the camera's travel
(`things::water::camera`), read by the stage, Grade mode, the Final view, the export and Preview final frame.

**Tech Stack:** Rust, wgpu/WGSL (`bpe-water`), `bpe-gfx`, `bpe-kit`, egui 0.37 + kittest (`bpe-studio`), `bpe-cli`.

**Spec:** `docs/superpowers/specs/2026-11-24-water-mode-design.md` sections 2 ("Size", "Camera"), 5 (what a take
holds), 7 (the editor: tool rail, Camera path, View switches), Parts item 9, "The water checkpoint". Hand-over:
`/mnt/project-files/ballphysics/water-mode/part9-10-handover.md` (from parts 4, 4b and 5).

## Global Constraints

- Balls scenes byte-for-byte unchanged: no Balls golden or pinned picture moves. The Camera's new Water-only
  settings are offered only in a Water scene and read only by the Water code.
- **The water is the same whatever the tiles.** The tiles are where the deep part's cells are stored, never what
  they hold: on a course where every drop stays inside the live tiles the water is the same to the bit as with
  every tile of the course live (decision 6). The test `tiles_change_nothing` pins it.
- **Repeats** (all-drops design section 11): the same card, driver and program give the same water twice, from a
  copy and from a restart point. The tiles chosen for a frame depend only on what the reports said and the host
  knew (births, adds), and the trapped air is numbered in tile order, never in slot order (decision 9).
- Nothing that only changes a look or the camera restarts the draft or makes the final again: the follow map is
  made for every frame of every draft and final, whether anything follows or not.
- Physics stays out of `look.rs`/`looks.rs`; `camera.rs` in the kit reads the follow map and the camera only.
- Editor colours only from `style/` tokens; controls named for kittest; no `ComboBox`; no glyphs the default fonts
  lack.
- `bpe-water` may use platform maths; the kit stays on `bpe_core::maths` (the camera's travel included).
- Windows-friendly; cross-built with MinGW; no exe built or installed; Aedan never runs commands.
- Only the tests a piece needs are run while building (project rule); the full suite runs once, in CI, at the end.

## Read first

- `docs/notes/water.md`: Part C2 (deep water), 2c (trapped air), 5a and 5b (movers and the push on parts), 6a and
  6c (the look drawing, Whole course | Shot), 8 (takes, restart points).
- `bpe-water/src/drops/{mod,deep,air,clock,state}.rs`, `shaders/{common,deep,air,sweep,movers,report}.wgsl`,
  `passes.rs` (bindings; **no pass binds more than 8 storage buffers**).
- `bpe-cli/src/water.rs` (`shot_at`, `shot_view`, the export loop), `bpe-studio/src/water_mode/{stage,course_view,
  rail,draft,final_view,graded}.rs`, `bpe-kit/src/things/camera/{mod,sim}.rs` (the Balls camera's follow).

## What the numbers say (why tiles, and where)

Bytes a layout node on the card today: the deep part about 106 (sums 32, solids by cell 16, the pressure and its
faces about 43 over the ladder, fill and column 8, mass 8), trapped air 16, the solid field 16 (four sections),
the still field 8 (only with moving parts), the bins about 4. A course of 16 screens has 8.4 million nodes at
Normal Final (2 px) and 14.8 million at Fine (1.5 px), so the deep part alone needs 0.9 and 1.6 GB, its sums buffer
alone 267 and 474 MB, and every one of its passes runs over every node of the course on every step of a deep
frame. With wgpu's default limits (a buffer bound at most 128 MiB, at most 256 MiB a buffer, pictures at most 8192 a
side) a course of **more than about 6 screens already fails at the default Final detail** today (the deep sums
pass 128 MiB at 4.2 million nodes), and the drawing's course-wide pictures are cut off past 8192 nodes down.

- **Deep water and trapped air go to tiles** (the bulk of the room and all of the wasted time).
- **The solid field stays one buffer** (decision 12): 16 bytes a node is 237 MB at the biggest course and finest
  detail, which the owner's card binds once its real limits are asked for (Vulkan and DX12 bind up to 2 GiB there),
  and tiling it would add a lookup to every read of the field by every drop at every sub-move.
- **The bins stay** (the spec's "drops need none"): about 4 bytes a node and three short scans a step.
- **The drawing's course-wide pictures stay course-wide** (light is followed across the whole course), with the
  card's real picture size asked for (16384 a side on every desktop card and on lavapipe), so nothing is cut off.

## Decisions

1. **Sub-parts, one pull request.** 9a deep water and trapped air in tiles; 9b the card's real limits and a plain
   refusal; 9c Follow and the follow map; 9d the stage's zoom and pan and the Camera path tool. One branch, one PR,
   one full check, one review, one merge (Aedan, 2026-11-27).
2. **A tile is 32 x 32 cells** (`TILE` 32, `TILE_CELLS` 1024) of the layout's nodes, counted from node (0, 0);
   tiles across `ceil(cols / 32)`, down `ceil(rows / 32)`, at most `MOST_TILES` 16384 (a take's layout is at most
   2^24 cells, `take::frame::MOST_CELLS`; the biggest course at 1.5 px has 14,766 tiles). The pressure's levels 0
   to 5 are tiled with the same tiles (a tile is `32 >> level` cells a side at level `level`); levels 6 and up
   (64 cells and more a cell) stay one small grid over the course (`FIRST_DENSE` 6).
3. **The tile table and the live list are a uniform** (binding 35, `Tiles` in `tiles.wgsl`): a header (tiles across
   and down, live tiles, the slots there is room for), `table[16384]` (each tile's slot as 16 bits, `0xFFFF` none:
   8 to a `vec4<u32>`, 32 KiB) and `list[4096]` (each live tile in tile order: its tile number, bit 15 "fresh", and
   its slot, as two 16-bit halves of a word, 16 KiB). 48 KiB is inside every card's 64 KiB uniform. A uniform, not a
   storage buffer, because `cs_deep_push` already binds the most storage buffers a pass may (8).
4. **The pool**: `MOST_SLOTS` 4096 slots (the sums, 32 KiB a slot, then fill 128 MiB); room starts at what the
   first frame needs (at least 16) and doubles at a frame boundary when more is wanted, copying what is there. Per
   slot: sums `8 x 1024` words, solids by cell `1024 x vec4`, fill and column `1024 x f32` each, mass
   `1024 x vec2`, trapped air's cells `1024 x vec4<u32>`; the pressure and its faces `1365 x vec4` each (levels 0
   to 5: 1024 + 256 + 64 + 16 + 4 + 1, `SLOT_CELLS`), after the dense levels, which come first so the pool can grow
   by copying. Air's blocks are two a live tile (512 cells a block, as now).
5. **The host picks the tiles at each frame boundary** (`Tiles::plan`, after `Clock::settle`): the tiles where drops
   were at frame `k - 2`'s end (a bitmap of 512 words in the report, set by `cs_report`), the tiles of every drop
   born or added since (the host knows their places), and around them a ring of `R` tiles: `R = R0 + ceil(travel /
   (32 cells))`, `R0 = ceil((reach + 1) / 32)` with `reach` the most of the deep part's depth reach and the trapped
   air's reach (cells), at least 1, and `travel` how far the fastest drop can go in three frames (`Clock::fastest`
   and three frames of gravity, times 1.5, plus two cells). A tile no longer wanted lets its slot go; a newly
   wanted one takes the lowest free slot (in tile order) and is "fresh" for this frame. `Numbers::tiles_all` (env
   `BPE_WATER_TILES_ALL=1`) makes every tile live: the test reference.
6. **A tile that isn't live reads as what the whole grid held there** (`tiles.wgsl`): no drops (sums 0), no pressure
   and unsolved (`cellp` 0), full before the depth is worked out (`full_at` 1, for the column and across passes) and
   no depth share after it (`share_at` 0, for the push, the sweeps and the air), its column `reach + 1`, and its
   solids by cell worked out on the spot from the solid field (`walls_of(x, y)`, the same function that fills a
   fresh tile). With the ring of decision 5 every read of such a tile by a cell that matters gives exactly what
   the whole grid gave, so the water is the same to the bit (Global Constraints). A drop that still gets past the
   ring (faster than the clock said) adds nothing to the deep part's sums and takes no push that step, as thin water
   does, until the next frame's tiles reach it; it is not lost and nothing is written out of bounds.
7. **Every cell pass runs over the live tiles' cells** (`live_cell(g, level)`: thread `g` is cell `g % n` of the
   `g / n`th live tile, `n = (32 >> level)^2`), dispatched as `ceil(live x n / 256)` workgroups of 256; the dense
   levels' passes over their own grid, also 1D (`sor`, `down`, `up` go from 16 x 16 to 256 so the two kinds share
   one entry point each). Red and black stay by the global cell's `(x + y) & 1`.
8. **Fresh tiles are made at the frame's start** (`cs_deep_fresh`, once a frame when any tile is fresh, before the
   moving parts are laid): their sums, pressure, faces, fill, column, mass and air cells emptied, their solids by
   cell worked out. A tile freed holds nothing worth keeping (no drop came near it within the ring for a frame).
   The moving parts' solids by cell (`cs_deep_walls_moved`) are written only into live tiles.
9. **Trapped air is numbered in tile order**: the air's running sums go over the live list (tile order), not over
   slots, so the slot a tile happens to have never changes which spot takes which air drop.
10. **Copies and restart points keep the tiles.** `Water::copy` copies the host's `Tiles` and the pool. A restart
    point (magic `BPESTAT5`) keeps the live list and, for each live tile in list order, its slot's pressure, solids
    by cell and fill (as `BPESTAT4` kept the whole grids), and the dense levels; a body made from it gives the live
    tiles slots 0, 1, 2… in list order. The water after it is the same (slots never matter, decision 9).
11. **The report** gains the tile bitmap (`tiles: [u32; 512]` in its head, so `ClockState` keeps it with the rest)
    and, after its head, the **follow map** (decision 15) as its tail. `Report` stays `Pod` (the head); the tail is
    read beside it.
12. **The solid field stays one buffer, and the card's real limits are asked for** (`bpe_gfx::wanted_limits(adapter)`:
    the default limits with the largest buffer, the largest storage binding and the largest picture side raised to
    what the adapter has, at most 2 GiB, 2 GiB and 16384), in `headless_device` and in the editor's device
    (`main.rs`'s `wgpu_options`). **(My call.)**
13. **A course too big for the card says so** (`bpe_water::too_big(device, layout) -> Option<&'static str>`: the
    solid field, the still field, the bins and the drawing's pictures checked against the device's limits; deep
    water is in tiles and fits at every size). The Make final path and `bpe-render-next` refuse with it
    (`TOO_BIG_FOR_CARD`: "This course is too big for this graphics card at this detail: pick a coarser Final detail
    or fewer screens."); the draft stage shows it in its pill and plays nothing. `take::frame::fits` stays.
14. **The drawing's pictures**: nothing changes but the limit they are measured against; the node fields and the
    depth ladder are checked by `too_big` instead of being cut at the card's side silently.
15. **The follow map** (bpe-water `follow.rs`, `report.wgsl`): blocks of 64 world pixels (`FOLLOW_BLOCK`) from the
    course's top left (the layout's origin plus its margin), each with the liquid's drops in it, the sum of their
    speeds (px/s, each at most 65535), and the sum of their places in the block (1/16 px), as whole numbers added in
    `cs_report` (the same in any order). Air drops are left out. The host reads the blocks back with the report
    (`Water::follow_maps()` hands each settled frame's map once, as `FollowMap { frame, blocks: Vec<FollowBlock> }`
    with only the blocks that hold water) and `Water::finish_reports()` waits for the last two.
16. **A final keeps its follow maps** beside each chunk (`take::chunk::write_follow` / `read_follow`, lz4, magic
    `BPEFOL1`), written by the make's writer with the chunk; `TAKE_FORMAT` 6. The Final view and the export load a
    take's maps once (`TakeReader::follow()`); the draft keeps its own as it plays (`Live.follow`, cleared with a
    new body, kept when going back since a copy plays the same water).
17. **Follow on a Water scene's Camera** (the kit's `CameraSettings` gains Water-only settings, offered only there):
    *Follow* (the existing switch), **Follow what** (`follow_water`: The water's front, The busiest water, All the
    water, A thing), the thing (`follow_target`, the existing Target, shown for A thing), *Follow amount*,
    *Smoothness*, **Lead** (`lead`, seconds, 0 to 2, default 0.3: the shot sits where the target will be that much
    later at its speed), *Slack*, *Fit all* and *Fit margin* (the existing ones; for The water's front and All the
    water, the shot zooms out to hold what it follows). The ball-only Look ahead stays hidden in a Water scene.
    **(My call: Lead replaces Look ahead in Water, since the water's front moves on much more slowly than a ball.)**
18. **What each follows** (`camera.rs`, per water frame, from the follow maps):
    - *The water's front*: where the water has just arrived. A block counts as reached the first frame its liquid
      covers 5 % of it (drops times a drop's room, `cell^2 / 4`, so the same at every detail). The front is the
      centre of the blocks reached in the last half second, weighted by their liquid; with none, it stays where it
      was (so the shot rests on the last place the water got to). Its size (for Fit all) is those blocks' spread.
    - *The busiest water*: the block with the most moving liquid (its speeds' sum) after a 5 x 5 block blur, then
      the centre of the moving liquid within 3 blocks of it.
    - *All the water*: the centre of all the liquid; its size is the spread of every block holding liquid.
    - *A thing*: a Piece or Wall at its pose (Keyframed: `SolidSetup::pose_at`; Driven: the take's poses, or the
      draft's), anything else at its place (`transform.position`).
19. **The camera's travel** is worked out frame by frame from frame 0 (`CameraTrack`), as the Balls camera's
    (`things/camera/sim.rs`): a critically damped spring of `omega = 40 + (2 - 40) x Smoothness` per second, four
    steps a frame, toward `key.lerp(goal, Follow amount)` where the goal is the target moved on by Lead times its
    speed and held back by Slack; Fit all eases the zoom to fit. The shot then **stays on the course** (it never
    shows past the course's edge where the course is bigger than the shot; where it is smaller, it is centred), and
    inside the World box when Stay inside is on (offered in a Water scene since part 1, applied only now). Between
    water frames the shot is mixed between the two. Where the map runs out (the draft not there yet, a final not
    made that far) the travel holds its last shot. **(My call: the shot stays on the course whenever Follow is on.)**
20. **One place works out the shot**: `bpe_kit::things::water::camera::Shots` (a `CameraTrack` cached by the
    camera's settings and the maps' count) and `shot_at(scene, reg, tau, shots: Option<&mut Shots>)` in `bpe-cli`
    calling it. Every caller passes what it has: the stage (the draft's maps or the take's), Grade mode, the Final
    view, the export (the take's, or the draft it steps), Preview final frame.
21. **Camera path tool** (the rail's last tool, now ready): a click on the course puts a Position key on the Camera
    at the playhead's water time there (one undo step; replacing a key at the same moment); dragging a key's dot
    moves that key (one undo step on release); Alt-click on a dot removes the key; the strip has **Zoom** (a drag
    value setting the Zoom key at the playhead) and the hint. On the course: the path the Position takes over the
    whole clip (sampled 30 times a second) as a dashed line, a dot and its time at each key, the shot at the
    playhead, and, when Follow is on, the travel the follow gives as a second, dotted line. **(My call: a click puts
    a key at the playhead, so laying a path is "move the playhead, click".)**
22. **Zoom and pan on the Whole course view** (`WaterStage.zoom`, `CourseView::fit_zoomed`): the mouse wheel (or a
    trackpad pinch) zooms about the pointer from the fitted course (1) up to 16 times; dragging with the middle button
    or with Space held pans; **Fit** in the toolbar (beside Whole course | Shot) and a double middle-click go back to
    the whole course. The picture is drawn for the part shown at the stage's own pixels (as the Shot view is), so a
    zoomed course is sharp. Every tool keeps mapping through the `CourseView`. The Shot view doesn't zoom.
23. **Side by side** (the mockup's course beside the shot) is **Later**: the Shot view and the zoomable course with
    the camera's outline and path cover it, and a second live picture would draw the water twice a frame.
24. The Camera's **Turn** is hidden in a Water scene (it was offered since part 1 but the water's shot never turned).
    **(My call.)**

## Things not to do

- Don't tile the bins or the drops' buffers; don't change how a drop sees the solid field.
- Don't let a slot's number reach the water: nothing summed, sorted or numbered may follow slot order.
- Don't make the follow map only when something follows: a camera edit must never need the final made again.
- Don't read the follow map from the take's packed moments on the processor at scrub time (it would read every
  frame before the playhead); the maps are small and kept per frame.
- Don't change the Balls camera's behaviour or any Balls golden.
- Don't put physics numbers in `camera.rs`, or the camera in the physics print.

## 9a. Deep water and trapped air in tiles (bpe-water)

Files: `src/drops/tiles.rs` (new: `Tiles`, `TilesGpu` the uniform's layout, `plan`, `bitmap` helpers),
`src/drops/shaders/tiles.wgsl` (new, joined after `common.wgsl`), `deep.rs`, `air.rs`, `mod.rs`, `passes.rs`,
`clock.rs`, `state.rs`, `numbers.rs` (`tiles_all`), `shaders/{deep,air,sweep,movers,report}.wgsl`.

- [ ] **Step 1. The tile geometry and the host's plan** (`tiles.rs`, unit tests): `Tiles::new(layout, room)`;
  `tile_of(x, y)`; `Tiles::plan(&mut self, wanted: &Bitmap) -> Plan { fresh: Vec<u16>, grow_to: Option<u32> }`
  keeps slots of tiles still wanted, frees the rest, gives new ones the lowest free slots in tile order;
  `dilate(bitmap, r)`; `ring(numbers, cell, fastest, gravity)`; `TilesGpu::of(&Tiles)` (the uniform's bytes).
  Tests: a plan keeps a tile's slot while it is wanted; a freed slot is the next one taken; the list is in tile
  order; dilation by 0, 1 and 3 at the course's edges; a course at the most tiles fits the uniform; growth.
- [ ] **Step 2. The uniform and the accessors** (`tiles.wgsl`): `slot_of(tile)`, `cell_index(x, y) -> u32` (`NONE`
  off the grid or not live), `level_index(level, x, y)`, `live_cell(g, level) -> Live`, `full_at`, `share_at`,
  `column_at`, `walls_of(x, y)` (moved from `walls_at`), `wallc_at(x, y)`, `sums_at`. Binding 35 in `passes.rs`
  (a uniform: not counted against the storage limit) for every pass that reads a deep or air buffer.
- [ ] **Step 3. `deep.wgsl` and `air.wgsl` on the tiles**: every `node(x, y)` into a deep or air buffer goes through
  the accessors; the cell passes (`walls`, `cells`, `column`, `across`, `want`, `air_find`, `air_sum_a`,
  `air_born`) loop over `live_cell`; `sor`/`down`/`up` over a level's live cells or its dense grid; `cs_deep_fresh`
  new; `cs_deep_walls_moved` and `cs_push_faces` (movers.wgsl) only into live tiles; `sweep.wgsl`'s depth share via
  `share_at`.
- [ ] **Step 4. The host** (`mod.rs`): `Deep::new(device, layout, room)` with the pool; in `play_frame` after
  `settle`: the wanted bitmap (the report's, the births', the adds'), `Tiles::plan`, growth (`Deep::grow`, then
  `bind()`), the uniform written, `cs_deep_fresh` first when any tile is fresh; the cell passes' sizes from the live
  count; `put_walls` no longer walks the whole course (fresh tiles make their own). `Water::copy` copies the tiles.
- [ ] **Step 5. The report's tile bitmap** (`report.wgsl`, `clock.rs`): `cs_report` sets each live drop's tile bit
  (only when its tile differs from the drop before it in sorted order, so a run of drops in one tile sets it once).
- [ ] **Step 6. Restart points** (`state.rs`): `BPESTAT5` with the live list and each live tile's kept buffers.
- [ ] **Step 7. Tests** (`tests/tiles.rs`, new, on the card): `tiles_change_nothing` (a pool, a pour plunging into a
  pool with trapped air, a landing, and a scene with a moving paddle: sparse tiles against `tiles_all`, the same
  drops to the bit after 2 s); `a_tall_course_keeps_only_its_waters_tiles` (a 1 x 4 screen course at 6 px with a
  pool at the bottom: the live tiles are the pool's and its ring, fewer than a quarter of the course's);
  `a_drop_faster_than_the_ring_is_kept` (a lone drop fired across the course at the speed cap: no panic, nothing out
  of bounds, it reaches the far side); `a_restart_point_keeps_the_tiles` (state at frame 60, resumed, equals the run
  in one go at frame 120). The existing `tests/engine.rs`, `air.rs`, `movers.rs`, `driven.rs` deep and air tests and
  the `drops/*` unit tests pass unchanged.

## 9b. The card's real limits (bpe-gfx, bpe-water, bpe-kit, bpe-studio, bpe-cli)

- [ ] `bpe_gfx::wanted_limits(&wgpu::Adapter) -> wgpu::Limits` (decision 12), used by `headless_device` and
  `main.rs::wgpu_options`. Unit test: never above the adapter's, never below the defaults.
- [ ] `bpe_water::too_big(device_limits, layout, moving) -> Option<&'static str>` (decision 13); `Water::new` keeps
  its buffers' sizes inside the limits it is given or panics with the same words (never a wgpu validation error);
  the kit's `make` and `bpe-cli`'s export check first; the draft job checks before it builds a body and the stage
  shows the words. Unit test on made-up limits: one screen at 1.5 px fits 128 MiB; 16 screens at 2 px doesn't fit
  128 MiB and does fit 2 GiB.

## 9c. Follow (bpe-water, bpe-kit, bpe-cli, bpe-studio)

- [ ] **The follow map in the report** (`follow.rs`, `report.wgsl`, `clock.rs`): `FollowMap`, `FollowBlock`,
  `FOLLOW_BLOCK`, the tail, `Water::follow_maps`, `Water::finish_reports`. Test (`tests/tiles.rs` or a new
  `tests/follow.rs`): a still pool's map holds its liquid where it is (blocks, amount within 1 % of the drops); a
  falling lump's blocks move down frame by frame; the map is the same twice.
- [ ] **In the take** (`take/chunk.rs`, `TAKE_FORMAT` 6; kit `make.rs` writer; `bpe-cli` `TakeReader::follow`).
  Test: a made take's maps read back equal the maps the make saw.
- [ ] **In the draft** (`bpe-studio water_mode/draft.rs`: `Live.follow`).
- [ ] **The camera's settings** (kit `things/camera/mod.rs`: `FollowWater`, `follow_water`, `lead`; `offered` by key
  for a Water scene). Tests: offered in Water only; Balls unchanged (the Camera's defaults and every Balls test).
- [ ] **The travel** (kit `things/water/camera.rs`: `FollowData`, `Target`, `CameraTrack`, `Shots`). Unit tests on
  made-up maps: the front moves down a tall course as blocks are reached and stays at the last one; the busiest
  water picks a moving stream over a still pool; all the water's centre; a thing's pose; Lead leads; Smoothness 0
  snaps; the shot stays on the course; Stay inside keeps it in the box; the same maps give the same shots.
- [ ] **One way to the shot** (`bpe-cli water.rs` `shot_at`/`shot_view` with `Shots`; the stage, Grade mode, the
  Final view, the export, Preview final frame). Test: an exported draft of a following camera ends with the shot on
  the water (`bpe-cli` test at 135 x 240).

## 9d. The stage: zoom and pan, the Camera path tool (bpe-studio)

- [ ] `CourseView::fit_zoomed(room, course, zoom, centre)`, `WaterStage.zoom: Option<(f32, Vec2)>`; the wheel,
  middle drag and Space drag; Fit. Tests (kittest): the wheel zooms about the pointer and maps both ways; a pan moves
  the course; Fit goes back; a Carve stroke on a zoomed course digs where the pointer was.
- [ ] `Tool::CameraPath` ready; `water_mode/camera_tool.rs` (new): click, drag, Alt-click, the strip's Zoom; the path,
  dots, times, the follow's travel. Tests: a click puts a Position key at the playhead (one undo step); a drag moves
  it; Alt-click removes it; the Zoom field keys Zoom; the rail has no greyed tool left.
- [ ] Turn hidden in a Water scene (decision 24): `camera::WATER_KEYS`.

## Verification

- Focused while building: `cargo test --release -p bpe-water --lib`, `--test tiles`, `--test engine`, `--test air`,
  `--test movers`, `--test driven`; `cargo test -p bpe-kit --lib things::water things::camera`; `cargo test -p
  bpe-studio water`; `cargo test -p bpe-cli water`; clippy and fmt.
- Measured (lavapipe, by hand, `tests/tiles.rs::tiles_pace`, ignored): ms a frame for the one-screen pool and pour
  with sparse tiles against every tile live, and for the same water on a 1 x 8 course; live tiles and slots. The
  water on a long course must cost about what it costs on one screen. Card numbers are estimates until measured.
- The full-size look check `water-tall` (new): a 1 x 3 course, a tap at the top running down three ledges into a
  pool, the camera following the front, at 3 frames (start, middle, end) at Final Coarse; looked at for seams at
  tile edges (none should show: tiles don't reach the drawing) and that the shot is on the water.
- Then the full CI once, the one Opus review, the merge, the notes ("Part 9" in `docs/notes/water.md`), the part 10
  hand-over in the project files, and a message to the coordinator.

## As built

All four sub-parts landed in one pull request; the detail is in `docs/notes/water.md`, "Part 9: big courses (as
built)". Where it differs from the decisions above:

- **9a**: the tile table and the live list are **two** uniforms (bindings 35 `TileTable` and 36 `TileList`, with each
  row of tiles' first live tile) rather than one. The pool may grow to `MOST_SLOTS` = `MOST_TILES` (16384) slots,
  limited by what the card binds (`most_slots(binding)`), not 4096. The ring is `ring(depth_reach, air_reach, cell,
  fastest)`: the reach plus 3 cells, plus three frames of the fastest drop's travel times 1.25 plus 2 cells. Trapped air
  is numbered in the course's row order through the live tiles' rows. The shader's `share_of` clashed with the
  solver's and is `depth_share_at`. `a_drop_faster_than_the_ring_is_kept` became
  `a_pool_with_too_few_tiles_keeps_its_water` (the drops past the tiles a body has room for are kept as thin water,
  the same path a drop past the ring takes). Checked bit-identical to main on six scenes before 9c.
- **9b**: `bpe_gfx::raised_limits(base, card)` (not `wanted_limits(adapter)`), so a test can give made-up limits;
  `too_big(limits, layout)` checks the solid field (16 bytes a node), the picture side and the tiles (no `moving`:
  moving parts add nothing that grows with the course).
- **9c**: the follow file's magic is `BPEFOL01`. The draft's maps live in the draft job (`DraftJob::follow_frames()`)
  rather than a `Live.follow`. The front holds 30 frames (half a second). The cache key has no map count: the track
  grows as maps come, and a new body gives new maps an id of their own.
- **9d**: as planned; the Camera path strip's Zoom is a plain drag value labelled Zoom.
- Not done: the hand-timed `tiles_pace` (left for part 10 or the card). The look check `water-tall` is a 1 x 3 course
  with three ledges and a tap, drawn through the export's shot at 1 s, 2.5 s and the end.
