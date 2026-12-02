# Water fixes R5: editor tidy (plan)

Design: `docs/superpowers/specs/2026-12-01-water-review-fixes-design.md`, section R5 (the review's "Clear out the
leftovers", "Handles on the stage" and "Pour presets and a stronger default tap"). One pull request, one merge, from
branch `claude/project-thread-w0747l`. Built on R3's branch (PR #260, about to merge: its lamp handles are the pattern
the new handles follow) and moved onto main once R3 lands. R6 (fill light and lit rock) runs at the same time in
`bpe-water`'s look shader and the light map: R5 touches neither.

## Decisions

1. **Chooser words** (`water_mode/chooser.rs::look_page`): "Pick a look and a room to start from. You can change
   everything afterwards: Use a look on the stage swaps the look, and Carve reshapes the course."
2. **No Sound in a Water scene.** `bpe-kit things/scene/mod.rs::root_cards(Water)` is `["Video", "Picture"]`, so the
   Scene settings' Sound card (Tempo, First beat at, Beats in a bar, Beat note) and its jump-bar tab go; the values
   stay in the scene (resolve still gives them). The timeline's **Hits lane** is not drawn in a Water scene
   (`timeline/mod.rs`), and the transport's **speaker button and Listening volume** are not drawn either
   (`transport.rs::controls`). The beat grid in the lanes stays (not asked; noted under Known).
3. **Heat is not offered until heat exists.** `bpe-core ids.rs::SlotId::in_card_list` is false for `SlotId::Heat`:
   the Add card menu doesn't offer it and a saved scene's Heat card loads, is kept, is not shown, and does nothing (as
   now). The Liquid kind keeps `SlotId::Heat` in its `slots`, so old files open without a problem. When heat is built,
   that one line goes.
4. **A Pour's Stops at is the scene's end.** A Pour added by hand (the stage's Pour tool and the tree's Add menu)
   starts with Stops at = the scene's Length (`bpe-kit things/water/mod.rs::start_by_hand`). When the scene's Length
   is changed in the inspector, every Pour whose Stops at was the old Length (within 1 ms) moves to the new one in the
   same undo step (`bpe-kit things/water/mod.rs::pours_follow_end`, called from `inspector/edits.rs` `Edit::SetOwn`
   on the root's `duration` in a Water scene). `PourCard::default()` is not changed: saved scenes and every test
   scene keep 600 s, which plays as "to the end" anyway.
5. **One heading a card.** `inspector/slots.rs::slot_grid` blanks the group of every setting whose group is the
   card's title (`kind.slot_label(slot)`), as `own.rs::root_card` already does for the root's cards. So the Pour card
   shows "Pour" once, the Lamp card "Lamp" once, the Light card "Light" once then its "Quality" heading. This is done
   for every plain card in both modes: the heading repeated the title everywhere.
6. **Names under the Piece palette's swatches** (`piece_tool.rs::strip`): each swatch is a cell `SWATCH_W` wide
   (wide enough for the longest name, about 40 pts) and 30 pts tall: the outline in the top 18 pts and the name in
   10 pt text under it, both in the swatch's ink. The cell is still one button named by the piece (the accessible
   name is unchanged), hover text unchanged.
7. **The tool strip keeps one height.** `stage.rs`: the strip is shown at least **two rows** high (64 pts) for every
   tool, and at this stage width it never shrinks back: `WaterStage.strip_h` becomes the most any tool has needed
   since the width last changed (by more than half a point), with two rows the least. A tool whose controls need
   fewer rows leaves the rest of the strip empty. `strip_rows()` (tests) keeps saying what the tool needs; a new
   `shown_rows()` says what the strip shows. Still never changed while a button is held (as now).
8. **The all-rock message fits the frame.** The words are centred (not justified) and wrap inside the frame less
   16 pts each side (`Label::halign(Center)` in a rect inside `view.seen_rect()`), so they never touch or pass its
   edges. Words unchanged.
