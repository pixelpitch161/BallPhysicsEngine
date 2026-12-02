# Army mode, the first build: place, play, watch (design)

Date: 2026-12-01. Status: **waiting for Aedan's yes**. Nothing is built from this until he approves it.

This is the whole design for the first Army build. It replaces the big Army design
(`docs/superpowers/specs/2026-12-01-army-mode-design.md`, draft PRs #255 and #256) as the thing to build. That
document is now only a backlog of ideas and is never built from or merged as it stands.

The playable sketch Aedan tested is the reference for how battles behave:
https://claude.ai/artifact/DN71TnY6Nq1h5quCC6fpfa (source
`/mnt/project-files/ballphysics/new-modes/army-first-build.html`, the code between `/*SIM-START*/` and `/*SIM-END*/`).

## Intent

Aedan, 2026-12-01: "there are too many ideas right now that I'd have to try out all at once. Let's brainstorm again
from ground zero, and fine tune a very basic version. Then we can build that for me to test, and then we expand the
systems from there."

So the first build is the smallest thing that is still a battle he can set up himself and watch. Every later system
is added one at a time, each after he has tested the one before.

## What Aedan decided

- **Three kinds, no Mind yet** (decision card, 21:41Z): spearmen, archers and riders, each with one fixed habit.
- **The sketch's behaviour is good** (22:26Z), apart from running away.
- **Squads fight to the last by default.** "Squads can run away" is a switch that starts off (22:26Z).
- **It plays in the editor only** (decision card, 22:28Z). Saving a video and sound come later.
- Still standing from before: squads act on their own, nothing is scripted, no generals, and any unit can be placed
  on either side.

## In this build

- A third kind of scene, **Army**, next to Balls and Water in the chooser.
- One flat grass field, one screen big, seen from straight above. Two sides, Blue and Red.
- Three pieces: Spearmen, Archers, Riders. Click the field to drop one unit. Drag to lay out a squad.
- Drag a squad to move it. Delete removes it. Undo, save and open work as in every scene.
- Play, Pause and Back to setup. The same setup and Luck always give the same battle.
- Two switches: **Squads can run away** (off) and **Show what squads are doing** (off).

## Not in this build

Minds and dials, swordsmen and every other kind, sound, saving a video, keeping an Army scene in a video, hills and
ground kinds, sight, goals, sieges, weather, drafts, more than two sides, banners, Effects and Grade on an Army
scene, a moving camera, built-in Army scenes, and changing a kind's strength or speed.

## Approaches considered

1. **A small battle engine of its own, on the processor, in a new crate `bpe-army`.** **(My call.)** It is a port of
   the sketch's rules to Rust with the project's own maths, so a battle is the same on every computer and every time.
   It is small now and is the base every later system grows on. Water mode set the pattern: a mode with its own
   engine crate.
2. **Fighters as balls in the ball engine.** It reuses the most code, but the ball engine steps 240 times a second
   and gives every ball its own cards. Squads that decide things don't fit it, and every later system would fight it.
3. **Fighters on the graphics card, as Water's drops are.** It reaches far more fighters, but squad decisions need
   the state read back from the card every step, and results can differ between cards. One screen holds a few
   thousand fighters at most, which the processor handles.

## The design

### 1. The scene

- `SimKind` gains `Army` (`bpe-core/src/sim.rs`). The chooser gets a third tile, **Army**, which goes straight to an
  empty field with no further questions. The toolbar shows an **Army scene** chip.
- Things in an Army scene: Scene settings (the root), Camera, **Squad**, Folder. There is no Side thing and no Field
  thing yet. The side is a setting on the squad, and the field is the camera's one fixed screen.
