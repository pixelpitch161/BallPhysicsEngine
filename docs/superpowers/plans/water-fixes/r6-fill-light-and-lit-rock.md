# Water fixes R6: fill light and lit rock (plan)

Design: `docs/superpowers/specs/2026-12-01-water-review-fixes-design.md`, section R6. Review page with the owner's
picks: the Water mode review of 2026-12-01 ("No fill light", "Neon in the dark", "Solid rock stays dark while the
holes are lit"). One pull request, one merge, from branch `claude/project-thread-msrj5r`, built on R3 (PR #260,
branch `claude/project-thread-0237ai`; main is merged in once R3 lands). R5 (editor tidy) runs at the same time:
R6 stays out of `bpe-studio` entirely.

## What the review showed, and why (read from the code, before any change)

1. **Solid rock stays dark while the holes are lit.** `composed()` lights a solid pixel with the light just outside
   its nearest face, faded as `exp(-(depth in / spill)^2)`, spill `2 x max(Depth, 8)`: 28 px for Lamp-lit rock's
   Depth 14. The shot's light map has no light inside a solid (`fs_light` returns 0 there), so nothing can light
   the face further in. A room reads as a bright hole in a dark slab; a Ramp or Basin piece shows as a thin rim.
2. **No fill light.** The spread light (`fs_spread_in`) gives off glow and the bounce of the lamp light that lands
   on liquid and on solid (the texel's closed share). The **back** gives off nothing: an open texel with no liquid
   bounces none of the light that falls on it, and the back is most of what a lamp lights. So a shaded corner of a
   lit room, a pool under a ramp, or a side room off a lit one gets only Ambient (0.12 in Lamp-lit rock): black.
3. **Neon and Molten leave the pieces invisible.** Their solids take the glow only at the rim (point 1), and Neon's
   Flat Material is `#12101e` (about 0.006 linear): no light this side of the sun shows it.

## Decisions

1. **Takes light** (a Material setting): `MaterialCard.takes_light: f32` (key `takes_light`, "Takes light", range 0
   to 1e9, span 0 to 2, keyframable, group Material, default **1**), help "How much the lamps and the light round
   it light its face past its edge: 0 lights only its edge, as before, 1 its whole lit side." `MaterialLook.
   takes_light` (default 1), sent in `MaterialL.edge.w` (unused until now; clamped at 0, not finite: 1). A ready
   look's row starts from the card's defaults, so every look has 1 unless its row says otherwise (decision 8).
   Physics never reads it: the water's physics print hashes only the Material's `wetting`
   (`draft/inputs.rs`). (`solids.rs` is in the kit's sources print, so the program's print changes once, as R1
   and R4 change it anyway.)
2. **The face's lamp light** (`fs_light`, the shot's map only, `lb.lo.w < 0.5`): a fourth target, `r` (rgba16f:
   light, 1), holds for each texel inside a solid that isn't glass the light its face takes, and 0 elsewhere (the
   other three targets keep 0 inside solids, so nothing else that reads them changes). A texel whose owner's Takes
   light is 0 writes 0 (no marches).
   For each lamp, `lamp_light(n, p, texel, true)`: the lamp's geometry from `p` as today (way, distance, cone,
   falloff over the whole distance), then each ray first **comes out of the solid** (`come_out`: sphere-stepped
   along the ray by the depth, at least a texel, until open space or glass) and is marched from where it comes out
   for the rest of its length, its light times `exp(-t_out / soak)`: the face takes less the further the light had
   to come through the solid to reach it. `soak = FACE_SOAK x Reach` (FACE_SOAK 0.25: 150 px at the default
   600; a Sun's is 0.25 x 600). A ray that would need more than `4 x soak` gives nothing (no march). A Sun with
   Shadows on walks in first (`sun_way_in`, as now); a point the Sun's light reaches without coming out (it is in
   the rock the Sun comes in through) takes all of it. A lamp with Shadows off: no coming out, no fade (solids
   don't stop its light), the face is lit as the open space there would be.
   The march from the face is today's march (soft shadows from other solids, glass tints, liquid in the way takes
   its colour, caustics), so a pool's caustics fall on the rock under it.
3. **The face's spread light** (fill and glow on the face): `fs_spread_gather` gets a second target, `face`
   (rgba16f): for a texel with a closed share `c = 1 - openness > 0`, `(light x c, c)`, the light gathered by
   cones that first come out of the solid (stepped as in 2, at least half a base texel, at most `4 x FILL_SOAK`),
   then march out as today's cones from half a base texel past the face, each weighted `exp(-t_out /
   FILL_SOAK)` (FILL_SOAK 120 px). The open light is unchanged; a texel at a face (partly open) runs both.
4. **The solids in `composed()`**: with `takes` the owner's Takes light, `lit = max(rim, takes x face)` and
   `spread_lit = max(rim_spread, takes x face_spread)` (per colour), where `rim` and `rim_spread` are today's
   (the light just outside the nearest face, faded by the spill) and `face` is `face_light_at(w)` (the `r`
   target between its texels by how closed they are) and `face_spread` is `face_spread_at(w)` (the gather's
   `face` target, likewise). Glass's `face` is the light map at the point itself (glass texels are open in it)
   and its `face_spread` the spread light there. Everything else in the solid's colour (ambient, the Depth bevel's
   facing, the highlight, glass, outline, wet marks) is as today; the face's light takes the bevel's `facing`
   (1 on the flat front).
5. **The back gives off light** (`fs_spread_in`): an open texel's back, the share no liquid covers, bounces the lamp
   light that falls on it: `e += Bounce x lit x back_albedo(p) x max(o - liquid, 0) x BACK_BOUNCE` (BACK_BOUNCE
   0.5: the back throws as much into the room as toward you). The spread-in pass binds the gradients (17) and the
   back's picture (28) so a Gradient or Picture back bounces its own colours. The Light card's Bounce drives it
   (0: none, as today).
6. **Bindings**: binding 31 is the shot's face light (`lface`, compose only); binding 40 is the spread light's face
   target (`spread_f`, compose only). The light pipeline's targets become four (8 bytes each, 32 a sample: the
   default limit, as the nodes pass already uses); the gather's two. `LightMap` gets `face_view`, `Spread` gets
   `face`. Bound to the 1 x 1 black texture when not drawn.
7. **Nothing else changes**: the faces' (bounce) light map, the march, the lamps' geometry, caustics, the
   liquid's and the back's own lighting (beyond the fill they now get) are as R3 left them. With no lamp, no glow
   (so no spread light) a scene draws as before; with Takes light 0 and Bounce 0, a solid draws as before.
8. **The looks** (tuned with the full-size look check, before and after): every look keeps Takes light 1 unless
   its pictures say otherwise. Neon's Material colour is lifted so its glow can show the pieces (`#12101e` was
   black under any light) and Molten's basalt likewise if needed; each change is written in "As built". Lamp-lit
   rock's Ambient and Bounce may be retuned so the room still reads lit against its rock.
