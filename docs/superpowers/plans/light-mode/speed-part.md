# Light mode, speed part: a faster light engine (implementation plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task
> (Aedan chose "Speed up the engine first" on 2026-12-02 18:35Z; project rule: no approval stops, one pull request and
> one merge for the part). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** bring part 1's engine (`crates/bpe-light`, PR #270) as close as it will go to the spec's three speed targets
on the RX 9070 XT, without changing what the pictures show: Draft at 30 frames a second at 540 x 960, a clean
full-size Final Lighthouse in under 5 s, and a 30 s moving video at Best in under 30 minutes.

**Where part 1 stood** (`docs/notes/light.md`, "Against the targets"): Lighthouse Draft 152 ms, Final 58 s, Best
14.9 s a frame (7.5 hours for 1,800 frames).

**Hand-over:** `/mnt/project-files/ballphysics/light-mode/speed-handover.md`. **Spec:**
`docs/superpowers/specs/2026-11-26-light-mode-design.md` (section 2, "Risks"). Part 2 (`part-2-handover.md`) starts
when this part merges.

## What the measurements showed (before any change)

Card profiles through the temporary harness part `profile` (`tests/card_look.rs`), run 1 on part 1's code:

- Tracing was about 80% of the time and filling 20%.
- A batch's tracing takes about **12 µs times the work of its slowest root** (work: a path step or a record), however
  many roots the batch holds: one thread alone is slow (each step waits on memory), and the card was far from full.
  Batches were capped at 1,024 roots at full size, so most of the card sat idle.
- In the Lighthouse the slowest root does about 30 times the average root's work (light trapped in the ring of prisms
  splits into hundreds of thin strips), so every batch waited on a handful of threads.
- One Lighthouse sample at full size wrote 215 million pixels over 40 million pixels of strip area: each sub-line was
  its own walk across the strip, about five writes for every pixel covered.
- Of a Lighthouse root's tracing, 62% re-traced paths from the light: a task (a half, a reflected branch, a lane)
  replays its parent's path from the light to where it was made. Reflected branches were 40 of those 62 points.
- A strip reflected at dispersive glass split into four lane tasks although every wavelength reflects the same way.

