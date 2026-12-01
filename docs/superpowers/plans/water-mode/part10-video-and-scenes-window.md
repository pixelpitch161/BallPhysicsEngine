# Water mode part 10: Water clips in a video, and the Scenes window (plan)

> **For agentic workers:** built natively in one thread (Aedan's project rules: one Opus review per part, no
> approval stops after the design, and since 2026-11-27 **one merge per part**: every piece below is built on the
> branch `claude/project-thread-36v00y`, backed up as a git bundle in the project files, and pushed only at the end
> for the one full check, the one review and the merge). Steps use checkbox (`- [ ]`) syntax.

**Goal:** a Water scene is a clip like any other in a video. It can be kept in a video (the Build scene, a file, a
`.ron` dropped in Video mode), laid on the Scenes lane or the On top lane, trimmed, overlapped and transitioned, and
it plays in Video mode's still frame and while playing, and in the video's export, as the scene's own export draws
it: the camera's shot in the scene's look, with its Effects and Grade, following the water. It plays from the
scene's final when the final covers the clip, else from the draft, and the clip shows a small **Draft** tag. A water
clip has no scene sound. Exporting a video makes any missing finals first (or exports with drafts when asked), from
the editor and from the command line. The Scenes window's pictures (posters and preview clips) gain the same Water
path, so a Water scene would preview there from its final or its draft.

**Architecture:** `bpe-cli` gains `water_clip.rs`: a `WaterClip` (one clip's water pictures at a size: the shot at a
water time drawn by the look drawing, from the final's take or a draft run) and a `WaterStore` (what is kept between
pictures on one graphics card: the water and look programs, the finals folder and, in the editor, the draft runs with
restart copies). `arranged.rs`'s clip drawers (`ClipDraw` for the export, `LiveClip` for the editor's player) and
`still_frame` get a Water kind beside the Balls one; the lone-clip readback, compose and overlays are unchanged
because the look drawing finishes through a `bpe_gfx::Renderer` too. The kit makes a Water scene's length its video
length (slow motion and Un-mix) for the video's tidy, and the sound says a Water scene has none. The editor's Video
mode lifts its refusals, finds each kept Water scene's final, tags clips, hides sound settings on water clips and
offers **Make finals and export** in the Export window.

**Tech Stack:** Rust, wgpu (`bpe-water`, `bpe-gfx`), `bpe-kit`, `bpe-sound`, `bpe-cli`, egui 0.37 + kittest
(`bpe-studio`).

