# Army mode, the second build: fighters on their own (design)

Date: 2026-12-02. Status: **approved to build**. Aedan picked the way on the decision card (05:31Z) and then wrote
"The livelier fighters can build without waiting for me" (05:41Z), so the build goes ahead once this design had its
review, which it has (the review's answers are folded in below).

The playable sketch is the reference for how fighters behave: https://claude.ai/artifact/BzTBoEwbZjHoZm6ewr46NX
(source `/mnt/project-files/ballphysics/new-modes/army-own-fighters.html`; the rules alone, between `/*SIM-START*/`
and `/*SIM-END*/`, are `/mnt/project-files/ballphysics/army-mode/own-fighters-sketch-sim.js`). In the sketch the
first build is the way called "As it is now" (`actNow`) and this design is `actOwn`.

## Intent

Aedan, 2026-12-02, after testing the first build: "They act very bland and kind of boring. Having the entire squad
turn all at the same time looks weird and cheap, each unit within a squad should take its own actions, just under the
intent of the squad."

So this build changes one system: **the fighter**. The squad keeps deciding where to go and who to attack. Each
fighter gets its own eyes, legs, pace and timing, and follows what its squad wants.

### Why the first build looks cheap

Read from `crates/bpe-army/src/act.rs` and `think.rs`:

- A squad is a rigid plate of places. The plate slides and rotates as one piece (`think::walk`).
- A fighter with no enemy within 20 walks straight to its place at one fixed speed, and turns to the squad's facing
  at 4 radians a second. Every fighter does this on the same step at the same rate, so the squad spins like a plate.
- Every fighter of a kind is identical: no pace, no reaction time, no choice of enemy beyond "the nearest".
- A strike is a number changing. Nothing moves when someone hits or is hit.

## What Aedan decided

- Each fighter takes its own actions under the squad's intent (above).
- Still standing: squads act on their own, nothing is scripted, no generals, small steps, one system at a time.
- **Each kind its own way** (decision card, 2026-12-02 05:31Z, after trying the sketch's five ways): spearmen keep
  ranks, archers stand loose, riders are in between, and every squad gets a dial so he can change it.

## In this build

- A new fighter: its own pace, reaction time, legs with weight, eyes, choice of enemy, and a strike you can see.
- A squad that turns the way people do: the places come round, the fighters walk there in their own time, and to
  face the other way everyone turns round where they stand.
- Ranks that close up when someone falls.
- One new setting on every squad, **Keeps ranks** (0 to 100 %), from every fighter for themselves to drilled.
- The drawing shows it: lunges, a flash and a knock back on a hit, a drawn bow, small sparks where a strike lands.

## Not in this build

New squad habits (who attacks whom stays exactly as it is), the Mind, new kinds, changes to a kind's strength or
speed, riders that charge, pull out and charge again, wounded fighters stepping behind a mate, squads that line up
with their neighbours, sound, saving a video, and the camera zoom and white ground (another thread is building
those).

## Approaches considered

1. **One fighter for every kind, steered by one number per squad** (how tightly it keeps ranks). **(My call.)**
   Every fighter runs the same few rules; the number scales how far it may stray from its place, how far it will go
   for an enemy, and how much it shifts about. Spearmen, archers and riders differ only by that number and by their
   legs (a horse can't step sideways). It gives Aedan a dial he can try on any squad, and a later kind is a new row of
   numbers, not new code.
2. **A hand-written fighter per kind.** Each could be tuned freely, but there would be three behaviours to keep in
   step, no dial, and every new kind would be a new behaviour.
3. **Free flocking with no places at all.** Lively, but no block ever holds its shape, so a spear wall stops
   meaning anything against riders, and "the squad's intent" has nothing to act through.
4. **Only draw it livelier** (sway, lunges and delays painted over the same plate). The cheapest, but the squad
   would still turn as one plate underneath, which is the thing Aedan called cheap.

## The design

### 1. The dial

- The **Squad** card gains **Keeps ranks**, 0 to 100 %, shown as a slider. 100 % is drilled, 0 % is every fighter
  for themselves. The engine's name for it is `order`, 0.0 to 1.0.
- A new squad starts at its kind's value: **Spearmen 90 %, Archers 45 %, Riders 60 %** (the sketch's "Each kind its
  own way", which Aedan picked).
- Changing a squad's Kind in the inspector moves the dial to the new kind's starting value only when it still
  stands at the old kind's starting value (so a value Aedan set by hand is never thrown away). It is one undo step
  with the Kind change. (My call.)
- Like every Army setting it can't be keyframed, followed or varied.
- A squad saved by the first build has no value for it. Old scenes needn't look the same; the builder picks how it
  resolves (the kind's starting value if the settings system can tell a missing value, else one card default).
- `SquadSetup` gains `order: f32`. `Setup::mended` clamps it to 0..=1 and turns a value that isn't a number into the
  kind's starting value.

### 2. What the squad still does, and the three things that change

`think.rs` keeps every habit, distance and number it has. Three things change in how the plate of places moves:

- **Turning.** The places come round at `mix(base * 1.6, min(base, 2 * speed / (half_width + spacing)), order)`
  radians a second (`base` is today's 1.4, riders 2.4; `half_width` is the widest living place from the middle).
  A wide drilled block's places turn slower than a narrow one's. The fighters still have to walk there, so the line
  bends as it comes round.
- **About turn.** When the way it wants to face is more than 2.2 radians from the way it faces and `order` is above
  0.35, the squad turns about. A worn block first takes its depth as it now is (its deepest living file) and its
  anchor moves to the middle of that block, forward by `(starting ranks - ranks now) / 2` spacings; then the facing
  flips by half a turn, every fighter's rank and file are mirrored, and the ranks are dressed (below). So no place
  moves on the ground by more than one spacing (only a fighter in a file one shorter than the deepest steps up one).
  Each fighter turns round where it stands, in its own time. The anchor is again the block's middle afterwards, which
  is what `think.rs` measures its distances from.
- **Waiting for its fighters.** The plate moves at `0.92 * speed`, slower while it is turning
  (`mix(1, 0.25 + 0.75 * max(0, cos(turn left)), order)`), and slower when its fighters have fallen behind
  (`clamp(1 - (lag - 5) / 14, 0.3, 1)`, where `lag` is how far the living fighters' middle is from the middle of
  their places). **In a fight** the places stop pressing into the enemy: the plate moves at
  `speed * 0.22 * clamp(1 - (held - 1) / 2, 0, 1)`, where `held` is how far, on average, the fighters who have an
  enemy stand behind their places; past 3 the plate backs up at up to half speed. So the rear ranks stand behind
  the front and step up as it moves, and nobody is crushed through.
- **Backing away** (archers keeping away, riders giving ground) no longer turns the plate's back to the enemy. The
  plate keeps facing the threat (turning to it at 1.2 radians a second) while it moves away; the fighters turn and
  walk, and face the enemy again when they stop.

### 3. The fighter

Every fighter gets, once, from its Luck (never changing): a **pace** (0.88 to 1.12 of its kind's speed), a
**reaction time** `wit` (0.08 to 0.48 s) and a phase for the drawing's sway. Each step it does these in order.
Every number is the sketch's.

**Eyes.**
- *Near look, every step:* the nearest enemy within 14 (archers 24). Within 13 counts as the squad's contact, as
  today.
- *How far it will leave its place for an enemy* (`sight`): `mix(75, 14, order)`, riders 10 more. In a fight it
  grows while the fighter has nobody to fight, by `mix(18, 6, order)` a second, up to `mix(80, 26, order)`: this is
  what makes the free ends of a longer line fold in round a shorter one. A charging squad's is at least 30. A squad
  going round, keeping away or waiting: 9. Shooting archers and a squad with nothing to fight: 14.
- *Its own enemy, re-picked every `0.35 + 0.8 * wit` seconds* (and at its next step when its enemy falls or gets
  beyond `1.25 * sight + 4`, unless it is in the middle of a lunge: then that pick is skipped and the next comes
  after the usual wait, so a fighter that has just felled someone takes a breath of about half a second): the enemy within `sight` with the lowest score. The score is the distance, plus 5 for each
  *other* friend already on that enemy beyond the first (the fighter never counts itself), plus `order * 0.8 *` how far the enemy is to one side of the
  fighter's file (the drilled fight who is in front of them), less `6 * (1 - 0.7 * order)` when the fighter is
  outside that enemy's front (an open back), less 4 for the enemy it already has. Ties go to the lower fighter
  number. The same look also remembers the nearest enemy within 60 to look at.
- It learns its squad's new facing every `0.15 + wit` seconds, not at once.

**With an enemy of its own.**
- *In reach* (`reach + the enemy's body`): it turns to the enemy at its kind's turn rate. When its wait is over, it
  isn't staggered and it faces within 0.9 radians, it **lunges** (0.26 s). Halfway through, if the enemy is still
  alive and within reach plus 2, the strike is settled with today's odds (`strikes::strike_odds`, nothing changed).
  The wait before the next is 0.5 to 1 s plus the lunge. While in reach a loose fighter shifts sideways at
  `2.2 * (1 - order)` (odd and even fighter numbers go opposite ways), and anyone closer than reach less 1.8 gives
  ground at 5.
- *A strike that lands:* the struck fighter is knocked back along the blow (9 units a second, 30 for the first
  strike of a rider's charge, times 0.4 if the struck is a rider) and is staggered for 0.25 s. A strike that misses
  nudges the striker back (3). A rider whose charge fails on spears is knocked back 20, staggered 0.5 s and stopped.
  A knock fades by a fixed factor each step (0.8607, which is exp(-9/60) written as a constant).
- *Out of reach:* it closes in at its pace, a quarter faster when more than 8 away. If a friend stands in the way
  (within 7 ahead and 2.6 to the side), a squad with `order` 0.75 or more waits at its place, and a looser one goes
  round (mostly sideways, at 0.8 of its run).

**With no enemy of its own.**
- *Its place:* the place in the plate, plus its own small wander (up to `0.8 * (1 - order) *` spacing each way,
  drawn afresh every 3 to 7 s), so a loose squad stands staggered and shifts about.
- *Setting off:* a fighter at rest sets off only when its place is more than `1.2 + free` away
  (`free = 1.1 * (1 - order) * spacing`), and then only after `wit * (1 + 0.3 * its rank)` seconds. So a move
  ripples from the front rank back. It is at rest again within `0.7 + free / 2` of its place once the plate stops.
- *Walking:* the plate's own velocity times its pace, plus a pull to its place of `3 * max(0, distance - 0.6 *
  free)`, capped at 1.05 of its pace (1.25 when more than `4 + free` behind).
- *An archer that is crowded* (a foe that isn't an archer within 24 and further than 9, squad not cornered) steps
  straight back from it on its own, whatever the squad is doing.
- *Shooting:* when its wait is over and it stands nearly still, an archer glances at three living fighters of the
  squad's target, takes the nearest, and **draws** for 0.35 s facing it. Then it looses if that fighter is alive and
  within range plus 25. Arrows fly and land as today.

**Facing.** Aiming: at its mark. With an enemy: at it (once within 16, else the way it runs). Walking faster than
0.3 of its kind's speed: the way it walks, at twice its turn rate. Standing: a squad with `order` under 0.7 looks at
the nearest enemy within 55; a tighter one faces the way its squad faced when it last looked.

**Legs.** A foot soldier's velocity changes by at most 70 units a second each second. A **rider** can't step
sideways: it turns towards where it wants to go at `3.6 - 1.9 * (speed / top speed)` radians a second, speeds up at
34 and slows at 70, goes slower the more it has to turn (`max(0.3, cos)`), and only shuffles (under 3 units a
second) without turning.

**Ranks close up** (`order` above 0.35, whenever one of the squad falls, and after an about turn): in every file
the living step forward to fill gaps; empty files close towards the middle; while the deepest file is two or more
deeper than the shallowest, its last fighter moves to the shallowest. The front rank's distance ahead of the
anchor never changes. Each fighter then walks to its new place by the rules above.

### 4. How it goes into `bpe-army`

- **Keep the engine's discipline.** The sketch changes fighters in place as it goes. The engine doesn't: every
  stage reads the battle as the last stage left it and gathers its writes (`docs/notes/army.md`, "A step"). So a
  fighter's deed gains its new velocity, timers, own enemy, a strike that landed with its knock and stagger, and a
  drawn arrow; hits, knocks and staggers on one fighter are summed and land in fighter order in the hits stage;
  ranks are dressed in that same stage, squad by squad, after the falls; an about turn is part of the squad's
  `Thought` and lands with the other thoughts. "How many friends are on that enemy" is counted from the last step's
  enemies before fighters act.
- **Luck.** Pace, wit, phase, the first pick's wait (0 to 0.5 s), the first wander's time (0 to 3 s) and the first
  wander are draws for (Luck, step 0, fighter, what for). Later picks wait a fixed `0.35 + 0.8 * wit`. Every other
  new draw (each new wander and its time, the three glances) is a new `For::…`. No shared stream.
- **Maths.** `bpe_core::maths` only. The knock's fade is a constant, not an `exp`.
- **What a wide look costs.** The wide look (up to 80 units) runs only when a fighter re-picks, about twice a
  second, and fighters' picks fall on different steps. The near look runs every step and is about today's cost.
- **Handed out for drawing:** each fighter's lunge (0 to 1), whether it is drawing a bow, the step it was last
  struck, whether it is at rest, and its pace and phase; and a short list of strikes (where, which step, landed or
  not). `Squad` keeps its fields.
- `SquadState` and its words don't change.

### 5. The drawing (`bpe-kit/src/things/army/draw.rs`)

- A striking fighter and its spear thrust forward for the lunge and pull back.
- A struck fighter flashes pale for a moment.
- Where a strike lands, a few short orange rays; where it misses, grey ones. They last a quarter of a second.
- An aiming archer shows a drawn bow with the arrow on it.
- A fighter at rest sways a little (a few degrees, each to its own beat, less the tighter the squad). This is
  drawing only, worked out from the step and the fighter's phase, and never read by the battle.
- Nothing here needs a new list in `Frame`: they are the marks army scenes already draw.

### 6. The editor

Only the new slider on the Squad card, with the Kind rule in section 1. Placing, playing, the status line and Show
what squads are doing stay as they are.

### 7. Checks

Only what this build needs. Tests check what a watcher would notice, never who wins.

- **Same every time.** `golden-army.txt` is made again (every line changes). Debug and release must still give one
  file, and going back in time must still replay exactly.
- **Nobody moves in unison.** A drilled squad made to turn: midway, its fighters' facings are spread out, and they
  did not all set off on the same step. A squad on the march: its fighters don't share one speed.
- **An about turn.** An enemy placed straight behind a drilled squad, whole and worn: on the step it turns about no
  fighter's place moves by more than one spacing, and all its fighters face the enemy within 2 s.
- **Their own enemies.** In a line fight it never lasts a whole second that one enemy has four fighters on it while
  another in their reach has none.
- **Ranks close up.** After a front-rank fighter of a drilled squad falls, someone stands in its place within 2 s.
- **Nobody is crushed through.** Two deep drilled blocks fighting: no two bodies overlap deeply, and the rear ranks
  stay behind the front.
- **The longer line folds in.** A long line against a short one: after 10 s some fighters from the long line's free
  ends are fighting at the short one's side.
- **Archers step back alone.** A single enemy walked up to one end of an archer line: the archers nearest move
  away while the squad is still shooting, and the far end keeps shooting.
- **Riders are horses.** A moving rider's heading never turns faster than 3.6 radians a second, and its own legs
  (its velocity before knocks and pushes) never carry it sideways faster than a shuffle.
- **The dial does something.** The same squad at 0 %, 50 % and 100 %: how far fighters stand from their places on
  the march grows as the dial falls.
- **The first build's rule tests still hold** where the rule is unchanged: riders never charge ready spearmen, ride
  down archers, wait then go round a busy squad; archers stop in range and shoot, keep away then stand when
  cornered; arrows never hit their own side; nobody runs with the switch off; battles end; nothing is ever not a
  number or off the field; no fighter jumps in one step.
- **Speed.** The speed test on Aedan's PC again. Target: 4,800 fighters still step several times faster than real
  time (*estimate until measured*; the sketch, in a browser, runs 700 fighters about 24 times faster than real
  time).
- **Editor.** The slider shows, saves and opens again; changing Kind moves an untouched dial and leaves a touched
  one.
- **Picture.** The Army scene in `full_size_look.rs` at a moment with lunges, a drawn bow and a spark, looked at
  full size before the pull request.

### 8. Where the code goes

- `bpe-army`: `setup.rs` (`order`), `battle.rs` (fighter state, deeds, the hits stage, dressing), `think.rs` (the
  three changes to the plate), `act.rs` (the new fighter; the first build's fighter is removed, not kept beside
  it), `luck.rs` (new `For`s), tests and the golden.
- `bpe-kit`: `modules/army/` (the setting), `things/army/` (`setup_of` passes it on; `draw.rs`).
- `bpe-studio`: the Kind rule for the dial, and its tests.
- Docs: `docs/notes/army.md` gets "Part C: fighters on their own (as built)". This file goes to
  `docs/superpowers/specs/2026-12-02-army-own-fighters-design.md` and the sketch's rules to
  `docs/superpowers/plans/army-mode/own-fighters-sketch-sim.js`.

## The other Army thread

Another thread is adding the camera's zoom-out and a plain white ground. Build this from main as it stands when the
build starts. Both builds change `things/army/draw.rs` and `look.rs`: tell that thread which files this one touches,
and whichever merges second takes the other's changes in. The marks added here (the pale flash, orange and grey
rays, the drawn bow) were chosen on the sketch's white ground and must read on it; judge the full-size picture on
the white ground once it is on main. Zoom-out means far bigger battles, so the speed check matters more than before.

## Parts

One part, one pull request, one merge: the engine, the setting and the drawing together, because none of them is
worth testing alone. The program is built and installed only when Aedan asks for it in the project chat.

## Edge cases

- **A squad of one:** no ranks to dress, and the dial only changes how far it goes for an enemy.
- **`order` at or under 0.35:** ranks are never dressed and the squad never turns about; its fighters keep the
  places they started with.
- **A fighter's enemy falls mid-lunge:** the strike is not settled, and it lets that enemy go at
  once; it looks for another after its usual wait (0.35 + 0.8 x its reaction time), as in section 3.
- **A staggered fighter** can't start a lunge, but one already begun still lands.
- **A knock at the field's edge:** the fighter is kept on the field as today.
- **Every fighter of a file falls:** the file closes; the block is re-centred on the anchor.
- **A block wider than the field:** squeezed on as today; its fighters then walk to places they can't all reach, and
  the squad waits for them (`lag`) without stopping for good (it never goes below 0.3 of its speed).
- **A squad whose target switches back and forth across the about-turn line:** after turning about, the turn left
  is under 1 radian, so it can't turn about again at once.
- **Cornered archers** stand and fight as today; a crowded archer of a cornered squad doesn't step back.
- **Squads can run away** on: runners run as today, with none of the new rules.

## Things not to do

- Don't change who attacks whom, any kind's numbers, or the strike and arrow odds.
- Don't tune anything to change who wins. Battles will come out differently from the first build; that is expected.
- Don't copy the sketch's change-as-you-go order into the engine.
- Don't keep the first build's fighter as a hidden mode.
- No scripted moves, no orders, no keyframes on squads.
- Don't add the ideas listed under "Not in this build" while here.
- No example Army scenes.

## After this build

Each with its own short brainstorm, and only after Aedan has tested this one: riders that charge through, pull out
and come round again; squads that keep a line with their neighbours; the Mind (the dial in this build is its first
setting); then saving a video and sound.

## Calls I made that Aedan didn't

The dial's name and its 0 to 100 % range, the Kind rule, a worn block's anchor moving at an about turn, one part instead of two, removing the first
build's fighter, and leaving out the ideas under "Not in this build".
