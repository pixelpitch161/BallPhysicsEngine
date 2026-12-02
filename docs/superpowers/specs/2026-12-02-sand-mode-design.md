# Sand mode, the first build: real grains, from extremely fine to rocky (design)

Date: 2026-12-02. Status: **waiting for Aedan's yes**. Nothing is built from this until he approves it.

This is the design for the first Sand build. It comes after two rounds of ideas (round 1
https://claude.ai/artifact/AgTCDekL7NrQqmsFLksxuK, round 2 "Falling Sand" https://claude.ai/artifact/DBt1axweZt2a7tzjgmFRw3,
picks in that page's database) and a tuning sketch of the engine chosen here:

- **Sand Feel** https://claude.ai/artifact/MwbvdDL3yaCs7NrjwFXR8s. Source in `/mnt/project-files/ballphysics/new-modes/
  sand-feel-src/` (`dem.js` is the engine, `feel.js` the three setups, `page3.src.html` the page, `build3.py` joins
  them). Aedan's saved feels are in the page's database, collection `feels` (fields `name`, `note`, `setup`,
  `colour`, `slope`, and `feel` with `size`, `mix`, `corners`, `grip`, `roll`, `bounce`, `rate`, each 0 to 1 or the
  knob's own range). **The builder reads them before planning**: they are the starting settings and the presets.
  (None were saved when this design was written; section 1 says what happens to them.)

## Intent

Aedan wants videos of sand pouring by itself that are deeply satisfying to watch, with colour that changes as the
sand piles up, like the This is Sand website (thisissand.com: the colour of the pour drifts slowly, so a pile builds
up in bands).

- 2026-11-26 22:30Z: "I will mostly be focusing on falling sand. The hourglass and pouring sand examples are good. A
  friend showed me a website some time ago where all you do is place sand and as it piles up, the color of the grains
  changed. That kind of interesting visual is what I'm look for (along with very polished and satisfying sand
  physics)." 22:35Z: "The site was called thisissand".
- 2026-12-02 00:39Z: "Most likely sand pouring by itself. The main priority to start is to have the sand physics be
  as good as possible. Ranging from having sand be extremely fine to rocky and grainy."
- 2026-12-02 00:53Z: "Water is currently implementing a way for the editor to automatically build the final while the
  editor is quiet, so that the draft can play the final physics wherever it's been built - if it helps to know that
  for when building starts". That is Water fix R1 ("the draft is the final", draft PR #258, design
  `2026-12-01-water-review-fixes-design.md`, R1).
- His standing way of working, from Army (2026-12-01): a very basic version first, tuned, built for him to test, then
  one system at a time. **My reading**: that applies to every new mode, so this design is only the first build, and
  everything else is listed under "Later" to come one at a time after he has tested it.

## What Aedan picked on the round 2 page (relevant here)

- **Yes**: drifting colour (b-drift), colour by depth (b-burial), real grains on the card (eng-grains); polish: fine
  grains, skittering grains, stream, dust, slow motion, still sand, sound, sunlit; videos: hourglass, bottle,
  cascade, drain, landscape, letters; ways to pour: spouts, drain, tilt, shapes, by hand; colour rules: age, height,
  heat, landed, marble, moving, spouts, trails, weight.
- **No**: avalanches that paint new colours (b-avalanche), real grains vs pixel sand side by side (b-compare), bursts,
  splash, close-up. So nothing is exaggerated or added for show: craters, slides and bounces are only what the grains
  do by themselves.
- This first build takes from these only what the physics needs to be judged: spouts, a fill, the stream, slow
  motion, still sand, drifting colour. The rest is under "Later".

## Goals

1. **Sand physics as good as it can be**, at every grain size from extremely fine (a grain about one pixel wide in a
   1080 x 1920 video) to rocky (grains up to about a tenth of the screen's width), and mixes of sizes.
2. Real behaviour with nothing scripted: heaps that stand at their own slope (dry sand about 30 to 35 degrees, broken
   rock up to about 40), slides that start and stop by themselves, a steady trickle through an hourglass however
   full it is, grains that skitter and bounce, rocks that lock together, and big grains that sort themselves from
   small ones as a mixed pile builds.
3. Sand that pours by itself: spouts and a fill at the start, in a course of walls, funnels, steps and basins.
4. The pour's colour drifts, so piles build up in bands (This is Sand).
5. Aedan can test it in the editor, with the final physics played wherever it has been made, as Water's R1 does.

## Non-goals for the first build

Export to video and Video mode, sound, light and lamps, Effects and Grade on a Sand scene, wet or sticky sand,
moving or turning parts (an hourglass that flips), pouring by hand, colour rules other than drift, dust and mist,
sand meeting water or balls, more than one screen, a moving camera, built-in Sand scenes. Each is a later part.

## Anti-goals

- Sand that looks like a liquid, jelly or pixels: grains that squash into each other, heaps that slowly slump flat,
  piles at a fixed 45 degrees, a pile that shimmers or crawls when it should be still.
- Anything scripted or faked for show: no added bursts, no painted avalanches, no grains steered to look good.
- A preview that lies: what plays in the editor must be the same physics the final uses (bigger grains in a draft
  are allowed and labelled, different rules are not).
- Fine sand that is only fine by name: if a "1 px" grain shimmers, flickers or is drawn as noise, it fails.

## Constraints from the project

- Rust and wgpu; exes cross-built for Windows; the owner runs `bin\ball-studio.exe` and never runs commands.
- A scene is one kind (`bpe-core/src/sim.rs`, `SimKind`): Balls, Water, and Army (being added by Army part B). Sand
  becomes one more kind.
- Physics on the graphics card follows Water's rule (`docs/notes/water.md`, C1): **same card, same result**. Sums
  are in a fixed order or whole numbers, so a run repeats exactly on the same card, driver and program version,
  which lets a final be remade from a restart point with no seam. It does not have to match across cards.
- CPU physics code never uses the platform's maths (`bpe_core::maths`).
- Superpowers workflow; one pull request and one merge a part; notes in `docs/notes/sand.md`; full-size look check
  for anything drawn; timings on the owner's RX 9070 XT; no exe built or installed unless he asks in the project chat.
- Balls goldens and pinned pictures do not change. Water and Army do not change behaviour.

## Approaches considered

1. **Every grain a hard stone (DEM, the method engineers use for sand and gravel). (My call, told to Aedan
   2026-12-02, he can object.)** Each grain is a rigid body that spins. Grains touch through stiff springs
   with damping (bounce), a sideways spring that holds until it slips (true static friction, so a heap stands
   still forever), and rolling resistance. Round grains are one circle; grains with corners are a few circles stuck
   together. Everything in Goal 2 comes out of it by itself. It costs many small steps a frame, so extremely fine
   sand is made in the background like Water's final; coarse sand and rocks play live. The tuning sketch is this
   method.
2. **Soft grains (position-based, the round 1 and 2 sketches).** Fast and stable with big steps, but grains are a
   little squishy, heaps need tricks to stand, static friction is approximate (piles creep), and corners do not
   lock, so rocky sand looks wrong. It fails Goal 1.
3. **Sand as a flowing material (MPM).** Beautiful smooth pours of very fine sand, but there are no single grains, so
   nothing can be grainy, rocky, bouncy or sorted by size. It fails Goal 1 at the coarse end.
4. **Pixel sand (cells, like This is Sand itself).** Very fast but blocky, heaps at fixed angles, no bounce. Aedan
   said no to the side-by-side with real grains, and it fails Goal 1.

## The design

### 1. The scene

- `SimKind` gains `Sand`. The chooser gets a **Sand** tile, which opens an empty one-screen Sand scene: a floor, two
  side walls and one spout pouring Beach sand at its true size (3 px), so pressing Play shows sand at once, as a
  draft with bigger grains until the final is made (**my call**; if Aedan saves a feel he marks as his favourite,
  it replaces Beach sand here). The toolbar shows a **Sand scene** chip.
- The scene file format goes up by one so older programs refuse a Sand scene cleanly; older files still open.
- Things in a Sand scene, each owning its settings as everywhere in the project:

| Thing | What it is | Cards and settings |
| --- | --- | --- |
| Scene settings (root) | The world | Video and Picture as in Water; **Sand world**: Gravity (default the sketch's, 4,200 px/s² at 1080 wide), Speed (slow motion, as Water's), Draft (Auto or a fixed draft grain size, see 3), Back (the colour behind the sand) |
| Camera | One fixed screen | as in Water, no follow |
| Course | The solids | Water's course, unchanged: rock carving, Pieces and Walls (fixed only) |
| Sand | One kind of sand; a scene can have several | **Grains**: Grain size, Size mix, Corners. **Feel**: Grip, Rolling, Bounce. **Colour**: Natural, or a palette and Drift (how fast the pour's colour moves along it) |
| Spout | Where sand pours in | which Sand, place, Width, Rate, Speed, Aim, Start, Stop |
| Fill | Sand already there at the start, settled | which Sand, a box or a drawn area, how full |
| Folder | Grouping | none |

- **What the knobs mean** (the sketch's knobs, carried over with the same names and ranges so Aedan's tuned values
  move straight across):
  - **Grain size**, 1 px to about 100 px at 1080 wide, on a log scale. **The names mean what they say on the real
    screen** (**my call**, after the reviewer pointed out that the sketch's names sit on a 360 px wide box, so its
    "Extremely fine" is 9.6 px at 1080): Extremely fine 1 to 1.5 px, Fine sand 1.5 to 2.5, Sand 2.5 to 4, Coarse
    sand 4 to 7, Grit 7 to 12, Gravel 12 to 30, Rocky 30 and up.
  - **A feel Aedan saved in the sketch keeps the size he saw**: its pixel size times 3 (the sketch's whole range,
    3.2 to 28 px, becomes 9.6 to 84 px, inside the real knob), with its Grip, Rolling, Bounce, Size mix and Corners
    unchanged, and its own name. What he tuned by eye is what he gets.
  - **Size mix**: sizes spread on a log scale up to 2.2² ≈ 4.8 times apart at the top of the sketch's knob; the real
    knob reaches 10 times apart (sand with pebbles in it).
  - **Corners**: round, rounded, angular, jagged (the sketch's shapes, section 2).
  - **Grip** (sliding friction, 0.1 to 1.0), **Rolling** (rolling resistance, 0 to 0.6), **Bounce** (0.02 to 0.85).
    These are the physical numbers themselves, so the same value means the same thing at every grain size.
  - Walls grip with the sand's own Grip (as in the sketch; **my call**).
- The presets of the sketch are offered as "Start from" choices on the Sand thing, at the sizes their names say and
  with the sketch's Grip, Rolling, Bounce, Size mix and Corners: Extremely fine 1 px, Fine sand 2 px, Beach sand
  3 px, Coarse sand 5 px, Gravel 18 px, Rocky 45 px, Sand with pebbles 3 px with pebbles up to 10 times bigger.
  Aedan's saved feels are added beside them under their own names (**my call**).
- Keyframes work on Spout and Fill settings and on Gravity. Follow sound, light and health and Vary are not offered.
- The core refuses things and cards of the wrong scene kind, as it does for Water.

### 2. The sand engine (`bpe-sand`)

A new crate after `bpe-gfx` and before `bpe-kit`, on the graphics card like `bpe-water`, reusing what can be shared
(device helpers, the solid field, the clock's pattern, the take folder and budget). The plan decides whether shared
pieces of `bpe-water` move to a common place or are used from it (**left to the builder**).

**Grains.** A grain is a rigid body: place, speed, angle, spin, its Sand, its shape, its size, its colour level and
whether it sleeps. Its shape is one of a table of shapes made once per Sand (the sketch makes 32): either one circle
or a clump of circles.

- **Corners** follow the sketch's `makeShape`: corner circles at the corners of a random polygon of 3 to 5 sides
  (smaller circles for sharper corners), a circle in the middle of each long side so sides are flat enough that
  other grains can't nestle into them, and a middle circle; mass and turning weight from the union; the outline drawn
  is the convex hull of the circles, so the picture is exactly what the physics feels.
- **Grains under about 3 px are one circle whatever Corners says**, and their corners become extra rolling
  resistance, because a corner on a grain that small can't be seen and would cost several times the work (**my
  call**; the sketch does this under 7 px of its own scale).
- **Several sizes.** Neighbour finding must stay fast when sizes are 10 times apart (1 px sand with 10 px pebbles):
  a single grid sized to the biggest grain is too slow there, so the plan picks a way that holds (levels of grids, or
  big grains looked up separately). Requirement: a 1 px sand with 10 px pebbles costs at most about twice plain 1 px
  sand.

**How grains touch** (the sketch's `contact`, which is the standard soft-sphere method):

- Push along the contact: a spring on the overlap with damping set from Bounce (restitution), never a pull.
- **Static friction**: a sideways spring kept from step to step for each touching pair, capped at Grip times the
  push; past the cap the grain slides and the spring is reset to the cap. This is what lets a heap stand still
  forever and lets rocks lock. The spring's state must follow the pair when grains are re-sorted, so it is keyed by
  the grains' serials, not their place in a buffer.
- **Rolling resistance**: a turning force against the two grains rolling on each other, never more than stops the
  roll in that step (so it never jitters), capped at Rolling times the push times the pair's radius.
- Grains against walls use the same rules with the wall as unmoving and infinitely heavy. Walls come from the solid
  field (distance and direction to the nearest solid), so the sand meets exactly what is drawn.
- **Stiffness and step.** Stiff enough that sand under its own weight sinks into its neighbours by about 1 to 2 % of
  a grain, and a landing grain by under about 20 % for a moment. The step is a fixed fraction of the shortest contact
  time (the sketch: 0.36 / ω, with ω from the stiffness and the lightest grain), so finer sand takes more steps a
  frame. The sketch's numbers (density 1 a px², stiffness 1.0e7 with gravity 1,400 px/s² in a 360 px box) are the
  reference; scaled to 1080 wide that is about 9e7 with gravity 4,200. The overlap targets are for typical scenes:
  a heap up to half the screen tall and a fall of up to half the screen. The worst case (a full-screen pile, a
  full-screen drop) may sink up to about 4 % resting and about 30 % for a moment, and that is fine. If the heaps
  then stand more than a few degrees off what the same knobs gave in the sketch, the slope wins and the stiffness
  goes up (**my call**: the slope is what Aedan sees; stiffer costs steps).
- **Every sum in a fixed order.** Each grain gathers the forces of its own contacts (no adding into shared memory),
  and a pair is worked out the same way from both sides, so the two forces are exactly opposite and a run repeats on
  the same card.

**Sleeping** (the sketch's lessons, the main reason a big pile is affordable):

- A grain that has been slow for a short while sleeps only when it is **buried** (sand above it and on both sides
  within a couple of columns) and **held** (touching a grain or a wall below it). A sleeping grain is frozen but
  still felt by awake grains.
- It wakes when it is hit or dragged by an awake grain, when the sand above or beside it is dug away, or when nothing
  holds it from below any more.
- Without the "buried and held" rule, a column's cut face stays standing as a cliff; with only "slow", a heap
  being poured on never sleeps. The sketch also needed the hourglass neck kept awake, or slow grains above the neck
  fell asleep and the glass stopped. The real engine must not need a hand-placed awake zone: the plan finds a rule
  that keeps any slowly draining region awake (for example: never sleep while any grain this one leans on is moving),
  and a test drains an hourglass and a funnel to empty.
- Awake grains are packed into a list each frame so the work is the awake grains plus their sleeping neighbours, not
  the whole pile.

**Pours.** A Spout births grains as a stream across its width at its Rate and Speed, never overlapping, each with the
pour's current colour level (section 4). A Fill places grains packed in its area at the start and lets them settle
before the scene's first frame (the sketch shows the settling; the real one does it before frame 0 so a video starts
still).

**The clock.** As Water's: each frame is a whole number of equal steps; the step comes from the stiffness and the
lightest grain in the scene, not from how fast things move. A restart point holds everything needed to go on to the
bit, the friction springs included.

**Limits** (**my call**, the plan confirms them from memory use): up to 2 million grains in a scene, and the finest
grain 1 px at 1080 wide.

### 3. Draft and final

- The final is worked out at the true grain sizes and kept as a **take** on the disk, like Water's.
- **The draft plays live.** When the true sizes play live on the card (coarse sand and rocks should), the draft *is*
  the final, as in Water's R1. When they don't, the draft uses bigger grains: every grain size times 2, 3 or 4, the
  same amount of sand, the same Grip, Rolling and Bounce, so heaps, slides and flows keep their shapes and only the
  graininess differs. Draft on Auto picks the smallest factor that plays live, before a play starts, never during one
  (Water R1's rule), and the stage says which ("draft, grains 3 times bigger").
- **Bigger draft grains never choke an opening** (**my call**, the reviewer's catch): sand arches and jams in a gap
  under about 5 or 6 grains wide, so a 20 px hourglass neck that drains 1 px sand steadily would stutter with 4 px
  draft grains. Auto never makes draft grains so big that the narrowest gap the sand passes through (necks, funnel
  ends, sieve holes, spouts) is under about 6 draft grains wide. When that keeps the draft below live speed, the
  draft plays slower than real time and says so, and the final made by itself catches up. A draft that jams where
  the final flows would be the preview that lies.
- **The final is made by itself while the editor is quiet** and the stage plays it wherever it is made, exactly as
  Water's R1 (same pause before starting, same stop on a physics edit, same disk budget and the same Finals menu
  switch). Sand uses that system rather than a copy of it; if R1 is not merged when this is planned, the plan says
  how Sand joins it.
- **What a take keeps.** Sixty frames a second. Each frame stores only the grains that moved since the last frame
  (most of a pile is asleep), each as its place to a fraction of a pixel, its angle and nothing else; a grain's size,
  shape, Sand and colour are stored once when it is born. Restart points every 2 seconds. The plan measures the
  sizes on the card and reports them.
- What changes the physics (anything on Grains, Feel, a Spout, a Fill, Gravity, the course) makes the final out of
  date; Colour and Back do not (the take keeps colour levels, not colours).

### 4. How it looks

- **Grains drawn as small lit stones**, from the take or the live draft, on the card. Round grains are shaded discs
  lit from the upper left with a slight per-grain tone; rocks are their outlines (section 2) with a darker body and a
  lighter face toward the light, as in the sketch.
- **Fine sand must look like sand**: grains of 1 to 2 px are drawn with proper coverage (smoothed edges), so a still
  heap looks like a calm grainy surface, never shimmering noise, and a moving stream reads as a stream. This is
  checked on full-size frames and 1:1 crops (CLAUDE.md's look check) before the pull request.
- **Colour.** Natural: sand tones for grains under about 10 px and stone tones above, chosen per grain (the sketch's
  lists). Or a palette (the sketch's Desert dusk, Rainbow, Ocean, Candy, Earth): each grain keeps the colour level
  its spout had when it was born, and the level drifts at Drift's speed, so the pile builds up in bands. A Fill's
  colour is set by height (bands from the bottom up), so a draining hourglass shows its layers mixing into new ones.
- Back is a plain colour. Light, shadows, dust and the rest are later parts.

### 5. The editor

- The Sand stage shows the screen; the course tools are Water's (carve, pieces, pen walls). Spouts and Fills are
  placed and sized with handles on the stage.
- Play, Pause, Back to start, Speed (slow motion), the Draft label, the final being made by itself (as R1 shows it).
- The inspector shows the Sand cards with the sketch's knobs, end labels and value readouts ("friction 0.60").
- A small readout on the stage while playing: grains, awake grains, and how fast the draft is running, so Aedan
  can see why a scene plays slower.

### 6. Where the code goes

- `bpe-core`: `SimKind::Sand`, the new `SlotId`s and the Sand things' data. No physics.
- **New crate `bpe-sand`**: the engine (grains, shapes, contacts, sleeping, pours, fills, clock, restart points),
  its takes, and the grain drawing (WGSL).
- `bpe-kit`: the Sand thing kinds and cards; the restarts test's Sand twin.
- `bpe-studio`: `sand_mode/` (stage, tools for spouts and fills, the readout), joining R1's made-by-itself finals.
- Notes in `docs/notes/sand.md`; one line in CLAUDE.md's area index and crate map.

### 7. Checks

- **Behaviour tests** (on `test_device()`), checking behaviour, not exact numbers: a single grain rests on a 20
  degree slope with Grip 0.5 and slides on a 30 degree one; a round grain rolls down a slope steeper than its Rolling
  allows and stops on a gentler one; a poured heap of round sand and of Rocky grains, at the sketch's own sizes
  times 3, stands within a few degrees of the sketch's slope for the same knobs (the sketch reads about 25 to 33
  degrees for its sand presets when resting), and the same knobs at 2, 4 and 10 px give slopes within a few degrees
  of each other (so a feel tuned at one size holds at another); a heap left alone stays still (no grain moving after 5 s); an hourglass drains to empty at a steady
  rate (the count through the neck per second stays within about 15 % from first to last quarter); a column released
  from a wall falls into a slope and leaves no standing cliff; a mixed pour puts more big grains at the foot of the
  heap than at the top; grains never pass through walls; a run repeats exactly, and a run resumed from a restart
  point matches the run made in one go.
- **Edits**: every setting of every Sand thing changes the physics print exactly when it should (the restarts test's
  twin).
- **Pictures**: picture tests at 270 x 480; one full-size look scene each for extremely fine, beach, gravel and rocky
  sand in `full_size_look.rs`; pinned pictures drawn from a small stored take, made on the owner's card.
- **Speed and size** measured on the RX 9070 XT (the card-run recipe): grains a second of scene, steps a frame, ms a
  step, take size, for 1, 2, 4, 10, 30 and 90 px sand in the three sketch setups.

## Parts

Two parts, each its own thread, plan, pull request and merge, like Army's first build:

1. **S1, the sand engine and its drawing** (`bpe-sand`, no editor). Everything in section 2, the takes of section
   3 and the grain drawing of section 4 with its full-size look check, with the behaviour tests and the measuring
   runs. Its report to Aedan is a few short clips made on his card (heap, hourglass, steps at fine, beach and rocky)
   and the speed table, so he can see the real thing before the editor exists. The clips use the real drawing,
   because he chooses on them (**my call**, the reviewer's catch: a rough test drawing would make fine sand look
   like noise and skew his choice). **Decision point**: if extremely fine sand at 1 px is far slower to make than Water's final (Water: about
   10 s of work a scene second), the report says so with the numbers and the levers (finest size 1.5 or 2 px, fewer
   grains, a softer contact), and Aedan chooses before S2.
2. **S2, Sand scenes in the editor.** Sections 1, 3 (draft and made-by-itself finals) and 5. Aedan tests it.

**Later, one at a time after he has tested S2** (from his round 2 picks; order to be agreed then): export to video and
Video mode; an hourglass that flips and other moving pieces (tilt, drain); colour by depth (Contours) and the other
colour rules; dust and the fine stream; light (sunlit); sound; pouring by hand; letters and shapes; wet sand; sand
meeting water.

## Risks

- **Speed of extremely fine sand.** The sketch's numbers say finer sand needs proportionally more steps a frame (1 px
  grains may need several hundred). Sleeping makes a pile cost only its surface, but the stream and the surface are
  still large. S1 measures it first and Aedan chooses if it is too slow.
- **Sleeping bugs** show as grains frozen in mid-air or a pile that stops draining. The tests above cover the cases
  the sketch hit; the full-size clips are watched for any others.
- **The friction springs on the card**: kept per grain in a fixed number of slots, so a grain touching more neighbours
  than slots loses friction on the extras. The plan sizes the slots (round grains in a pile touch about 4 to 6; a
  clump's circles more) and a test counts overflows.
- **Drawing 1 px grains** without shimmer may need the picture drawn larger and shrunk. The look check decides.

## Left to the builder

How shared pieces of `bpe-water` are reused; the neighbour-finding method for mixed sizes; the exact sleep rule that
keeps draining regions awake; the take codec; the draft size factors and how the narrowest gap of a course is
measured; the number of friction slots; the shape count per Sand; how a Fill settles before frame 0.

## The reviewer's read

A reviewer read this design as its builder would, with the sketch's code beside it, and asked four things. None
needed Aedan: each is settled above as my call, and he can change any of them.

1. The sketch's size names sit on a 360 px box, so its "Extremely fine" is 9.6 px at 1080. Settled: names mean the
   real size; a saved feel keeps the size Aedan saw (section 1).
2. Bigger draft grains jam in narrow necks. Settled: the draft keeps every gap about 6 draft grains wide, even if it
   then plays slower (section 3).
3. S1's clips would have used a rough drawing. Settled: the real grain drawing moves into S1 (Parts).
4. The overlap targets clash at a full-screen pile. Settled: they are for typical scenes, and the slope wins
   (section 2).

## Calls made without asking (for Aedan to check)

- The engine: hard grains (DEM), as in the sketch.
- The first build plays in the editor only; export to video is the first "Later" part (as Army's first build).
- The course is Water's (carving, pieces, pen walls), fixed only.
- The default Sand scene pours Beach sand at 3 px.
- Size names mean the real size on the video; a feel saved in the sketch keeps the size he saw.
- Grains under about 3 px are always round (their corners become rolling resistance).
- The draft never jams where the final flows, even if that makes it play slower.
- Up to 2 million grains; the finest grain 1 px.
- S1 ends with clips and a speed table on his card; if 1 px sand is far too slow to make, he chooses what gives.