Grain at stage size, 16 samples (two seeds' difference): rms 2.72, 99.9th percentile 26.9. Spreading the four sample
numbers together (a four-dimensional Kronecker sequence) keeps rms (2.76) and cuts the 99.9th percentile to 18.4.

## Decisions (each prototyped and measured first)

1. **Strip fill in columns.** When a record's first and last sub-lines walk the same axis, the fill pass takes all
   its sub-lines as one record: one thread a column (or row) steps through the sub-lines in order and adds up two
   cells at a time, writing each pixel once per record. Otherwise the old walk per sub-line stays. 215 M pixel writes
   a sample become 52 M. Dither: each written pixel's own hash of the record seed, column and row.
2. **Records of 20 plain words.** Kind and k, seed, j0/j1, share, four points, start colours of both edges and a keep
   each (haze thins every wavelength alike, so an end colour is its start times one number). Slots come from one
   atomic counter; the words are plain stores. A record's light is the same numbers as before.
3. **Reflected strips keep their lanes.** At dispersive glass a reflected branch carries all four lanes, each with its
   own Fresnel share (`lane_reflectance`); only passing light splits into lanes.
4. **Exact starting light per lane.** `init_path` sets `start` to one lane's light times the lanes kept, and
   `set_mask` scales `start` to the lanes kept, so a strip keeping one lane of four has the roulette floor of a strip
   traced with that lane from the light (part 1's hero lane kept the four-lane start, a floor four times too high).
5. **Saved reflected strips.** A reflected branch made at clear glass saves its three paths, already reflected, in one
   of eight per-thread slots (`g_cp`, floats; `g_cpu`, whole numbers kept apart so they are never flushed as
   denormals) and goes on from them instead of re-tracing from the light. All slots taken: it re-traces as before.
   Matches re-tracing to the last bit on the prism and the RGB lasers, and to rounding (1,309 words of 777,600, at
   most 3 in a million) on the Lighthouse. Cuts a Lighthouse root's work by about a third.
6. **Tasks handed on (relay passes).** A thread that has done `HAND_ON` (64; card profile 5: Draft 51 ms at 64,
   61 at 128, 68 at 256, 88 at 512) work and has two or more tasks waiting
   writes them all out after the records and stops; a relay pass then runs each on a thread of its own, and so on.
   A handed-on task carries its root, the task, the work and lane-task counts so far (so the budgets count along each
   branch: a root under them does the same work to the unit, one that reaches them may do more, bounded by the room),
   a seed sequence of its own, its saved strip and its hand-on count
   (`HAND_ON_DEPTH` 48 at most, then it finishes on its thread). On the software card the slowest thread's work in a
   Draft batch falls from 9,853 to about 2,000 (the sum of each relay pass's slowest thread). Relay passes go in rounds
   of eight per submit (the window and workgroups are worked out on the card, `relay_main`, and copied to a separate
   dispatch buffer); the processor reads the counters once a round.
7. **Bigger batches.** The record room comes from the device's storage binding limit (up to 2^21 records, and one
   handed-on task's room for every eight records). Batches double while tracing takes under 150 ms, halve above
   300 ms, and stay under half the room at the records and hand-ons per root just seen; a batch that overflows is sent
   again in halves. Records per root are bounded by the work budget, far below the room, so part 1's "rounds" for a
   single root with too many records go.
8. **Poses in the tables.** Pose keys move into the shared `tables` array (`pose_base`), freeing a storage binding
   (wgpu allows eight a stage).
9. **Samples: part 1's sequence kept.** A four-dimensional Kronecker sequence (wavelength offset, moment and disc
   point together) cut the Lighthouse's worst grain (99.9th percentile 26.9 to 18.4 at stage size) but more than
   doubled the lamp in a tank's (rms 0.83 to 2.01 at 16 samples), so it was dropped. With part 1's sequence the
   software card's grain matches part 1's (lamp in a tank 0.84, Lighthouse 2.37, RGB lasers 37.2 at 16 samples).

Not done, and why: more slices (a narrower slice doesn't shorten the slowest root, and every root re-traces its
start: work rose with slices on both cards); a lower Draft picture size (would change what Draft shows); fewer
branches or an earlier roulette (both change the picture: roulette off was 6x slower but less grainy, a sign the
light is right and only the speed is the issue).

## Rules kept

- The same frame twice is the same to the last bit (`same_frame_twice_is_the_same_to_the_last_bit`). The picture
  never depends on the batches (new test below).
- The exact-tracer comparisons in `tests/pictures.rs` pass at their part 1 tolerances.
- No thread keeps the card busy for long: the work budget (`ROOT_WORK_SPLIT`, `ROOT_WORK_MOST`) stays on every thread,
  a handed-on task inherits its thread's counts, and a relay pass's thread hands on again after `HAND_ON` work while
  two or more tasks wait. A batch that overflows the room is sent again in halves; a lone root, with hand-ons off.
- Never read environment variables in the library (the profile and variant hooks go before the merge).

## Tasks

### Task 1: make the prototypes permanent

Files: `crates/bpe-light/src/trace/{strips,deposit,fill,path,params,geom}.wgsl`, `src/engine.rs`, `src/pack.rs`.

- [ ] Remove the variant flags (`P.pad4` bits 1, 2, 4, 8, 16, 32, 64, 256): saved strips and hand-ons always on,
      part 1's samples, roulette and fixed-sample debug paths gone.
- [ ] Replace `pad4` with `options`: bit 0 turns saved strips off, bit 1 turns hand-ons off, set only through
      `#[doc(hidden)] LightEngine::set_options` for the tests that compare them.
- [ ] Remove the measuring code: `P.profile` and its counters in `fill.wgsl`, `path.wgsl`, `strips.wgsl`;
      `profile_records`; `BPE_LIGHT_*` environment reads; `set_record_room`.
- [ ] `DrawStats` gains `records` and `handed_on` (from the counters the processor already reads).
- [ ] Doc comments describe what is built (no "prototype", no "TEMPORARY").

Verify: `cargo build -p bpe-light`, `cargo clippy -p bpe-light --all-targets -- -D warnings`, no `pad4`, `profile`,
`BPE_LIGHT` left in `crates/bpe-light/src` (grep).

### Task 2: tests for the new invariants

File: `crates/bpe-light/tests/pictures.rs`.

- [ ] `the_picture_does_not_depend_on_the_batches`: Lighthouse at 270 x 480, 2 samples, default batches versus
      `set_batch_roots(Some(64))`: raw sums equal to the last bit.
- [ ] `handing_work_on_and_saved_strips_keep_the_picture`: the same frame with each turned off and on;
      `handed_on > 0` when on and the slowest thread's work larger when off; total light within 1e-6 and no pixel off
      by more than 1e-4 of the brightest (only record seeds and rounding differ).

Verify: both pass on the software card; the existing six picture tests pass unchanged.

### Task 3: the whole Light test set and the probe tests

- [ ] `cargo test -p bpe-light -- --test-threads=2` (debug) and the release picture tests.
- [ ] Remove `tests/speed_probe.rs` (its checks became Task 2's tests).
- [ ] Grain against part 1 on the software card (main in a worktree, Lighthouse, lamp in a tank, RGB lasers at
      540 x 960, 16 samples): within a few percent.

### Task 4: one speed table on the card (milestone)

- [ ] The temporary workflow `light-look.yml` runs `card_look`'s `measure` part (Lighthouse Draft, Good, Best, Final;
      the other scenes) and `film` part estimate, plus `pictures` for a look.
- [ ] Tell the Sand thread before and after.

Verify: numbers into `docs/notes/light.md`; pictures looked at full size (no new seams, banding or holes).

### Task 5: notes, tidy, pull request

- [ ] `docs/notes/light.md`: "As built: speed part" (decisions above with the measured table, against the targets,
      what is left), and part 2's notes updated (`draw` now relays; `DrawStats` fields).
- [ ] Remove `.github/workflows/light-look.yml`, `crates/bpe-light/speed-run.txt`, `card_look`'s `profile` part.
- [ ] `cargo fmt --all`, clippy, draft pull request (assignee and review request: pixelpitch161), the picture check on
      the card (drawing changed), review, merge when every check is green.
