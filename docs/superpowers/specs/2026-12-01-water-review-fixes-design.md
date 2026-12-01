# Water mode: fixes from the December review (design)

Date: 2026-12-01. Follows the Water mode review of the same day (page
`https://claude.ai/artifact/LM6Wcu9KdD2FvyXZw4mekh`, its findings, pictures and the 38 renders made on the owner's card
are kept in the project files under `ballphysics/water-review/`). The owner marked the page's options and wrote "Made my
picks. You can start building" (2026-12-01 21:22Z). This file is the design for what was picked. It adds to
`2026-11-24-water-mode-design.md`; where the two differ, this one wins.

## What the review found

1. **The draft and the final are different pours.** A stream thinner than a few drops breaks into beads, and draft
   drops are 4 px apart while final drops are 1 px apart. Measured: the same default pour gives a different result at
   every one of the six detail settings (the break-up point moves down the screen as drops get smaller; only 1.5 px
   reaches the floor unbroken). A pool draining through 12 px and 24 px openings lost 31 % in 6 s in the draft and 43 %
   in the final.
2. **Surface pull is capped in finals.** A frame takes at most 32 steps, and `feel_gpu` holds the skin to what 32 steps
   carry: about 0.79 of the slider at 3 px, 0.43 at 2 px, 0.28 at 1.5 px. Finals at 0.5 and at 1.0 were the same video
   byte for byte. The draft never reaches the cap.
3. **Lights that light nothing.** A look's lamps sit at shares of the shot, which is solid rock in a new scene, and a
   lamp inside rock lights nothing and says nothing. A Sun is marched to the course's edge, so a closed room blocks
   it. Solids are lit only in a rim. Anything a piece shades is black. Smaller: the look's Bubbles are drawn as specks
   in still water, pale streaks under a film running down a wall, a stray shadow line from a sharp tip, Neon and
   Molten leave the pieces invisible, the light drops to Draft quality while any slider is held.
4. **Few lighting options.** Water: 3 lamp kinds, 8 lamp settings, 5 Light card settings. Balls: 7 kinds, 65 and 82.
5. **Carving is one brush.** No shapes, no starting rooms, no mirror. A Piece or Wall with Cuts on does cut a clean
   shape, but nothing points to it.
6. **Big pours leave ragged air holes in the pool**, and threads of water hang in the air.
7. **Editor leftovers**: out of date chooser words, Sound settings, the Hits lane and the volume slider in a Water
   scene, a Heat card whose settings do nothing, a Lamp's Rotation that does nothing, each card's name shown twice, a
   tool strip that changes height, nothing to drag on the stage but a thing's position.

Also measured, and what makes the first part possible: on the owner's card the final of a 6 s simple pour is worked out
in about 8 s, and of a 5 s scene with a quarter of the screen full in about 39 s.

## The owner's picks

| Picked (build) | Skipped | Not marked (not built now) |
| --- | --- | --- |
| Auto draft detail, the final made by itself, streams the same at every detail, pour presets | Trouble marks | |
| Surface pull working across the slider in finals | Showing the cap on the slider | |
| Lights that just work, fill light and lit rock, the glitch clean-up | | |
| Lighting Essentials | | Showpieces, everything Balls has |
| Shape tools, starting rooms, carving helpers | | Editable cut shapes on the rail, carving from a picture or words |
| Big air pockets rise and close | | Taming thin films |
| Clearing the leftovers, handles on the stage | | |

Flicker was ticked and un-ticked on the features list and nothing else there was touched, so the Essentials are built as
listed on the page, Flicker last.

## Parts

Six parts, each its own thread, plan (`docs/superpowers/plans/water-fixes/`), pull request and merge (one merge a part).
R1 to R4 touch different crates and files and are built side by side. R5 and R6 wait for the parts they share files
with.

| Part | What | Mostly in | Waits for |
| --- | --- | --- | --- |
| R1 | The draft is the final: Auto draft detail, the final made by itself | `bpe-studio water_mode/{draft,final_job,final_ui,stage}`, `bpe-kit modules/water/scene.rs` | |
| R2 | Shaping: shape tools, starting rooms, helpers | `bpe-studio water_mode/{carve_tool,solid_edit,chooser}` | |
| R3 | Lights that work: the fixes, the clean-up, the Essentials | `bpe-water shaders/look.wgsl` and `draw/`, `bpe-kit modules/water/{look,looks}.rs`, the stage's lamp markers | |
| R4 | Truer water: Surface pull across the slider, streams the same at every detail, air pockets | `bpe-water drops/` | |
| R5 | Editor tidy: leftovers, stage handles, pour presets | `bpe-studio water_mode/stage.rs`, the inspector, `bpe-kit modules/water/places.rs` | R2, R3 |
| R6 | Fill light and lit rock | `bpe-water shaders/look.wgsl`, the light map | R3 |

### R1: the draft is the final