9. **Speed**: the shot's light pass now marches the texels inside solids that take light (most of a carved
   course's rock in the shot), so it costs up to about twice as much where half the shot is rock; the face's
   coming-out steps by the depth (48 px at a time past the field's band) and stops at `4 x soak`. Measured on the
   cloud's software card before and after (`bench_look_pictures`, Best), and on the owner's card in the one PC
   check after the water fixes merge (agreed with the owner); written in "As built".

## Edge cases

- A point in rock touching a Piece: coming out goes through both (one mass in front), then the march.
- A point in rock beside glass: glass counts as open (the march tints through it).
- A deep point (past the field's 48 px band, where it is clamped): steps of 48 px, never past a face.
- A lamp in rock (R3's red ring): its rays from rock texels start in the same rock; they come out wherever the ray
  leaves the rock toward the lamp, which is nowhere (the lamp is in rock) within `4 x soak` unless the rock is
  thin: such a lamp still lights nothing much, as R3 marks it.
- The faces' light map (for bounce) still moves solid texels to their face and never fills `r`.
- `light_reach` (how far past the view the shot's map reaches) needs nothing more: the face light is read at the
  pixel itself.
- A point inside a solid on the shot map's margin: computed like any other.

## Not to do

- No change to `bpe-studio` (R5's), to physics, to the march's shadows, to `golden` physics lines.
- Don't carry the rim's face light deeper by the nearest face (it draws lines along the solid's middle where the
  nearest face changes; the old comment in `composed()` says why): the face light comes from its own marches.
- Don't bless pinned pictures locally: the water look pictures are refreshed on the owner's card in the PC check
  on main after the water fixes (agreed by the owner), or by "Refresh GPU pictures" if that card is free.
- No new built-in scenes. No exe.

## Steps and how each is checked

1. Kit: `takes_light` on `MaterialCard` and `MaterialLook`, read by `look_of`. Check: a kit test that the card's
   Takes light reaches the look (`a_materials_takes_light_reaches_the_look`), the inspector shows it (the existing
   settings tests).
2. Shader and drawing: decisions 2 to 6. Checks (`bpe-water --test look`, on lavapipe):
   - Test 35 `a_lamp_lights_the_rocks_face_across_its_lit_side`: a Point lamp in the carved box: rock 60 px into the
     side wall is lit well above its Ambient with Takes light 1 and at its Ambient with 0; 140 px in is dimmer than
     60 px in; rock behind a block that shadows it (as seen from the lamp) stays near its Ambient.
   - Test 36 `the_lit_back_fills_a_shaded_corner`: a Spot lighting the back of the box, a block throwing a shadow;
     the back in the shadow is brighter with Bounce 0.4 than with Bounce 0, and a chamber walled off from the lit
     one stays at its Ambient.
   - Test 37 `a_glow_lights_a_pieces_face`: a glowing blob beside a block: the block's face 40 px in from the side
     near the glow is lit well above its Ambient, and above what Takes light 0 gives.
   - Test 13 (`glow_lights_the_rock_beside_it_and_not_behind_a_wall`) keeps its meaning: its walled-off chamber is
     read in the open (its back), since the dividing wall's face is now lit across from the glow's side.
   - The rest of `--test look` passes unchanged (they set Bounce 0 or have no lamps where it matters; any that
     moves is looked at and its numbers explained).
3. The looks at full size: `LOOK_ONLY=water-looks,water-rooms` (`full_size_look.rs` gains the rooms course), on
   R3's code (before) and this branch (after), each picture and its crops looked at for leaks, seams, lines along a
   solid's middle, banding, the look still reading as its look. Tune decision 8. Before and after sheets go to the
   owner with the PR (project files `ballphysics/water-fixes/r6-pictures/`).
4. Speed (decision 9).
5. Notes: `docs/notes/water.md` "R6: fill light and lit rock (as built)"; lint, the focused tests, CI.

## As built

Built as planned (decisions 1 to 7), then changed after the first full-size pictures and the review. The notes'
"R6: fill light and lit rock (as built)" in `docs/notes/water.md` describe the result; what changed from the plan:

- **The face's light lights only the colour.** As first built, `lit = max(rim, face)` fed the shine too, and the
  shine's way (`lamp_3d` of the nearest face's lamp way) is straight at you where that face is in shadow: a full
  shine wherever the nearest face was dark (a Ramp's flat front came out near white, with a step at its bevel and a
  line along its mitre). Now `max(rim x facing, takes x face x normal.z)` lights the colour, and the shine and
  glass's edge keep the rim's light (test 38 fails the old way).
- **Shorter soaks** (`FACE_SOAK` 0.25 to 0.1, `FILL_SOAK` 120 to 60 px): at 150 px the rock 200 px under a lit room
  took a quarter of its light, with a hard step where its rays came out into the room under the floor instead. And
  **a blur by depth** (`face_light_at(p, deep)`, five points at 0.25 x depth, at most 16 px), so a shadow's edge
  deep in rock is soft, not a step of the light map's texels.
- **The fill throws half white, half the back's colour, and only what the Ambient leaves** (`(1 - Ambient)^2`,
  `BACK_BOUNCE` 0.35). As planned (`albedo x 0.5`) a dark rock back gave almost nothing (the shade under the Ramp
  moved from sRGB 30 to 34); its full colour over its brightest channel made Lamp-lit rock's room a saturated orange,
  and Glass lab's back clipped to white.
- **A Sun through the course's rock** lights the face with no soak (the review: rock under a room took
  `exp(-depth / soak)` and the rock beside it all, a hard column under every room).
- From the review too: a lamp just past a face lights it (`come_out`'s last step could pass the lamp); a solid with
  Takes light 0 writes weight 0 (its neighbours' light isn't pulled down where they meet); face light only over the
  picture; a gather texel whose middle is open reuses the open's light; the speed measure turns the rock's Takes
  light off (it turned an unused piece's); the kit test's key reaches 2 (the default was 1); the rooms course's
  rooms are the size meant (`carved_box` swept wide boxes too far).
- Not changed: a thin wall between a lit room and a shut one is lit across from its lit side, fading over the soak
  (a 40 px wall's far edge about half). Test 13 reads its walled chamber on the back for that reason.
- **Looks**: Neon's Material `#12101e` to `#48405c`; Molten's Basalt `#241c1a` / `#0e0a09` to `#3a2c26` /
  `#17110f`; every Takes light 1; Lamp-lit rock unchanged.
- **Speed** (`look_speed_with_rock`, Best, half size): the cloud's software card 458 ms a picture with the rock taking
  light, 304 ms with Takes light 0; the owner's card 4.3 ms and 3.0 ms (the card job's timing step, which now runs
  it).