**Spec:** `docs/superpowers/specs/2026-11-24-water-mode-design.md` section 7 ("Export", "Video mode"), Parts item 10
(Removing the old Liquid thing is **Later**, Aedan's call), the video spec
`docs/superpowers/specs/2026-11-24-video-arrangement-design.md`. Hand-over:
`/mnt/project-files/ballphysics/water-mode/part9-10-handover.md` ("What part 9 gives part 10", and the part 4, 4b and
5 sections). Notes: `docs/notes/video.md`, `docs/notes/water.md` (parts 8, 9), `docs/notes/library.md` (the Scenes
window).

## Global Constraints

- Balls scenes and Balls videos byte for byte unchanged: no golden or pinned picture moves, and a video of Balls
  clips exports the same bytes as before (its clips still draw every frame from 0, as part 1 of the video work
  made them).
- **A lone Water clip is the scene's own export.** A Water clip alone on screen at the video's size, from offset 0,
  gives the same bytes as the scene's own export (final and draft), because it is drawn by the same code from the
  same moments in the same order. A test pins it.
- Nothing about the water, its takes or its prints changes: a clip reads the take its kept scene finds; a clip's
  scene copy (the video's fps, tempo and backing) has the same print as its kept scene (a test pins it).
- Editor colours only from `style/` tokens; controls named for kittest; no `ComboBox`; no glyphs the default fonts
  lack. Plain words in everything Aedan reads.
- Windows-friendly; no exe built or installed; no demo videos; no built-in scenes made (Aedan's rules).
- Only the tests a piece needs are run while building (project rule); the full suite runs once, in CI, at the end.

## Read first

- `bpe-cli/src/{arranged.rs, water.rs, lib.rs (preview_clip, final_frame, run_up), main.rs}`.
- `bpe-kit/src/video.rs` (`scene_length`, `clip_scene`), `things/water/{make.rs, finals.rs, draft/slow.rs}`.
- `bpe-studio/src/video_mode/{scenes, files, lanes, inspect, hits, still}.rs`, `export_window.rs`,
  `water_mode/{draft, final_job}.rs`, `scenes_window/pictures.rs`, `app/water_tests.rs`.

## What is there today

- `bpe_cli::check_exportable` refuses a Water scene in a video (`NO_WATER_VIDEO_EXPORT`) and `preview_clip` refuses
  one (`NO_WATER_CLIP`); the editor's `video_mode::scenes::keep` refuses it (`NO_WATER_VIDEO`) and a new video from a
  Water scene starts empty.
- `bpe_cli::water` draws a Water scene's moment from a `Source` (`Final { reader, shots, parts }` or `Draft { setup,
  water, field, wet, follow, shots, parts }`) into a `Drawing` (`LookDraw`, stored drops, held wet marks, movers) with
  `draw_moment`; the export (`export_water`) loops the video frames in order; `final_frame` draws one moment.
- The look drawing (`bpe_water::draw::LookDraw`) finishes its picture through its own `bpe_gfx::Renderer` (bloom,
  exposure, Effects, Grade), so its output is a Renderer's output texture, the format compose reads.
- The editor's water draft keeps restart copies every 2 s (`Copies<T>` in `bpe-studio water_mode/draft.rs`).
- `bpe_kit::video::scene_length` is the scene's Length, which for a Water scene is its water seconds, not its
  video's (slow motion and Un-mix make the video longer).

## Design decisions

1. **What a Water clip shows.** At scene frame `n` (the clip's scene copy runs at the video's fps) the clip shows
   water time `τ = speeds.water_time(n / fps)`, drawn exactly as the scene's own export draws that frame: the camera's
   shot (`shot_view_following`, following the water as its source has it), the look at `τ` (`look_of`), its moving
   parts where the take or the draft has them, its wet marks, at the clip's cover size (`cover`, `within`, as a
   Balls clip). The On top lane, transitions and the lone-clip readback treat it as any picture.
2. **Final or draft, per clip.** A clip *is covered* when its kept scene's final (the status `MakeFinal::status`
   finds in the finals folder, on this card) is good for every water frame the clip shows: `status.good_at(floor(R ·
   60))`, where `R = Speeds::reach(fps, first, frames)` is the latest water time among the clip's frames (Un-mix goes
   back and forth, so it is the most, not the last). A covered clip plays from the final; any other from the draft.
   This is decided once per clip when its drawer is made (a final made while the clip plays is used from the next
   picture job on).
3. **The export's choice** (`ExportOptions::water`, as for a scene): **Final** refuses a video with an uncovered
   water clip with `final_missing_in(name)`: "The final of {name} isn't made for its clip yet: make it first, or
   export with drafts."; **MakeFinal** makes each kept Water scene's missing final first (in the order of their first
   clip, each scene once), then exports from the finals; **Draft** plays each clip from its final when covered and
   from its draft otherwise (what the editor shows). The command line defaults to MakeFinal for a video too
   (`--draft` for drafts, `--finals DIR`). The editor's Export window: Export (all covered), else **Make finals and
   export** and **Export with drafts**.
4. **A draft clip leaves Un-mix out**, as the scene's draft export does (the draft plays forwards only): its frames'
   water times come from `speeds.without_unmix()`, held at the Length once past it. Its clip still has the scene's
   video length (the final's), so a draft clip shows its last moment at its end where the final would go back.
5. **Run-up.** The Balls clips are untouched (the export draws every frame from 0; the editor the quick run-up). A
   water clip from the final is read at any moment, so it draws only the frames its look's Effects remember before
   its first frame (the quick run-up's rule: `bpe_gfx::Frame { effects, .. }.memory()` of the look at the earliest
   frame it could need, at most `MAX_MEMORY` before), in the export too: reading a take from 0 to a late offset would
   cost the whole take for nothing the picture shows. A draft clip steps its water from 0 to its first frame (physics
   only) and draws the same remembered frames. So from offset 0 both are exact.
6. **What the editor keeps.** Video mode's still-frame thread keeps one `WaterStore` for its whole life: the water
   and look programs for its card (made once, not per picture), the finals folder, and up to `DRAFTS_KEPT` (3) draft
   runs by their setup's print, each with restart copies every 2 s (`COPY_EVERY` 120 frames) within `COPIES_MOST`
   (512 MB on the card, the editor's own draft allows 1 GB). A still frame or a player borrows a run and gives it back,
   so scrubbing a draft clip costs at most 2 s of draft water after the first look, and Play starts from where the
   still frame left the run. Two clips of the same scene on screen at once (a transition between them) borrow one
   run each: the second makes its own, so neither steps the other back and forth. `Copies<T>` moves from
   `bpe-studio water_mode/draft.rs` to `bpe_water::copies` so both use it. The export keeps no copies (it only goes
   forwards).
7. **Sound.** A Water scene has no sound (`bpe_sound::has_sound` says false for one), so its clip is silent in the
   mix and the take, the Scene sound lane shows no hits for it (the hits thread doesn't run a Water scene), and its
   clip inspector hides Level, Pan, Follow video tempo and Scene song (their values stay as they were, unused), with
   one line saying why.
8. **The clip's length.** `bpe_kit::video::scene_length` of a Water scene is its video's length
   (`Speeds::video_length(Length)`), so the tidy, the Scenes list, the kept scene inspector, a new clip and a new video
   from the scene all see the seconds the clip can play.
9. **The Draft tag and the finals the editor sees.** `VideoSession.finals: VideoFinals` finds each kept Water scene's
   final (status and speeds, by its kept id) on every video edit and at most once a second while Video mode shows
   (a final made in Build mode, or by Edit scene, is seen within a second of coming back), and each clip's coverage.
   The Scenes and On top lanes paint a small "Draft" pill at the right end of an uncovered water clip (when it is
   wide enough), the clip inspector says which it plays, and the kept scene inspector says what its final is.
10. **The Export window for a video** with water clips gets a FINALS section: one line a Water scene that a clip plays
    ("{name}: made" / "{name}: not made yet" / "{name}: made up to m:ss"), then the buttons of decision 3. Pressed,
    Make finals and export runs on the export's own thread (its own card device, as every export), makes each missing
    final in turn (`MakeFinal::make`, Cancel stops it and keeps the whole chunks, as the scene's make), showing "Making
    the final of {name} ({i} of {n}): N %", then exports. The finals folder is the editor's (`finals_folder()`).
11. **Course too big for the card.** A water clip whose course the card can't hold at its draft's detail says so
    (`DRAFT_TOO_BIG`) in the still frame's line and the export's failure; a final was made on this card, so it fits.
12. **The Scenes window's Water path.** Posters come from `bpe_cli::poster` (a Balls scene: `final_frame` unbaked, as
    now; a Water scene: its final's moment when made, else its draft's) and preview clips from `preview_clip`, which
    draws a Water scene's first seconds from its final when covered, else its draft. No Water built-in scene is
    added (Aedan's rule: never make built-in scenes unless he asks), so in the window today this path waits for one;
    the window itself works from a Water scene (opening a built-in from one opens it as a Balls scene, the draft and
    any make stopped). Tested in `bpe-cli` and in the studio.
13. **Edit scene** on a water clip opens its kept scene in Build mode on the Water stage (as any Water scene opens),
    where Make final makes the take the clip then finds; Back to video puts it back. Nothing new is needed but a test.
14. **Words.** `NO_WATER_VIDEO`, `NO_WATER_VIDEO_EXPORT`, `NO_WATER_CLIP` and `check_exportable` go; Video mode's
    `keep` keeps a Water scene with the same status line as any scene.

## Things not to do

- Don't change how Balls clips draw (from 0 in the export), the compose pass, the mix's fades or the sound of Balls
  clips.
- Don't remove the old Liquid thing (Later, Aedan's call). Don't add Water built-in scenes or demo videos.
- Don't make finals from the UI thread, nor from the still-frame thread (only the Export window's job makes them).
- Don't let a clip's scene copy change a Water scene's physics (fps, tempo and backing are not in the print).
- Don't read `Finals::find` every UI frame (it reads every take's head): once an edit, else at most once a second.

## Pieces

### 10a. Groundwork in the kit, the sound and the water crate

- [x] `bpe_water::copies::Copies<T>` (moved from `bpe-studio water_mode/draft.rs` with its test, `frames()` public);
  the studio's draft uses it from there.
- [x] `LookDraw::renderer(&self) -> Option<&bpe_gfx::Renderer>` (the finish's renderer once a picture is drawn).
- [x] `Speeds::reach(&self, fps, first, frames) -> f64` (the latest water time among video frames
  `first..first+frames` at `fps`) in `draft/slow.rs`, with a unit test (real time, half speed, Un-mix).
- [x] `bpe_kit::video::scene_length`: a Water scene's video length. Unit test: half Speed doubles it; a Balls scene
  unchanged.
- [x] `bpe_sound::has_sound` false for a Water scene; `video_mix` test `a_water_clip_is_silent`.
- [x] Kit test `a_clips_scene_copy_finds_its_kept_scenes_final`: `MakeFinal::of(clip_scene(..)).print()` equals the
  kept scene's, with the video at another fps and tempo.

### 10b. Water clips in `bpe-cli`

- [x] `water.rs`: `Source::Draft(Box<DraftRun>)` where `DraftRun { setup, water, field, wet, follow, parts, copies:
  Option<Copies<Water>>, gpu }` has `to_frame(k, stop)` (going back from the newest copy at or before `k` when it
  keeps copies, else from the start); `Drawing`, `Source`, `draw_moment` and `final_status` become `pub(crate)`;
  `water_frames(device, queue, scene, kit, options, layout, each)` is the export's frame loop (pub, so the tests
  compare a clip with the scene's own frames), `export_water` uses it.
- [x] `water_clip.rs`: `WaterStore { gpu, look, finals, drafts, copies }` (`WaterStore::new(finals)` for the export,
  `WaterStore::keeping(finals)` for the editor), `WaterClip::new(device, queue, scene, kit, size, fps, choice,
  store) -> anyhow::Result<WaterClip>` (`ClipChoice { Covered, Draft }` decided by `clip_covered`), `draw(n)`,
  `advance(n)`, `run_up_from(first) -> u32`, `renderer()`, `on_final()`, `give_back(store)`; `final_missing_in`;
  `poster(..)`; `clip_covered(status, speeds, fps, first, frames)`.
- [x] `arranged.rs`: `ClipDraw` and `LiveClip` hold a `Kind { Balls { maker, renderer, bake }, Water(Box<WaterClip>)
  }`; `ClipDraw::new` and the player's `live_clip` return `anyhow::Result`; `still_frame(.., store)`;
  `Player::new(.., store)` gives its draft runs back when dropped; `arranged_frames(.., water: &WaterPlan, ..)`;
  `water_plan(device, queue, video, kit, options, making) -> anyhow::Result<WaterPlan>` (decision 3: covered kept
  scenes, refusals, makes); `export_arranged` and `export_arranged_making` (the editor's making callback).
- [x] `lib.rs`: `preview_clip` Water path; `poster`; `check_exportable`, `NO_WATER_VIDEO_EXPORT`, `NO_WATER_CLIP`
  gone; `main.rs`: a video takes `--draft` and `--finals`, prints "making the final of {name}: N %".
- [x] Tests `bpe-cli/tests/water_clips.rs` (small 270 x 480 Coarse scenes, as `water_export.rs`):
  `a_lone_water_clip_is_the_scenes_own_export` (final and draft), `an_offset_water_clip_starts_there`,
  `a_video_without_a_final_says_which_scene_and_makes_it`, `the_still_frame_and_the_player_draw_water_as_the_export`
  (draft, going back through a copy), `a_water_clip_on_top_of_a_balls_clip` (draws, not black where it is),
  `preview_clip_and_poster_of_a_water_scene`, `the_command_line_renders_a_video_with_a_water_scene` (ffmpeg); the
  lib test `a_video_with_a_water_scene_is_still_refused` goes. An ignored `full_size_water_clip_stills` writes a 1080 x
  1920 still of a crossfade into a water clip and a water clip on top (`LOOK_OUT`), for the look check.

### 10c. Video mode

- [x] `scenes::keep` and `files::new_video` take Water scenes (the `NO_WATER_VIDEO` lines go); `water_tests.rs`'s
  `a_water_scene_cannot_go_in_a_video` becomes `a_water_scene_goes_in_a_video`.
- [x] `video_mode/finals.rs`: `VideoFinals { found: BTreeMap<KeptId, KeptFinal>, clips: BTreeMap<ClipId, bool>, .. }`,
  `refresh(video, revision, kit, finals, now)`, `covered(clip) -> Option<bool>` (None for a Balls clip),
  `scene(kept) -> Option<&KeptFinal>`, `rows(video) -> Vec<FinalRow>` for the Export window; refreshed from
  `Studio::video_tick` and when Video mode is entered.
- [x] `lanes.rs`: the Draft pill on uncovered water clips (both lanes).
- [x] `inspect.rs`: a water clip hides the four sound rows and says "A Water scene has no sound." and which it plays;
  the kept scene inspector's Final line for a Water scene.
- [x] `hits.rs`: a Water scene's clip gets no hits (not run).
- [x] `still.rs`: the worker keeps a `WaterStore::keeping(finals_folder())` and passes it to `still_frame` and the
  player.
- [x] `export_window.rs`: `VideoWater` rows and buttons, `Job.making`, the export's making callback.
- [x] `scenes_window/pictures.rs`: posters through `bpe_cli::poster`.
- [x] Tests (`video_mode/tests.rs`, `app/water_tests.rs`, `scenes_window/tests.rs`): keeping a Water scene and a new
  video from one; `VideoFinals` before and after a final is made (a made final on `test_device`); the Draft tag's
  coverage; the water clip inspector's rows; no hits for a water clip; the Export window's buttons and making line;
  Edit scene on a water clip and Back; a still frame of a video with a water clip arrives; opening a built-in from
  a Water scene.

### 10d. Notes, checks, merge

- [x] `docs/notes/water.md` "Part 10 (as built)", `docs/notes/video.md` a "Water clips" section, `docs/notes/library.md`
  the Scenes window's Water path; this plan's "As built".
- [x] Focused tests while building; the look check (the ignored still test) looked at; then push, the full CI, one
  Opus review, fixes, the merge; project memory and the coordinator (there is no next water part).

## How each piece is checked

| Piece | Check | Passing looks like |
| --- | --- | --- |
| 10a | `cargo test -p bpe-water --lib copies`, `-p bpe-kit --lib video:: things::water::draft::slow`, `-p bpe-sound --lib video_mix` | green; no golden touched |
| 10b | `cargo test --release -p bpe-cli --test water_clips --test water_export --test arranged --test preview_clip` | lone clip bytes equal the scene's own; Balls videos as before |
| 10c | `cargo test -p bpe-studio video_mode:: water_tests scenes_window export_window` | green |
| all | `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all` | clean |

## As built

Built as planned, in one branch and one pull request. Where it differs from the pieces above:

- **Names**: `ClipChoice { Covered, Draft }` is `ClipFrom { Final, Draft }`; `clip_covered` is `covers`; `on_final()` is
  `from()`; `water_frames(..)` is `WaterFrames::prepare(..)` then `run(..)` (the scene export uses it too); the poster is
  `bpe_cli::poster` beside `water_clip::still`. `Source::Draft` holds `{ run: Box<DraftRun>, shots, parts }`, and
  `DraftRun::to_frame` is `run_to` (clippy's naming rule).
- **The player's run-up of a draft clip** runs the water straight to the first frame it draws with a deadline
  (`DraftRun::toward`, `WaterClip::advance_until`), so a run taken back from the store starts from its nearest copy
  rather than from frame 0; skipping a frame (the editor fell behind) leaves a draft's water to run on at its next
  picture. `Player::passed` gives an ended clip's draft run back to the store, and so does dropping the player.
- **The editor's finals folder**: `VideoFinals` and the still frame's store use the editor's own folder
  (`water_final.finals`, passed to the still frame's thread as `Still.finals`), and the Export window's video gets it
  in `Subject::Video { water, finals, .. }`, so tests with a folder of their own see their own finals.
- **The Export window** (`video_water_buttons`, `video_water_rows`, `Job.making`): FINALS lists each Water scene as
  "Made" or "Not made for its clips yet"; **Make finals and export** and **Export with drafts** until every clip is
  covered, then **Export** (from the finals); while making, "Making the final of {name} ({i} of {n}): N %" with Cancel.
  `WaterSource` is `Copy` now.
- **The command line** with a video takes `--draft` (each clip its final where made, else its draft) and `--finals`, and
  makes the missing finals by default.
- **Tests**: the lone-clip and offset-clip checks and the missing-final check are one test
  (`a_water_clip_draws_as_its_scenes_own_export`, so the final is made once); the studio's water clip tests sit in
  `app/final_tests.rs` beside the part 8 ones (they make a final there with its helpers).
- **After the review** (eight fixes, one push): a still frame gives its draft runs back whether it was made or
  stopped; with Un-mix, coverage counts the frames an Effect's run-up draws before the clip; `water_plan` looks only
  at the frames exported (`--frames`); a Water clip's error isn't retried on the CPU encoder (`water_trouble`); the
  follow shot of a run gone back to a copy reads the summary only to the water's frame; `VideoFinals::refresh` waits
  250 ms after a change, skips clip drags and reports when coverage changes, and the still frame is then drawn again;
  the export's time left counts from when its finals were made.