**Auto draft detail.** `DraftDetail` gains **Auto**, the default of a new scene (a saved scene keeps what it has). Auto
picks the finest cell the card plays live for the scene, from 12, 8, 6, 4, 3 px and then the scene's own Final detail
(so a small scene's draft is worked out exactly as its final is).

- It picks **before a play starts**, from the estimate of the drops the stage already makes (`WaterFinal::find`'s
  `drops_about`) and from how long the last draft frames took on this card. It never changes detail during a play:
  that would change the water in the middle of a scene.
- It moves one step coarser when the frames of the last play took longer than a frame (a margin, so it doesn't
  flap), and one step finer when they took under half. The stage's status line says the detail in use ("draft 3 px,
  Auto").
- When Auto reaches the Final detail, the draft's water **is** the final's: same cells, same steps a frame, same
  settings (the Surface pull cap and the steps floor follow the cell, so they agree by construction). The plan says
  whether the draft's frames can then be kept as the take; if not, the final made by itself (below) covers it.
- The three fixed draft details stay for who wants them. A new fixed **Very fine** (4 px) is added.

**The final made by itself.** When the scene has stayed unchanged for a moment (1.5 s with no edit and no drag held)
and its final is not made, Make final starts by itself (`WaterFinal::start_make`), and the stage shows the final's
frames where they are made and the draft elsewhere, in Draft view too. The timeline's Final lane already shows what
is made.

- An edit that changes the physics print stops it at once (`stop_make`) and what was made of the old print is dropped
  unless it is the scene's kept final. A look, light, camera or grade edit does not stop it (they don't remake a
  final).
- It never starts while the draft is playing at Auto's Final detail and keeping its frames (it would do the same work
  twice), nor in Video mode, nor while an export runs.
- **Room on the disk.** Finals made this way are marked as made by themselves and share a budget (20 GB by default,
  a setting in the Finals menu): the oldest are removed first when a new one needs the room. Finals the owner asked
  for with Make final, or that an export made, are never removed by the budget (the 30 days rule stays).
- A switch in the Finals menu, **Make the final by itself**, on by default, kept with the editor's settings and not in
  the scene.
- Making a final by itself must not make the editor stutter: it yields to the stage's own drawing (the plan times
  this on the owner's card and sets how).

Not in R1: trouble marks (skipped), any change to how water moves (R4).

### R2: shaping

All of it edits the course's solid field as Carve does today (the same undo steps, the same lining, the same
`solid_edit` path), so nothing about how a course is stored changes.

- **Shape tools** in the Carve strip beside the brush: **Box** (with a Corner radius), **Oval**, **Polygon** (click the
  corners, double-click or Enter ends it, Escape drops it, as the Pen) and **Lasso** (draw the outline, it closes
  and fills). Each digs, or fills with Alt or the strip's Fill, as the brush. Drag to size; Shift keeps a box square
  and an oval round, and a polygon's edges to the angle snap; they take the grid snap the top bar already has. While
  dragging the stage says the size in px.
- **Starting rooms.** The New Water scene page gets a second choice beside the look: All rock (as now), Open box, Tall
  jar, Wide basin, Funnel into a jar, Stepped cascade, Zigzag. They are carved into the course when the scene is
  made (plain carving, nothing kept of the choice). They are not built-in scenes: no pours, no lamps beyond the
  look's, nothing in the Scenes window.
- **Helpers** in the Carve strip: **Mirror** (what is carved on one side of the shot's middle is carved on the
  other), **Fill area** (one click fills or digs a closed region), **Smooth all**, **Clear to rock** and **Clear to
  open** (each one undo step), and **Working light**: while Carve is in hand the stage draws the course evenly lit,
  whatever the look, so the rock can always be seen. Working light never reaches a final or an export.

Not in R2: cut shapes as things on the rail, carving from a picture or words (not picked).

### R3: lights that work

**The fixes.**

- A lamp whose place is inside solid shows a mark on the stage and a line in its inspector: "This lamp is inside
  rock and lights nothing."
- A look's lamps are placed in the open: when a look is applied (the chooser, Use a look) each lamp goes to the
  nearest open place to its share of the shot, and in a scene that is all rock they move into the first room carved
  (once: a lamp the owner has moved is never moved again).
