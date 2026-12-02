# Army mode: a bigger field, zoom and pan, and a plain white ground (plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task by task.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Asked for** (Aedan, 2026-12-02, after testing part B): "I'd like to be able to zoom out with the camera so that I
can try out much larger battles as well. The ground should just be a blank white-ish color for now." The units'
behaviour is brainstormed in another thread: **no behaviour changes here**. On a one-screen field every battle is
the same as before (the golden doesn't move).

**Goal:** a battle can be fought on a field up to 10 screens across (100 screens of ground), the stage zooms out to
show it all and zooms in and pans to look closer, and the ground is a plain warm white.

**Spec:** `docs/superpowers/specs/2026-12-01-army-first-build-design.md` (the first build) plus the decisions below;
no new spec (a small change Aedan described exactly). Part B's plan (`part-b-editor.md`) and `docs/notes/army.md`
are the code's map. The model for zoom and pan is Water's Whole course view (`docs/notes/water.md`, part 9d).

## Decisions

1. **"Zoom out" needs a bigger field.** Today the field is the video's one screen, so zooming out would only show
   empty space round it. The field gets a size: a new Battle card setting, **Field size**, in screens (1 to 10,
   decimals allowed, default 1, so every scene keeps its battle). Field size 4 is a field 4 screens across and 4
   down (1080 x 4 by 1920 x 4 video pixels), keeping the video's 9:16 shape.
2. **The field grows from its middle.** The world's origin stays the field's middle, so squads keep their places
   when the field grows (they are in the middle of the bigger field), and squads past the edge of a smaller field
   are moved in (`fit_squads`, as today).
3. **The camera / video shows the whole field.** `army_frame` (what a video will draw) fits the whole field into
   the picture: on a field of size 4 everything is drawn a quarter as big. The Camera thing still offers nothing in
   an Army scene; a camera that moves over a big field is for when Army videos come.
4. **The stage zooms and pans like Water's Whole course view**: the mouse wheel (or a pinch) zooms about the pointer
   from 1 (the whole field) to 4 x Field size; a middle drag or Space + drag pans; a double middle-click or the
   strip's **Fit** button (shown only when zoomed) shows the whole field again. Space alone still plays and pauses
   (on its release when over the field, and not if it panned: the shortcut Water has, shared). The view is the
   editor's own (not saved) and goes back to Fit when another scene opens or the Field size changes.
5. **The picture stays the video's shape.** The stage's picture rect is the same as today; zooming changes what is
   drawn in it (the renderer's camera), never its size. The view is kept so the picture is always full of field.
6. **Field size is also on the stage's strip** (a drag value "Field size", one undo step per drag or typed value),
   because Aedan looks at the stage, not the inspector, when he wants a bigger battle.
7. **Placing works at any zoom**: a primary click or drag places or moves squads in field units through the view;
   a middle drag or Space + drag never places. Ghosts, the picked squad's box and the words are clipped to the
   picture.
8. **The engine takes the field's size**: `Setup.field: (f32, f32)` in field units (`Default` is `FIELD`);
   `mended()` turns a size that isn't a number into `FIELD` and keeps it within `MIN_FIELD` (40 x 40) to
   `MAX_FIELD` (2700 x 4800, ten screens). Everything that used `FIELD` uses the setup's field: mending the
   middles, squads walking and backing away, fighters kept on the field, runners leaving it. The two grids are
   sized from the field at `Battle::new` (cells across = ceil(width / 10) + 2). No other change to any step.
9. **Ground**: one plain warm white (`GROUND = #EDEBE6`) as a two-stop even blend (the background pass's fast
   path); the 16 grass patches are gone. Marks that were light for grass get darker so they show on white: spear
   `#6E5A42`, bow `#7A5A30`, arrow `#3B342B`. The stage's no-card stand-in, the ghost's outline (the side's main
   colour, not its light one) and the picked squad's box (`#22252B`) follow.
10. **Slow warnings stay as they are** (`SLOW_FIGHTERS` 15,000, `SLOW_SQUADS` 2,500); the speed test gains a
    ten-screen field with 20,000 fighters so the grid's cost on a big field is measured.

## Things not to do

- No change to how fighters or squads decide anything (another thread is reworking behaviour).
- No camera settings, no video export, no keyframes in Army scenes.
- No re-blessing of any golden (the Army golden is one-screen and must not move; no ball goldens are touched).

## Steps

### 1. Engine (`crates/bpe-army`)

- [ ] `lib.rs`: `MIN_FIELD`, `MAX_FIELD`; `setup.rs`: `Setup.field`, a hand-written `Default` (field `FIELD`),
      `mended()` mends the field first and clamps middles with it; test `a_nonsense_setup_is_mended` covers a NaN
      and a huge field.
- [ ] `grid.rs`: `Grid` keeps `across`, `down` (from the field in `Battle::new`); `cell_x`/`cell_y` become
      methods; the grid test still passes.
- [ ] `think.rs` `walk`, `back_away` and `push.rs` `keep_on_the_field` take the field from `b.setup`.
- [ ] Every `Setup { .. }` literal in tests gets `..Default::default()` or `field: FIELD`.
- [ ] `tests/behaviour.rs`: on a field of 4 screens two blocks placed far beyond one screen meet and fight, every
      fighter stays on the big field; runners on a bigger field leave at its edge, not the old one.
- [ ] `tests/speed.rs`: a 10-screen case (20,000 fighters in blocks spread over the field).
- [ ] Verify: `cargo test -p bpe-army` (the golden unchanged), `cargo test --release -p bpe-army --test golden`.

### 2. Kit (`crates/bpe-kit/src/things/army`, `modules/army`)

- [ ] `BattleCard.field_size: f32` "Field size", `range(1, 10)`, unit " screens"? (whatever the inspector shows
      best), simple, group Battle, default 1.
- [ ] `field.rs`: `Field { screens }` with `ONE`, `of_scene`, `of_resolved`, `size()` (field units), `world()`
      (world units), `to_field`, `to_world`, `fit`; the free `to_field`/`to_world`/`fit` and `FIELD` go (callers
      say which field).
- [ ] `setup_of` sets `Setup.field`; `name_and_fit`, `fit_squads`, `add_squad` use `Field::of_scene`.
- [ ] `draw.rs`: the whole field fitted, the plain ground, no patches; `look.rs` new colours.
- [ ] Tests: field round trips at size 1 and 3, fit on a big field, a setup's field, a squad moved in when the field
      shrinks, `army_frame` on a size-4 field (camera zoom 1/4, every fighter in the picture), the ground plain.
- [ ] `tests/full_size_look.rs`: `army-big-*` pictures (Field size 4, many squads) beside the example ones.

### 3. Editor (`crates/bpe-studio/src/army_mode`, `app/shortcuts.rs`)

- [ ] `field_view.rs`: `FieldView { picture, field, size }`, `FieldView::new(room, video, field, zoom)`,
      `camera()` (the renderer's `CameraView`), `kept_centre`, `zoom_about`.
- [ ] `ArmyStage.zoom: Option<Zoom { by, centre, screens }>`, `over_field`; reset in `for_new_scene`.
- [ ] `stage.rs`: `zoom_and_pan` (wheel, pinch, middle drag, Space + drag, double middle-click), Fit button and the
      Field size drag value in the strip, placing skipped while panning, overlays clipped to the picture.
- [ ] `picture.rs`: the frame's camera from the view; the view in the redraw key.
- [ ] `placing.rs`: primary-button drags only; field from the scene; clip to the picture.
- [ ] `shortcuts.rs`: Space over the Army field holds like over Water's course (`space_hold` moves to `Studio`).
- [ ] `style/army.rs`: ground, selected box.
- [ ] Tests (`army_mode/tests.rs`): the wheel zooms about the pointer and a middle drag pans, a double
      middle-click and Fit fit again; a click on a zoomed field places the fighter under the pointer; Field size in
      the strip is one undo step and the view fits again; Space + drag pans without placing or playing.
- [ ] Verify: the `army` tests of bpe-kit and bpe-studio, clippy, fmt.

### 4. Pictures and notes

- [ ] Full-size look check `LOOK_ONLY=army`: look at the white ground and a big field at 1:1 (tiny fighters, no
      flicker or holes).
- [ ] `docs/notes/army.md`: "Bigger field, zoom and white ground (as built)".

## As built

(Filled in at the end.)