9. **Handles on the stage** (new `water_mode/place_handles.rs`, the pattern of R3's `lamp_handles.rs`): with Select
   in hand and one Pour, Drain or Force picked, its handles show; dragging one writes the setting the inspector does
   with `inspector::set_or_key` (a key at the playhead when the setting has keys, else its value). The press that
   takes a handle ends the history's merging (`studio.history.end_merging()`), so the whole drag is one undo step of
   its own. The handles and the marks they sit on read the card **at the playhead with its keys** (new
   `bpe-kit things/water/draft.rs::card_at<T>`; `pour_marks` and `drain_marks` move to it too, so marks and handles
   agree). Each grab keeps the offset between the handle and the press, so a handle drawn at a least size (a narrow
   mouth, a small ring) doesn't jump on the first move.
   - **Pour** (Tap, Rain, Drip, Burst): the **arrow's tip** sets **Aim** (its direction; Shift in 15° steps) and
     **Speed** (its length: `SPEED_PER_PT` = 7.5 px/s a screen point past the marker, so today's 300 px/s draws the
     40 pt arrow it always had; the tip never closer than 12 pts; Speed in steps of 10 px/s, Alt for free). The
     **mouth's two ends** (Tap, Rain) set **Width**: the stream's width is twice the pointer's distance across the
     aim, a Tap's Width being that divided by its Rate (a Rate under 0.001 counts as 1), whole px, at least 1.
     A **Burst's ring** sets **Burst size** (twice its radius).
   - **Fill at the start**: its box's **four corners** set **Fill size**, symmetric about its place (as a Piece's
     size dot), each side snapped to the grid's step with snapping on, at least 4 px.
   - **Drain** (Drain, Leak; not Edge of the course): its **ring** sets **Radius**.
   - **Force**: a Magnet's or Whirlpool's **ring** sets **Reach**; a Wind's **middle arrow's tip** sets **Aim** (Shift
     in 15° steps; a Wind whose Strength is below 0 is drawn blowing the other way, so its tip sets Aim + 180).
   - Order a press is taken in (`solid_edit::select`): a lamp's dot, a place handle's dot, a piece's or wall's
     handle, a marker, a body, the lamp's Reach ring, a place handle's ring. Dots are drawn as the lamp's
     (`DOT` 4.5 pts, taken within 7), rings with the lamp ring's double stroke when their thing is picked.