- **Sun** is light from outside the course: it is not blocked by the course's own rock roof. Pieces, walls and rock
  inside the shot still cast its shadows. (Decision: a Sun's ray starts at the shot's edge on the side it comes
  from, not at the course's.)
- The first lamp added to a scene whose Ambient is 1 puts a line under it in the inspector with a button, "Dim the
  room so this lamp shows" (Ambient to 0.25). Nothing changes unless the button is pressed.
- The light keeps its quality while a **light** setting is dragged (a Lamp's or the Light card's). It still drops
  to Draft while other things are dragged.

**The clean-up.** Bubbles are drawn where the water's air or churn says so and not everywhere in still water; no
pale streak under a film that meets a pool; no shadow line from a sharp tip; softer edges on a Strip's shadows.
Each is found with systematic debugging first: the plan names the cause before the fix.

**The Essentials.**

- A **Point** lamp kind: light all round, with shadows.
- **Reach** and **Falloff** on every lamp (today a fixed 600 px), and **Cone edge** on a Spot.
- **Ambient colour** on the Light card, **Shadow colour** and **Shadow strength** on a lamp.
- **Lamps that move**: a Lamp's position takes keyframes, and a lamp can **ride on** a Piece or Wall that moves
  (it keeps its place on the part).
- **Handles on the stage** for a picked lamp: drag the end of its cone to aim it, the cone's sides for Spread, a ring
  for Reach. A Lamp's unused Rotation is removed from its inspector.
- **Flicker**, last: Amount, Speed and a seed.

Every new setting is keyframable where a number, and none changes a physics print. A scene with no new setting
changed draws as before, except the fixes above. Looks are checked at full size (`full_size_look.rs`) and the
pinned water pictures refreshed on the owner's card.

Not in R3: bounced light and lit rock (R6), lasers, gobos, haze colours, rainbows, light shows (not picked).

### R4: truer water

Three changes to how water moves, in this order, each judged at Final detail against real pours (the owner's rule of
2026-11-25) and each timed on the owner's card. Every water scene changes a little; goldens and pinned pictures are
re-made once at the end of the part.

1. **Surface pull across the whole slider.** Build the skin that stays calm at any step count (put off in C1, C2 and
   4b), so a frame can take the steps strong pull needs and `feel_gpu`'s cap goes. Passing looks like: finals at
   0.2, 0.5 and 1.0 are three clearly different pours at 2 px and at 1.5 px; no pour bursts at any step count the
   solver picks; the time to make a final grows with the slider and is written down.
2. **Streams the same at every detail.** A stream's break-up should follow the liquid's settings, not the drop size.
   This is research: the thread first measures (break-up height of the review's pour at 12, 8, 6, 4, 3, 2, 1.5 px,
   the review's draining pool), tries its ideas on that measure, and keeps one only if it clearly narrows the
   spread. Passing looks like: at 3, 2 and 1.5 px the break-up height of the default pour agrees within a tenth of
   the fall, and the draining pool's loss within a tenth. Drafts coarser than 4 px are not expected to match. If
   nothing clearly works, the thread says so with its measures and does not merge that step.
3. **Big air pockets rise and close.** Find why a pocket wider than the air's reach holds (systematic debugging),
   then make it break into bubbles that rise and burst as small ones do. Passing looks like: the review's wide pour
   has no ragged hole older than about a second in its pool at Final detail.

Thin films (threads, water climbing walls, holes in a wide tap's mouth) were not picked; if step 1 or 2 changes them
the thread notes how, and does not chase them.

### R5: editor tidy

- **Leftovers.** The chooser's words; no Sound tab, Hits lane or volume slider in a Water scene; the Heat card is
  not offered until heat exists (a saved scene's Heat card still loads and is ignored); a Pour's Stops at defaults to
  the scene's end; one heading a card; names under the Piece palette's swatches; the tool strip keeps one height;
  the all-rock message fits the frame.
- **Handles on the stage** for a picked thing: a Pour's arrow (Aim, and its length for Speed) and mouth (Width), a
  Drain's ring (Size), a Force's ring (Reach) and arrow (Aim), a starting Fill's corners. Lamp handles are R3's.
  Dragging a handle writes the same setting the inspector does, as one undo step, and keys it when the setting has
  keyframes.
- **Pour presets**: Drip, Tap, Hose, Waterfall, Flood as a row in a Pour's inspector that sets Width, Speed and Rate.
  A new Pour starts as Hose (the plan sets the numbers, about four times today's flow). Saved scenes keep theirs.

### R6: fill light and lit rock

- **Bounced light** worth the name: light that lands on a lit surface or in lit water spreads into what it faces, so
  a shaded pool or a side room is dim, not black. The Light card's Bounce drives it; today's glow-and-bounce spread is
  the starting point.
- **Lit rock**: lamps light the face of solids across their whole lit side, with the material's texture, not only a
  rim. A Material setting, **Takes light** (1 by default for the looks that use lamps), sets how much.
- **Glowing liquids** (Neon, Molten) light the pieces and walls near them enough to see them.
- Before and after pictures of the eight looks at full size go to the owner with the pull request. Speed at Best
  quality on the owner's card is measured and written down.

## Rules for every part

- Superpowers workflow: each part's thread writes its plan first (exact files, decisions, edge cases, what not to do,
  how each step is checked), builds, verifies. No approval stops; ask only for a real decision.
- One pull request and one merge a part; focused tests while building, the full checks once at the end; notes go in
  `docs/notes/water.md` in the same pull request.
- Anything that changes what is drawn is looked at full size before the pull request. Anything that must be judged on
  the owner's card is rendered there with the installed renderer or a short Remote Control run, ended as soon as it
  reports.
- No exe is built or installed unless the owner asks in the project chat.
- No new built-in scenes (R2's starting rooms are carved shapes on the New scene page, not scenes).
- Old Water scenes need not look the same, but must open.