- New cards (`SlotId`s, with `in_sim` and `shown_in` as Water's have):
  - **Battle**, on Scene settings: **Luck** (a whole number from 1, default 1) and **Squads can run away** (off).
  - **Squad**, on a Squad: **Side** (Blue or Red), **Kind** (Spearmen, Archers, Riders), **Wide** (1 to 100, how
    many fighters across) and **Deep** (1 to 50, how many ranks).
- A squad's place is its ordinary placement. A unit dropped alone is a squad 1 wide and 1 deep.
- A squad is named from its side and kind when it is made ("Blue spearmen"), and the name can be changed.
- Scene settings shows only Video, Picture and Battle. A new Army scene's video length starts at 60 seconds.
- Keyframes, Follow sound, Follow light, Follow health and Vary are not offered on Army settings. A keyframe on a
  squad would be a scripted order.
- The core refuses things and cards of the wrong scene kind, exactly as it does for Water.
- The scene file format goes up by one, because older programs can't open an Army scene. Older files still open.

### 2. The battle engine (`bpe-army`)

A new crate after `bpe-core` and before `bpe-kit`. It doesn't use `bpe-gfx`. Its `clippy.toml` refuses the platform's
maths, as `bpe-core`'s does, and it uses `bpe_core::maths` everywhere.

- **Units.** The engine works in field units: the field is 270 wide and 480 tall, exactly the sketch's. The drawing
  scales by 4 to the 1080 x 1920 video. Every number below is therefore the sketch's own number.
- **The step.** Fixed at 1/60 of a second, on one core, in this order: sort fighters into a grid of 10-unit cells,
  work out each squad's count and middle, squads think, fighters act (turn, move, strike or shoot), bodies push
  apart, arrows land.
- **Luck.** Every random draw is a hash of (Luck, step number, fighter number, what it is for). There is no shared
  random number generator, so adding cores later can't change a battle.
- **Bodies.** Every fighter is a circle. Bodies push apart and can't pass through each other. A rider pushes a
  foot soldier four times as hard as the foot soldier pushes back.
- **Starting values** (the sketch's, to be tuned only if a check in section 6 fails):

| Kind | Body | Spacing | Speed | Health | Reach | Hit chance | Turn rate | Range |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Spearmen | 2.2 | 5.2 | 13 | 3 | 5.5 | 0.55 | 1.6 | none |
| Archers | 1.9 | 6.4 | 15 | 1 | 3 | 0.30 | 5 | 135 |
| Riders | 3.1 | 8.5 | 36 | 4 | 4.5 | 0.60 | 3 | none |

- **At the start** every squad turns to face its nearest enemy squad. With no enemy, Blue faces up and Red down.
- **What a squad does.** One fixed habit per kind, the sketch's:
  - **Spearmen** walk at the nearest enemy squad in their block.
  - **Archers** walk until the nearest enemy is within range, then stop and shoot. When an enemy squad that isn't
    archers comes within 50 they back away (and keep backing until it is 78 away). When they have no room left they
    stand and fight.
  - **Riders** pick a target by distance, preferring archers (120 closer), then squads already fighting (70 closer),
    and avoiding spearmen who aren't fighting (160 further). Against ready spearmen they wait, and give ground when
    the spearmen come within 55. They charge archers directly. Any other target they go round, to a point 62 beside
    and 14 behind it, then charge.
  - A squad in contact with the enemy is fighting, and moves at about a fifth of its speed.
- **Strikes.** A fighter in reach strikes every 0.5 to 1 second. A hit takes 1 health. From the side or behind it
  takes 2 and lands more often. A rider's first strike of a charge takes 3 and nearly always lands, unless it hits
  the front of a spearman: then it nearly always fails and usually hurts the rider. Spearmen hit riders more often.
- **Arrows.** An archer shoots every 1.5 to 2.6 seconds at a random fighter of its squad's target. The arrow takes
  time to fly and lands near where the target was. It hits a spearman 3 times in 10 and anyone else a little over
  half the time. Arrows never hit friends.
- **Running away.** Only when the switch is on: a squad of more than one fighter that is down to about a third
  (34%) runs straight away from its nearest enemy, leaves the field and is gone. It never comes back.
- **The end.** The battle is over when one side has no fighters left on the field. The winners stand where they are.
  There is no time limit inside the engine.
- **The field's edge.** Squads and fighters are kept on the field. Only a squad that is running away may leave it.
- **What the engine hands out** each frame: every fighter's place, facing, side, kind and whether it is alive, the
  arrows in flight, the fallen (place and when), each squad's one-word state for Show what squads are doing
  (ready, advance, shoot, keep away, wait, go round, charge, fight, run, hold), each side's count, and the winner.

### 3. Playing a battle

- The stage is in **Setup** while the playhead is at the start. Placing, moving and deleting work only there.
- **Play** runs the battle. **Pause** holds it. **Back to setup** (a button on the stage, and the transport's own
  back-to-start) puts everyone where they were placed.
- Any edit to a squad or to the Battle card while a battle is showing goes back to Setup.
- The playhead can be dragged. Going backwards runs the battle again from the start up to that moment. That works
  because a battle always replays the same. There are no saved restart points in this build.
- The battle steps on its own worker thread, so a big battle can slow down but never freezes the window.
- When the video's length runs out before the battle is over, playback stops there and the strip says the fight
  wasn't finished.

### 4. The editor (`bpe-studio/src/army_mode/`)

- **The stage** stands where the ball preview and the Water stage stand. A strip above the field holds
  **Side: Blue | Red**, the three pieces, and the status line.
- **Placing**, as in the sketch. A click on empty field drops one unit of the chosen side and piece. A drag lays out
  a squad at the kind's spacing, with the count shown while dragging ("9 x 3 = 27 spearmen"). Each is one undo step.
- **Selecting and moving.** A click on a squad selects it (it is also selected in the tree and shown in the
  inspector). A drag moves it. Delete removes it. Wide and Deep are changed in the inspector.
- **Status line.** In Setup: "Setup. Blue 190, Red 99." While fighting: "Fighting. Blue 181, Red 72. 8 s." At the
  end: "Blue won." With one side empty: "Place squads on both sides to see a fight."
- **Show what squads are doing** is a toolbar switch. It draws each squad's one-word state above it.
- **What an Army scene hasn't got yet says so**, as Water part 1 did: Export video and Grade mode are greyed with a
  sentence, it can't be kept in a video, the Lights and Mixer tabs and the Rules view are hidden, dropped pictures,
  songs and fonts are let go with a sentence, and `bpe-cli` refuses an Army scene in plain words.
- No sound: `ensure_mixer` does nothing in an Army scene, and the ball engine runs its empty stand-in.
- The size of a setup is never refused. Past the measured limit (section 6) the status line adds "This many may
  play slower than real time."

### 5. How it is drawn

- Clean marks like the sketch: a round body in its side's colour, with a short line for the spear or bow on the side
  it faces. Riders are a larger oval. Arrows are short streaks. The fallen are flat darker marks that fade over a few
  seconds. The ground is plain grass with soft darker patches.
- It is drawn into the same `Frame` Balls scenes use (`bpe-gfx`), by `bpe-kit`, so later steps get Effects, Grade
  and export on the existing paths.
- The plan picks the lists to draw with after reading `bpe-gfx/src/frame/particles.rs` and `paths.rs`. If neither
  can draw 5,000 marks with a facing at full speed, the plan adds one small instanced list of marks to `Frame`.
- Side colours are fixed (Blue and Red) in this build.

### 6. Checks

Only what this build needs:

- **Same every time.** A golden file in `bpe-army/tests/` pins a hash of the fighters every second for three fixed
  setups and two Lucks. Debug and release must give the same file. If they don't, find out why before pinning both.
- **Battles behave.** One test per rule a watcher would notice: spearmen beat riders who are charged head-on,
  riders don't charge ready spearmen, riders reach archers, archers back away and then stand when cornered, a squad
  hit from behind loses faster, and no squad runs when the switch is off.
- **Battles end.** The sketch's eight setups, with the switch off and on, all end with one side gone, and no
  fighter's place is ever not a number.
- **Speed.** Measured on Aedan's PC: how many fighters step at full speed. Target: a full field, about 4,800
  spearmen shoulder to shoulder (*estimate until measured*).
- **Editor.** kittest: the chooser's Army tile, drop one unit, drag out a squad, move, delete, undo, Play, Back to
  setup, save and open again.
- **Picture.** One Army scene in `full_size_look.rs`, looked at full size before the pull request.

### 7. Where the code goes

- `bpe-core`: `SimKind::Army`, the two `SlotId`s, the format number. No battle code.
- `bpe-army` (new): the engine.
- `bpe-kit`: `things/army/` and `modules/army/` (the Squad thing, the Battle and Squad cards), turning a scene into
  the engine's setup, and drawing a battle into a `Frame`.
- `bpe-studio`: `army_mode/` (stage, placing, the worker thread, status line), the chooser tile, the greyed parts.
- `bpe-cli`: the refusal sentence.
- Docs: one area line and one crate line in `CLAUDE.md`, and `docs/notes/army.md`.

## Parts

- **Part A, the engine.** `bpe-army` with its checks. Nothing changes in the program yet.
- **Part B, Army scenes in the editor.** The scene kind, the things and cards, the drawing, the stage. After this
  Aedan can test it.

The two parts are built one after the other with no stop in between. Each gets one merge. The program is built and
installed only when Aedan asks for it in the project chat.

## Edge cases

- **One side empty, or no squads at all:** Play works, squads hold, and the status line says what is missing.
- **Squads placed on top of each other:** bodies push apart in the first moments. Enemies placed touching start
  fighting at once.
- **A squad of one** never runs away, with the switch on or off.
- **Archers against archers** shoot until one side is gone. Archers don't back away from archers.
- **Riders with only ready spearmen to fight** wait and give ground until they are cornered, then fight.
- **A squad laid out partly off the field** is moved in so that it fits.

## Things not to do

- No built-in or example Army scenes. The sketch's Example button doesn't come across.
- No orders, timelines of actions or keyframes on squads.
- No settings for strength, speed or behaviour yet. They arrive with Mind.
- Don't port ideas from the big design "while we're here".
- Don't claim a habit wins more often from tests. Check what squads do, not who wins.

## After this build

Suggested order, each with its own short brainstorm and its own test by Aedan: **Mind** (the per-squad dials), then
saving a video, then sound. Everything else stays in the backlog until he asks for it.