10. **Pour presets** (new `inspector/water_pour.rs`, shown under a Pour's name like Use a liquid, only for a Tap):
    a row "Flow" with **Drip, Tap, Hose, Waterfall, Flood**. Each sets Width, Speed and Rate on every selected Pour
    (keys at the playhead where keyed), as one undo step of its own (`Edit::PourPreset`, `own_step`). The preset whose
    three numbers the Pour has shows picked. Numbers (`bpe-kit modules/water/places.rs::PourPreset`), flow = Rate x
    Width x Speed, today's tap 12 000 px²/s:

    | Preset | Width | Speed | Rate | Flow |
    | --- | --- | --- | --- | --- |
    | Drip | 8 px | 120 px/s | 1 | 1 / 12 of today's |
    | Tap | 40 | 300 | 1 | today's |
    | Hose | 60 | 800 | 1 | 4 x |
    | Waterfall | 200 | 500 | 1 | 8 x |
    | Flood | 400 | 600 | 1 | 20 x |

    A Pour added by hand starts as **Hose** (with decision 4). The Drip preset is a thin tap that beads on its own; the
    Drip *kind* (one drop at a time) is a different thing and stays. Saved scenes keep their numbers (defaults are not
    changed).

## Files

- `crates/bpe-core/src/ids.rs`: `in_card_list` (Heat).
- `crates/bpe-kit/src/things/scene/mod.rs`: `root_cards(Water)` and its test.
- `crates/bpe-kit/src/modules/water/places.rs`: `PourPreset { Drip, Tap, Hose, Waterfall, Flood }` with `ALL`,
  `title()`, `numbers() -> (width, speed, rate)`, `NEW` (Hose); exported from `modules/water/mod.rs`.
- `crates/bpe-kit/src/things/water/mod.rs`: `start_by_hand(scene, reg, id)` (a Pour: Hose's numbers and Stops at =
  Length; anything else: nothing), `pours_follow_end(scene, reg, old, new)`; tests.
- `crates/bpe-kit/src/things/water/draft.rs`: `pub fn card_at<T: Settings>(scene, resolved, id, time) -> Option<T>`
  (the Main card at the playhead with its keys).
- `crates/bpe-studio/src/water_mode/stage.rs`: strip height (decision 7), all-rock words (8), `place()` calls
  `start_by_hand`, marks at the playhead, a `place_grab` field, `place_handles::paint` beside the lamp's.
- `crates/bpe-studio/src/water_mode/place_handles.rs` (new), `place_tests.rs` (new tests), `mod.rs`.
- `crates/bpe-studio/src/water_mode/solid_edit.rs::select` and `let_go`: the place handles in the press order.
- `crates/bpe-studio/src/water_mode/piece_tool.rs`: named swatches.
- `crates/bpe-studio/src/water_mode/chooser.rs`: words.
- `crates/bpe-studio/src/tree.rs`: `Action::Add` calls `start_by_hand`.
- `crates/bpe-studio/src/timeline/mod.rs`, `transport.rs`: no Hits lane, speaker or volume in Water.
- `crates/bpe-studio/src/inspector/{slots,mod,edits}.rs`, `inspector/water_pour.rs` (new): headings, presets,
  Length moves pours' ends.
- `docs/notes/water.md`: "R5: editor tidy (as built)".

## Not to do

- Don't change `PourCard::default()` or `bpe_kit::add_thing` (every water test scene and golden adds pours that way).
- Don't remove `SlotId::Heat` from the Liquid kind's slots or delete saved Heat cards.
- Don't touch `bpe-water` (R4, R6) or the look and light code (R3, R6). Lamp handles stay R3's.
- No new built-in scenes, no exe build, no screenshots or videos sent unless asked.
- Don't round or snap a handle's value on a frame the pointer hasn't moved (the offset kept at the press makes the
  first frame write what is already there).

## Steps and how each is checked

1. Leftovers 1 to 5 and 8 (words, Sound, Hits, volume, Heat, Stops at, headings, rock words). Tests: inspector
   (`a_water_scenes_settings_show_its_own_cards_and_none_of_the_balls` without Sound; the Liquid test: Heat not
   offered and a loaded Heat card not shown; a Pour shows "Pour" once; Length 20 to 30 moves a pour at 20 and not
   one at 12); kit (`start_by_hand`, `pours_follow_end`, `root_cards`); timeline/transport (no "Hits", "Speaker",
   "Listening volume" in Water; still there in Balls); stage (`ALL_ROCK` label's rect inside the frame).
2. Strip height and piece names. Test: at widths 560 to 1200 every tool shows the same strip height
   (`shown_rows()`), and R2's `the_strip_takes_no_more_rows_than_the_brush_did_before` still passes.
3. Handles. Tests (`place_tests.rs`, the R3 harness): a pour's tip dragged sets Aim and Speed; its mouth sets Width
   (Rate 0.5 doubles it); a keyed Aim gets a key at the playhead; one drag is one undo step (undo once restores
   the pour); a fill's corner sets Fill size; a drain's ring Radius; a magnet's ring Reach; a wind's tip Aim (and
   Aim + 180 with Strength below 0); a click on the picked drain's ring keeps it picked.
4. Presets. Tests: Hose on two selected pours sets both, one own undo step; keyed Width gets a key; the row shows
   only for a Tap; a new pour from the stage is Hose with Stops at the Length.
5. Focused runs: `cargo test -p bpe-studio water_mode inspector timeline transport tree`, `-p bpe-kit` lib tests for
   water and scene, `-p bpe-core ids`; clippy and fmt. A look at the editor under Xvfb (strip, swatches, handles,
   rock words) for my own check only. Then the PR, full CI once, one review, merge.
