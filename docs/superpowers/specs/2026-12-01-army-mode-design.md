# Army mode: battles that fight themselves (design)

Owner: Aedan. Brainstorm thread from 2026-11-26 ("Shape the advanced army clash mode"). Idea pages, with Aedan's picks
in each page's `picks` store:

- https://claude.ai/artifact/JYKzgPf4zq94j4pTTcAdyG: the advanced army clash, with live sketches of the squad AI.
- https://claude.ai/artifact/VxHkiykAUfCE9qQEsLpH5P: the editor, with a working sketch of placing pieces and changing
  a squad's Mind.
- https://claude.ai/artifact/91uXvFJW1ESrq6nQpiddJB: Crowds and Armies, the first idea page.

Copies of all three are in the project files under `ballphysics/new-modes/`.

Every number marked *estimate* or *target* is unmeasured. Lines marked **(My call)** are choices Aedan was not asked
about. They are cheap to change before the part that builds them. Aedan asked for this design to go to a new thread
for a review and another round of brainstorming (2026-12-01), so it is a draft for that round, not yet approved.

That review round ran on 2026-12-01 in a second thread. It added the calls marked **(Review call)**, which fill gaps
the first draft left. It also put six choices and eight quick calls to Aedan on
https://claude.ai/artifact/8eAhLQGhhPkQqo3PnDfcrU (copy in the project files at
`ballphysics/new-modes/army-design-review.html`). "The review round" at the end lists what is waiting on Aedan.

## Intent

Aedan liked the army clash idea and asked for a more advanced version of it. Then:

- 2026-11-26: "Rather than have scripted events and orders, I'd like the units to have their own advanced battle AI.
  Maybe there could be options to change how a group of units behave, but they should act on their own. That way it
  feels more like a simulation and less like a scripted video."
- 2026-11-26: "They don't have to stay in time with music. The quality of the simulation itself comes first."
- 2026-12-01: "For the eras, let's just start with Ancient and add the other eras later so we can get the systems
  good first."
- 2026-12-01: "I don't want generals for now, just squads." And on the editor: "Each unit and squad is a piece you
  can place. You can modify the Mind of each squad individually."
- 2026-12-01: "The purpose is to have the freedom to place whatever units on either side however I want. That makes
  for the most interesting battles."

So the mode is a battle simulator first and a video maker second. Aedan places any units on either side, in any
numbers, anywhere, and sets each squad's Mind. From then on the squads decide everything themselves. Aedan never
places an order, a timed event or a beat. To get the battle Aedan wants, Aedan changes the setup and the minds, runs
many quick drafts, and picks the one worth keeping.

Success: Aedan picks **Army** for a new scene and paints a field with a hill and a river. From the tray, Aedan drags
out three blocks of Blue spearmen, Repeats an archer squad along the back, and drops a single war elephant on the
flank. Aedan Mirrors Blue's side to Red and swaps Red's spearmen for riders. Aedan then selects every Red squad and
gives them the Swarm mind. The battle plays live. With **Show thinking** on, each squad says what it is doing, such as
holding, going round, or charging the archers' flank. Aedan runs 40 drafts, sees that Blue won 27 of them, and opens
one where Red's riders broke Blue's line from behind. Aedan scrubs it, then exports an mp4 with the battle's own
sound. The battle in the mp4 is exactly the one that was scrubbed.

## Goals (Aedan's picks)

| Pick | What it means here |
| --- | --- |
| Freedom to place | Any unit kind, any number, either side, anywhere on the field. Nothing forces two sides to be even, and no budget or points limit. |
| A tray of pieces | The tray above the field holds one piece for each kind. Click to drop one unit. Drag to lay out a squad of any size. Drag a squad's edges later to make it wider or deeper. |
| A unit on its own is a squad of one | One elephant, one catapult or one archer placed alone is a squad of one, with its own Mind. |
| The Mind card | Select a squad and its Mind card shows in the inspector, like every other card. It has the ready-made minds as chips at the top, the dials below, then Goal, Likes to hit and Keeps away from. |
| Select many, change them together | Drag a box round squads, or Shift-click them. The Mind card then changes every selected squad at once, and a setting they don't share shows as mixed until it is set. |
| Repeat a squad in a row | Repeat makes copies side by side or one behind another, with a gap. Each copy is its own squad with its own Mind. |
| Mirror one side for the other | Copy one side's whole setup to the other, turned to face it. This is how "Change their minds" battles are set up. |
| Free battle, Change their minds, the siege | All three kinds of battle can be set up. They are things the mode can do, not built-in scenes. |
| Settings for each group | The dials: Aggression, Cunning, Courage, Discipline, Teamwork, Chase the runners, Focus. Fighter settings can vary across a squad's fighters. |
| Ready-made minds | Shield wall, Hammer and anvil, Swarm, Hit and run, Turtle, Ambush, Last stand, Berserk. A ready-made mind writes its values into the card once, and every value stays Aedan's to change. |
| Goals, not orders | Each squad's Mind has a goal: Win the fight, Hold a place, Take a place, Guard a squad, Last stand, and Take or Hold the castle. The squad works out how to reach it. |
| Only what they can see | Hills, forests, dust, fog and night block sight. Squads act on what they see and on what their side has passed on, with a delay, so ambushes work. |
| Weight and momentum | Heavy bodies shove light ones. A charge hits with its speed and weight, throws fighters aside and slows with every body it hits until it bogs down. |
| Facing and turning | Fighters and blocks take time to turn. Shields only cover the way they face. Hits from the side and rear hurt more and shake a squad more. |
| The crush | In a packed fight the push from behind squeezes the front. Fighters can't step back and can barely swing, and a crowd can be pushed off a ledge or into a river. |
| Ground matters | Hills slow climbers, give height to archers and add speed to a downhill charge. Mud and fords slow movement. Rivers and bridges make chokepoints. Forests break up formations and hide squads. |
| Big numbers | Tens of thousands of fighters (to be measured), hundreds of squads with their own minds, and reserves that come on from beyond the field's edge part-way through. |
| Sieges and destruction | Walls made of blocks that crack and crumble, gates, towers, ladders, rams, siege towers and catapults. Rubble and dust stay where they fall. |
| Sound from the battle | Every sound comes from something that happened, at the moment it happened: weapons, bowstrings, slings, hooves, wheels, elephants, catapults, falling walls, war cries and the roar of the fight. |
| Weather and time of day | Rain, fog, wind, and day, dusk or night with torches. |
| Ancient era first | Spearmen with big shields, swordsmen, archers, slingers, riders, chariots and war elephants, with catapults, rams, ladders and siege towers for sieges. Other eras come later on the same systems. |

## Non-goals (for now)

From Aedan's "No", "Later" and unpicked choices:

- **Generals.** No general, no army-wide plan, no tasks handed out. Each squad decides alone. A side is a name, a
  colour and who it fights.
- **Panic spreading.** A squad's morale comes only from what happens to that squad. Seeing a neighbour run away
  does not shake it.
- **Running out of arrows.** Archers and slingers never run out.
- **Friendly fire.** Arrows, sling stones and catapult stones only hurt the enemy. (A rampaging war elephant is a
  separate case, below.)
- **Tiredness and wounds.** A fighter moves and strikes the same until it falls.
- **A little personality.** Fighters of one squad are not randomly braver, faster or more cowardly. A squad's
  fighter settings can still vary on purpose across its fighters, as Vary across balls does.
- **Armies that practise.** No background training of minds.
- **Camera director, slow motion, close-ups and replays.** The camera is still, follows a path, or follows the
  thickest fighting.
- **Heroes and duels.** No named champions.
- **Tiny bodies up close.** Fighters are drawn as clean marks at every zoom.
- **Counts and the end card** are Later.
- **Fair fights** is a Maybe. Only the win count that the drafts give anyway is in (section 5). The "make it close"
  helper and the upset finder are not.
- **Not picked on the editor page:** ready-made squads in set sizes, painting fighters with a brush, a Mind card
  that opens on the field, and mind names shown over squads with a stamp.
- **Eras other than Ancient**, and mixed matchups.
- **Beat syncing.** Nothing in a battle follows the tempo or bars.
- Text, Balls, Water things and Rules in an Army scene.

## Anti-goals

- **No scripting by the back door.** No setting may say "do X at time T" to a squad. Settings describe what a squad
  is like and what it wants. Weather can change over time on keyframes, because weather is the world, not an order.
  A reserve's "Not before" time only stops it coming on sooner; the squad still decides when (section 2).
- **A battle that looks dumb is a failure even if every test passes.** For example: squads that jitter between two
  choices, blobs that melt into each other with no front line, fighters walking through each other or through
  walls, archers shooting at nothing, battles that never end, or every squad doing the same thing whatever its mind.
- **The editor never limits the setup.** No budget, no balancing and no "you need at least one of each". An odd
  setup, such as 1,000 slingers against three elephants, must be as easy to make as an even one.
- **An export must never differ from what was scrubbed**, and a draft must be the same battle when it is opened.
- Balls and Water scenes must not change: the same goldens, pinned pictures and sound.
- Speed and size numbers given to Aedan as facts are measured on Aedan's PC. An estimate is always called one.

## Constraints from the project

- Every thing owns its settings: nothing is shared, linked, inherited or locked. Copies made by Repeat and Mirror are
  ordinary copies. A ready-made mind is written into the card, as "Use a liquid…" writes a ready-made liquid in Water
  mode (`docs/notes/water.md`, part 4.3a).
- Editor colours come only from `style/` tokens. Controls are named for kittest. No `ComboBox`.
- Windows-friendly code, cross-built with MinGW. Aedan never runs commands.
- Code that decides the battle never calls the platform's `sin`, `exp`, `powf`, `atan2`, `mul_add` and the like. It
  uses `bpe_core::maths`, so a battle is the same on Aedan's Windows PC and in the cloud.
- Tests that draw run on Aedan's card in CI. Pinned pictures refresh only through "Refresh GPU pictures".
- The chooser, a mode's own stage, the timeline, Camera, export, Video mode, Effects and Grade all exist already from
  Water mode, and an Army scene follows the same paths.

## Approaches considered

1. **A new battle engine on the processor, in its own crate.** **(My call.)** Aedan handed over the how and was told
   it in the thread on 2026-12-01. The battle steps on the CPU, spread over all its cores in a fixed order, with the
   same maths everywhere. A battle is then the same every time it runs, on every computer. That is what makes
   drafts work: a draft found in the background is exactly the battle that plays when it is opened. A squad's
   decisions are branchy, and each one reads a lot of the battle, which suits the CPU. The cost is size: the CPU
   reaches tens of thousands of fighters, not millions (*estimate*; part 2a measures it).
2. **Fighters on the graphics card, as Water's drops are.** Many more fighters, but every decision needs the
   fighters' state read back from the card. The card's results can also differ by driver and card, so a draft found
   in the background might not replay as the same battle. Picking a draft is how Aedan gets the battle wanted
   without scripting, so this was dropped.
3. **Fighters as things in the ball engine.** It reuses the most, but the 240 Hz staged loop is built for a few
   thousand balls with cards each. Thousands of fighters with leaders who think would fight it at every turn.

## The design

### 1. Scene kind and the Army scene's things

- `SimKind` gains `Army`. The chooser gets a third tile, **Army**. Unlike Water, it offers no looks yet (section
  8), so it goes straight to an empty field. File > New shows the same chooser.
- The root is the same Scene settings thing, with its Video, Picture and Sound cards. Settings that mean nothing in
  a battle are hidden, as in Water.
- Things in an Army scene:

| Thing | What it is | Cards |
| --- | --- | --- |
| Scene settings (root) | The battle as a whole | Video, Picture, Sound, **Battle** (luck, when it ends, the video's length, drafts), **Weather**, Effects, Grade |
| Camera | Shared with the other modes | Shot, and in part 11 a path and Follow the fighting |
| Field | The ground, one per scene | **Ground** (size, painted ground kinds, hills), **Look** (how the ground is drawn) |
| Side | Blue or Red: a name and a colour. Two sides | **Side** (name, colour) |
| Squad | Fighters of one kind under one leader, inside a Side. A unit placed alone is a squad of one | **Unit** (kind, how wide, how deep, spacing, formation), **Fighters** (health, armour, attack, reach, speed, weight, shield, range), **Mind** (ready-made minds, dials, goal, likes and keeps away from), **Start** (on the field, or in reserve beyond an edge) |
| Wall | A pen-drawn stretch of wall with a height (part 8) | **Line**, **Wall** (stone, height, strength) |
| Gate, Tower | Pieces placed on a wall (part 8) | **Piece** |
| Folder | Grouping | none |

- A Squad's kind fills its Fighters card with that kind's values when it is made (section 2's table). They are then
  the squad's own values, so a squad of spearmen can be made faster or tougher than any other.
- Catapults, rams, ladders and siege towers are squad kinds: a crew and their engine, under one leader.
- Moving a squad from one Side to the other in the tree is allowed and changes its colour and who it fights. That is
  part of the freedom to place anything on either side.
- New `SlotId`s for the new cards, with `SlotId::in_sim` and `shown_in` as Water has. `ThingKind::in_sim` keeps the
  Army things out of other scenes, and the core refuses a thing of the wrong kind as it does for Water.
- Keyframes work on the Weather card and on the look settings. They are not offered on Mind, Unit, Fighters or
  Start settings, because a keyframe there would be a scripted order (the anti-goal). Follow sound, light and health
  are not offered.
- **Vary across fighters** on a Squad's Fighters card works like Vary across balls (`"<key>~to"`, `~by`, `~ease`),
  from the front rank to the back or from one end of the line to the other. **(My call.)** It is what Aedan's
  "every setting can vary across the units in a group" means for settings that belong to fighters. A squad's Mind is
  one leader's mind, so it does not vary.

### 2. The battle engine (`bpe-army`)

**Scale.** Sizes are in metres and times in seconds, taken from real figures, with missile ranges shortened so a
one-screen field reads well on a phone. A one-screen field is about 100 m wide (*estimate*; part 2a tunes it against
the sketches, and Aedan's pick on "how close" in the review round sets it).

- **(Review call.)** At that size one screen holds hundreds to a few thousand fighters. Tens of thousands need the
  bigger fields and the moving camera of part 11.
- **(Review call.)** A one-screen battle of a few hundred fighters with ordinary minds should last about a minute
  (*target*). Strike rates, health and morale are tuned towards that at the checkpoint, because a battle that is over
  in ten seconds or drags for five minutes makes a poor video.

**The step.** A fixed step of 1/60 s (*estimate*; part 2a may choose 1/120 s if the crush needs it). Each step runs
in stages in a fixed order:

1. Sort the fighters into a grid by place.
2. Fighters decide.
3. Contacts and pushes.
4. Strikes.
5. Missiles.
6. Squads that are due to think think.
7. The step's events are written down.

Work inside a stage is split across the cores, but each fighter writes only its own state, from the state of the step
before. Sums that gather from many fighters, such as hits on one target or pushes on one body, are added up in
fighter order. Luck comes from a hash of (seed, step, fighter, purpose), never from a shared random number, so the
result does not depend on which core did what.

**Restart points.** The whole battle state is copied every second (*estimate*). Scrubbing goes back to the restart
point before the playhead and steps forward, so any moment is a short step away.

**The unit kinds (Ancient).** Part 2a fills in the starting values and tunes them until the battles look right. The
table says what each kind is for.

| Kind | Body | Is good at | Is weak against |
| --- | --- | --- | --- |
| Spearmen | Big round shields, long spears; close ranks | Holding a front; stopping riders, chariots and elephants head-on | Flank and rear attacks; arrows when not in Turtle |
| Swordsmen | Shields, short swords; looser ranks | Breaking a spear line in close fighting; rough ground | Riders in the open |
| Archers | Light; long range, arcing shots | Wearing down slow blocks from far away | Riders; anything that reaches them |
| Slingers | Light; shorter, flatter, quicker shots | Light troops and skirmishing | The same as archers |
| Riders | Horse and rider; fast, heavy in a charge | Charging flanks and rears; catching archers and runners | Spears in front; forests |
| Chariots | Two horses, a driver and an archer; very fast, slow to turn | Shooting on the move, then a crashing charge on open ground | Hills, forests, mud; spears in front |
| War elephants | Huge and heavy, with a crew | Pushing through lines and throwing fighters aside | Skirmishers who keep away; going wild when badly hurt |
| Catapult | Stone thrower and crew | Walls and packed blocks, from very far | Anything that reaches it |
| Ram, Ladders, Siege tower | Crew and engine (part 8) | Gates; climbing walls | Defenders above them |

**Level 1: each fighter.** This runs every step and is kept cheap.

- **Its place.** Out of a fight, a fighter steers to its slot in the squad's formation and keeps its spacing.
- **Its foe.** When the squad is fighting, a fighter picks a foe close in front of it. Teamwork makes it prefer a
  foe that a friend is already fighting. Focus makes it keep that foe rather than switch.
- **Its strikes.** A strike lands by attack against defence. The target's shield blocks more on the side it faces.
  Damage is attack less armour, more from the side and much more from behind. A charge adds the closing speed times
  the charger's weight to its first strike.
- **Bodies.** Every body is a circle with a weight. Riders, chariots and elephants are bigger circles. Bodies push
  apart by weight, so heavy pushes light. A moving heavy body hands on its momentum. It shoves fighters and knocks
  them down, and a knocked-down fighter is out of the fight for a moment. The charger slows with every body it hits
  until the charge bogs down.
- **Passing through friends.** **(Review call.)** Fighters in Loose formation (archers, slingers and other
  skirmishers) can filter through a friendly squad that is not in a fight. The two squads' bodies push apart softly
  instead of hard, and the squad passed through loses a little of its order for a moment. Without this, archers
  placed in front of spearmen could never fall back behind them, and one of the most common setups would jam. Bodies
  of enemies, and of friends who are fighting, stay hard.
- **Facing.** Each fighter turns at its kind's rate: infantry quickly, riders slower, chariots and elephants slowly.
  Walking backwards is slow. A block that wheels round loses its order for a moment.
- **The crush.** Each body keeps track of the push it is under, and in a packed fight the push from behind builds up
  at the front. Above one level, a fighter can't step back and strikes less often. Above a higher one, it is hurt,
  and it can be pushed over a ledge or into deep water.
- **Shooting.** Archers, slingers, chariot archers and catapults shoot at the target their squad chose. They aim at
  a fighter near that squad's middle, with a spread that grows with range. Missiles fly in an arc, drawn with height
  and a shadow. They drift with the wind and hit an enemy where they come down, never a friend. Shields facing the
  shot stop most arrows, and a Turtle stops nearly all. Missed arrows stay in the ground for a while.
- **Shooting into a fight.** **(Review call.)** A missile that comes down within a body's width of a friend is a
  miss, and a shooting squad scores a target lower when that target is tangled up with friends. With no friendly
  fire, shooting into a close fight would otherwise be a free win for whoever has archers.

**Level 2: each squad.** The squad's leader thinks about three times a second, each squad on its own beat so they
don't all think on the same step.

- **The leader is not a body.** **(Review call.)** The squad thinks as long as one of its fighters is alive. No
  single fighter is the leader, so nothing special happens when any one of them falls.
- **What it knows.** What this squad can see, and what its side has passed on to it (section 4).
- **What it weighs.**
  - Nearby enemy squads: their kind, strength, order and morale, and which way they face relative to us (are we on
    their flank?).
  - Nearby friends, and threats coming: riders closing in, arrows landing on us.
  - Our own strength, order and morale, the squad's goal, and the ground.
- **What it can do.**
  - Hold, advance, attack or charge.
  - Go round, to an enemy's flank or rear, away from its front.
  - Shoot, or keep away (for skirmishers when something closes in).
  - Wait out of range for a chance, as the sketch's riders do.
  - Fall back, regroup, guard (stay by another squad), or chase the runners.
  - Look for the fight, when it knows of no enemy (section 4).
  - Run away and rally, which are forced on the squad by its morale.
- **How it chooses.** Every choice gets a score from the situation and the squad's Mind, and the best one wins.
  - A charge, for example, scores higher with more Aggression and with better odds in the clash. The odds are our
    weight and speed against their front, better if we hit their side or back, and better if they are already busy.
    It scores lower when spears face us.
  - Cunning makes flanks and matchups count for more, and makes the squad look further ahead, to where the enemy
    will be, not where it is.
  - Teamwork makes it keep in line with friends next to it, not run ahead alone, and help a friend being flanked.
  - Courage sets how much danger counts.
  - Chase the runners sets how far it follows a broken enemy instead of turning back to the fight.
  - **Likes to hit** and **Keeps away from** add to or take from the score of going for a kind.
  - The **Goal** adds to the choices that serve it. With Hold a place, staying in the ring scores high. With Guard a
    squad, staying near that squad scores high.
  - Discipline sets how long the squad sticks to a choice and how closely it keeps its formation.
- **No jitter.** The choice in hand gets a bonus for a short while, longer with more Discipline. A squad therefore
  doesn't flip between two choices that score nearly the same. "Squads that jitter" is a failure (anti-goals), and
  part 2b's checks count it.
- **Moving.**
  - A squad moves as a whole: a centre, a facing and a formation.
  - It finds a path round walls, rivers, cliffs and friends on a coarse grid of the field.
  - It narrows to a column for a gate, a bridge or a gap between woods, and widens again after.
  - Formations: Block, Line, Wedge (riders), Loose (skirmishers), Turtle (shields all round and overhead) and Column.
    A squad may change formation itself when its Mind lets it, for example to Turtle under arrows.
- **A squad of one.** A lone unit thinks with the same choices as any squad and has its own Mind. A lone elephant
  can charge a line, and a lone catapult picks its own targets.
- **Reserves.** A squad whose Start says "In reserve" waits beyond an edge of the field. It comes on when its own
  Mind judges that its side needs it: a friend near its edge is losing, or its goal's place is under attack.
  "Not before" only stops it coming on sooner.

**The edge of the field.** **(Review call.)** Only a squad that is running away, or a body that is pushed, crosses
the edge. Every other choice treats the edge as a wall. A skirmishing squad that keeps away from an enemy slides along
the edge and can be cornered there.

**Morale.** Each squad has its own.

- It drops with the squad's own losses (recent and in all), with hits to its flank and rear, with a charge landing on
  it (more for a heavier charge), and with being outnumbered where it fights.
- It rises when the squad is winning its own fight, and slowly while it is out of the fight.
- Courage scales every drop.
- Below a break point the squad **runs away**: away from the threat and off the field. Any enemy whose Mind chases
  runners chases it.
- A squad that gets clear of enemies may **rally** and form up again. That is more likely with more Discipline and
  near friends who are still fighting in good order.
- A squad that leaves the field is out of the battle.
- What other squads do never changes a squad's morale (no panic spreading). The goal Last stand means morale never
  breaks.

**War elephants going wild.** **(My call)**, as Ancient elephants did. An elephant that is badly hurt may go wild and
run in a straight line, trampling whoever is in the way, on either side. A War elephant squad's Fighters card has
**Can go wild**, on by default. Turned off, a hurt elephant just leaves the field.

**The end of a battle.** A battle ends at the first of these:

- **One side is left.** Every squad of every other side has fallen, left the field, or been running away for ten
  seconds without rallying (*estimate*). The side that is left has won.
- **The castle goal is met** (part 8): the castle is taken, or it is held for the Battle card's time.
- **A standoff.** **(Review call.)** For 15 seconds (*estimate*) nobody has struck, shot or moved to attack. Two
  sides that both only hold their ground would otherwise stare at each other until the time ran out.
- **The Battle card's longest time.**

**(Review call.)** A standoff, or running out of time, is a **draw**. Hold a place and Guard a squad never end a
battle by themselves; they only shape what a squad chooses. The first draft ended a battle when "every squad with a
goal of its own has reached it", which had no clear meaning for those goals.

The end is an event, so the record (section 5) and the video's length can use it.

### 3. The ground (`Field`)

- **Size** in screens wide and tall, as for Water's course. One screen in the first parts; bigger fields come in
  part 11.
- **Ground kinds**, painted with a brush:

  | Kind | What it does |
  | --- | --- |
  | Grass | The normal ground |
  | Road | Faster |
  | Sand | A little slower |
  | Mud | Slower, and it breaks a charge |
  | Ford | Slow, and no formation holds |
  | Deep water | No one crosses; a body pushed in is gone |
  | Bridge | Narrow, over water |
  | Forest | Slow; breaks up formations; hides squads; slows riders, chariots and elephants badly |
  | Rock | No one crosses |

- **Hills**, raised and lowered with a brush.
  - Climbing slows.
  - Higher ground gives archers more range and fighters an edge in a fight.
  - A charge downhill gains speed.
  - Hills block sight.
  - A steep drop is a ledge: bodies pushed over it fall and are out.
- The ground is stored as painted masks and a height map in `bpe-core`, like Water's carving.

### 4. Sight, knowledge and goals

- **Sight.**
  - Each squad sees along lines over a coarse grid of the field (*estimate* 2 m cells).
  - Hills block sight by their height, and a forest lets it in only a few metres.
  - Dust from fighting and catapult hits, smoke, fog and night shorten it.
  - A squad sees as far as its kind does, and riders see furthest.
- **What a side knows.**
  - Each squad keeps a map of the enemy squads it knows about, with where each was last seen and how long ago.
  - A squad passes what it sees to friends near it, and news spreads from squad to squad with a delay that grows
    with distance (the time a runner would take).
  - There is no general collecting it all (Aedan, 2026-12-01).
  - A squad acts on what it sees itself and on what it has heard.
  - **At the start.** **(Review call.)** Every squad begins knowing where each enemy squad stood when the battle
    began, as armies that have watched each other form up would. The exceptions are enemy squads that start hidden:
    in a forest, out of sight behind a hill, or in reserve. From then on that knowledge ages like any other.
  - **Nothing known.** **(Review call.)** A squad that knows of no enemy looks for the fight. It heads for the
    nearest fighting it can hear (fighting is heard further than it is seen, *estimate* three times as far) or the
    dust it can see. If there is neither, it holds. Without this, a squad on a quiet flank would stand still for the
    whole battle, and a battle could fail to end.
- **Ambush.** A squad hidden in a forest, with a Mind that waits (the Ambush ready-made mind), stays still until
  enemies pass close by, then hits their flank.
- **Goals** live on each squad's Mind card:
  - Win the fight (the default).
  - Hold a place.
  - Take a place.
  - Guard a squad (picked from a list of friendly squads).
  - Last stand (morale never breaks).
  - Take the castle, or Hold the castle (part 8).

  A place is a ring on the stage that can be dragged.

  **(Review calls.)**
  - A place is a setting on the squad's own Mind card (a point and a size), drawn as a ring while the squad is
    selected. Several selected squads can be given the same place, and each then owns its own copy of it.
  - Guard a squad on a copy made by Repeat, Duplicate or Mirror points at the copy of the guarded squad when that
    squad was copied in the same step, and otherwise at the original.
  - When the guarded squad has fallen, left or been deleted, the goal acts as Win the fight.

### 5. Drafts, the record and playback

- **Luck.** The Battle card has a **Luck** number (the seed). The same setup and the same Luck always give the same
  battle.
- **Drafts.**
  - **Run drafts** plays 40 battles in the background, each with a different Luck, to their end (*target*; the card
    says how many). They use all the cores the editor isn't using.
  - Any edit that changes the battle makes the drafts out of date. **(My call.)** They then run again on their own a
    moment after editing stops.
  - An edit to the look, the camera, the sound, Effects or Grade never makes them out of date.
- **The drafts strip** on the timeline.
  - It has one bar per draft, coloured by the side that won and as long as that battle lasted. A draw is grey.
  - It shows the win count, such as "Blue won 27 of 40". That count is the part of Fair fights that comes for free.
  - Clicking a bar opens that draft: its Luck becomes the scene's Luck, as one undo step.
- **The record.**
  - Each draft keeps what every squad chose over time.
  - On the timeline, one lane per squad shows its choices as coloured spans with words: advance, charge, go round,
    run away.
  - This is how Aedan finds "the one where the riders went round" without watching all 40.
- **Show thinking** on the stage shows each squad's word, an arrow to where it is going or what it is attacking, and
  a small morale bar.
- **Sight** on the stage shows what the selected squad knows: what it sees now, and where it last saw each enemy
  squad.
- **(My call.)** Show thinking and Sight are drawn on the stage only, never in the video.
- **Playback.** The battle plays live while it can keep up. A bigger battle steps ahead in the background, and the
  timeline shows how far it has got, as Water's Final lane does. Scrubbing anywhere that has been reached is a short
  step from a restart point.
- **Video length.** **(My call.)** By default, the Battle card's **Video length** is "Follow the battle": the
  battle's end plus three seconds. It can be set to a fixed length instead.

### 6. Weather and time of day (part 10)

The Weather card allows keyframes, because weather is the world, not an order.

- **Rain** slows everyone a little and makes the ground slower. It makes bows reach less far; slings don't mind. It
  is drawn as streaks, with a sound bed.
- **Fog** shortens sight. Archers only shoot at what someone on their side can see.
- **Wind** has a direction and strength. It bends arrows and stones and carries dust and smoke.
- **Time of day** is Day, Dusk or Night. At night sight is short and squads carry torches that can be seen from far
  away. The picture is drawn darker, with the torches glowing.

### 7. The editor

**The stage.** Army mode has its own stage (`army_mode/`), as Water does:

- the tool rail down the left edge of the stage, with the active tool's options in a strip above it;
- the tree on the left, with Scene settings, Camera, Field, then each Side and its squads;
- the inspector on the right;
- the timeline below, with the drafts strip and the squads' lanes.

The editor sketch Aedan picked from is the second idea page.

**The rail:**

- **Select.** Click a squad to select it, drag it to move it, Shift-click or drag a box to select many. Delete
  removes the selection.
- **Squad.** This is the tray. The strip shows Blue | Red and one piece for each kind: Spearmen, Swordsmen, Archers,
  Slingers, Riders, Chariot, War elephant, Catapult, plus the siege kinds in part 8.
  - Click the field to drop one unit, a squad of one.
  - Drag to lay out a squad. The box fills at the kind's spacing, and the count shows while dragging, for example
    "9 × 2 = 18 spearmen".
  - Drag a selected squad's edges to change how wide and how deep it is. Drag its turn handle to change which way it
    faces.
- **Ground** brush with the ground kinds, and **Hills** (raise, lower, smooth).
- **Goal place**, the ring for Hold a place and Take a place.
- **Wall** and **Piece** in part 8, and **Camera path** in part 11. A tool that arrives in a later part is greyed,
  with a line saying so, as in Water.

**Squad commands** (on the selection, from a right-click menu and keys):

- **Repeat**: make copies side by side or one behind another, with a count and a gap. Each copy is its own squad.
- **Mirror to the other side**: copy the selected squads, or a whole side, to the other side, turned to face it.
  Mirroring a whole side replaces what the other side had, as one undo step.
- **Duplicate**, **Turn round**, **Move to the other side**, **Delete**.

**The Mind card** (inspector):

- **Use a ready-made mind**: chips for the eight minds. A pick writes its values into the card, or into every
  selected squad's card, as one undo step.
- The seven dials.
- **Goal**, **Likes to hit** and **Keeps away from**.
- With several squads selected, every change goes to all of them, and a setting that differs between them shows
  as mixed.

**Toolbar:** an **Army scene** chip, **Run drafts**, **Show thinking**, **Sight** and **Export**.

**Shared paths.** These work as they do for Water, each getting an Army path in the part that first needs it:

- Undo, Copy Value and Paste Value, Save and Save As, and recovery.
- The Scenes window and Preview final frame.
- Export, Preview final frame, the Scenes window's clips and Video mode. They get their frames through `bpe-cli`'s
  `FrameMaker` and `LiveClip`, which gain an army clip source.

### 8. How a battle is drawn

- **One plain look first.** **(My call)**, because Aedan wants the systems right before anything else.
  - It uses clean marks like the sketches, refined.
  - A fighter is a small body in its side's colour, with its shield edge on the side it faces and its weapon as a
    short line.
  - Riders, chariots, elephants and engines have their own simple shapes.
  - Arrows are short streaks and stones are dots, and both have shadows on the ground.
  - Dust from feet, hooves and wheels is soft and drifts with the wind.
- **The fallen.** **(My call.)** They lie where they fall as flat, darker marks that fade after a while. There is no
  blood (the brainstorm's rule). The Look's **Fallen** setting also offers Fade at once, A puff of dust and A splash
  of paint.
- **The ground** is drawn from its kinds and heights. That means grass, mud, water with a moving surface, and the
  forest's crowns drawn over the fighters under them. Hills are shaded by a low sun.
- **The renderer.** It is drawn into the same `Frame` that Balls scenes use (`bpe-gfx`), so Effects, bloom, Grade
  and Grade mode work as they do elsewhere. Night uses a darker grade and glow sprites for the torches. Real lit
  shadows come later.
- **More looks**, such as toy soldiers or a painted map, get their own brainstorm with mockups once the battles look
  right.

### 9. Sound from the battle (part 9)

- **Events.** The battle writes down events:
  - a strike landing on a shield, armour or a body;
  - a bowstring, a sling or a catapult arm, and a missile landing;
  - hooves and wheels on the move, and an elephant's call;
  - a block of wall cracking or falling;
  - a squad's war cry when it charges, and a squad breaking.
- **Turning events into sounds.** An Army sound path in `bpe-sound` plays the events through its sampler voices
  (`bpe-dsp`'s `SamplerVoice`), each on its exact sample. A sound is panned by where it happened in the shot and is
  quieter further from the camera. Each kind of sound has a few takes, played in turn, so repeats don't sound the
  same.
- **Voice caps and beds.** Thousands of strikes a second can't each be a voice.
  - Each kind of sound has a cap on voices (*estimate* 24).
  - The rest feed a **bed** whose loudness follows how many are happening: the clash of many weapons, the tramp of
    many feet, the drumming of many hooves.
  - **The roar** grows with how many are fighting in the shot.
  - Rain and wind have their own beds.
- **The mix.** Everything goes through the Master (true-peak limiter), as Balls scenes' sound does. An Army Mixer
  card has a level for each group of sounds.
- **Where the sounds come from.** **(My call.)** The starting set is made from recordings whose licence allows
  shipping them in the program, or made in code where no good recording is found. Part 9 checks each licence before
  anything is added. Every sound can be replaced with Aedan's own samples, several per sound.
- **In a video.** An exported Army video carries this sound. In a video it is the clip's scene sound, mixed with the
  video's song as Balls clips are.

### 10. Sieges (part 8)

- **Walls** are drawn with the pen (Water's Pen tool, reused) and are made of stone blocks, each with its own
  strength. A catapult stone cracks the blocks it hits, and the cracks are drawn. A broken block becomes rubble: a
  slope that can be climbed slowly, with dust that settles. Rubble stays.
- **Gates** are strong, and a ram breaks them. **Towers** stand higher, so archers on them reach further.
- **The wall walk.** Defenders stand on the wall, above the attackers, behind cover that stops many arrows. Height
  uses the same height map as hills, so walls, towers, rubble slopes and hills all work the same way.
- **Ladders** are carried by an attacking squad, set against the wall and climbed one fighter at a time. Defenders
  at the top can push a ladder off.
- **Siege towers** are pushed to the wall by their crew. When one docks, fighters cross onto the wall walk.
- **Catapults** aim at the weakest stretch of wall, or at a packed block, as their crew judges. Their stones arc
  high, and a stone that lands stays.
- **Attackers' minds** (goal Take the castle):
  - wait out of bowshot while the catapults work;
  - storm when there is a breach, or when patience runs out (sooner with more Aggression);
  - with more Cunning, set ladders in several places at once to split the defenders.
- **Defenders' minds** (goal Hold the castle):
  - man the walls where they see attackers coming;
  - rush to a breach and hold the gate;
  - fall back to an inner wall when the outer one is lost.

  Without a general, each defending squad decides this for itself from what it sees and hears.

### 11. Where the code goes

- **`bpe-core`:** `SimKind::Army`, the new `SlotId`s, the field's masks and height map, and walls' lines. No battle
  code.
- **New crate `bpe-army`**, after `bpe-core` and before `bpe-kit`. It does not use `bpe-gfx`.
  - It holds the battle (`world/`, `fighters/`, `squads/`, `ground/`, `sight/`, `missiles/`, `siege/`), events,
    restart points and the drafts runner.
  - Its `clippy.toml` refuses the platform maths, as `bpe-core`'s does.
- **`bpe-kit`:** `things/army/` and `modules/army/`, which hold the things, cards and settings, the unit kinds table
  and the ready-made minds table. It also draws a battle into a `Frame`.
- **`bpe-sound`:** the Army sound path.
- **`bpe-studio`:** `army_mode/`, which holds the stage, rail, tray, squad commands, drafts strip, lanes, Show
  thinking and Sight.
- **`bpe-cli`:** the army clip source.
- **Docs:** a new area line in `CLAUDE.md` and `docs/notes/army.md`. Plans go in `docs/superpowers/plans/army-mode/`.

### 12. Checks

- **Battle checks.** Each check is a small battle with a pass mark. It runs over 20 values of Luck, and a set share
  of them must pass. For example:
  - Spearmen in a shield wall hold a head-on riders' charge more often than not.
  - Riders that reach archers' flank break them.
  - A squad hit in the rear breaks sooner than the same squad hit in front.
  - A charge slows with every body it hits.
  - Elephants push through a thin line.
  - A squad runs away only from its own troubles, never because a neighbour runs.
  - No fighter ever walks through a wall or sits inside another body for long.
  - Archers never hit a friend.
  - Every battle ends within the longest time.
  - No squad flips its choice more than a set number of times a minute.
  - Two different minds give clearly different battles.
  - A lone elephant against 200 slingers plays out without anything breaking, because odd setups are the point.
  - **(Review calls.)**
    - Every dial matters: moving any one Mind dial from 0 to 100, with everything else the same, changes the record
      of what squads chose by more than a set amount. A dial that changes nothing is noise on the card.
    - Archers placed in front of spearmen fall back through them when the enemy closes, without a jam.
    - Slingers that keep away from spearmen do not make a battle last to the longest time: they are cornered, the
      spearmen give up the chase and it ends as a standoff, or one side wins.
    - A squad that starts with no enemy in sight reaches the fighting.
    - Two sides that only hold end as a standoff, and the drafts strip shows a draw.
- **The same battle every time.** A hash of a battle's state at set times is pinned in golden files, in debug and in
  release, like the physics goldens. Running a battle on 1 core and on 16 gives the same hash.
- **Edits.** A test changes every setting of every Army thing kind. It checks that the change restarts the battle
  and marks the drafts out of date exactly when it should (the Army twin of `restarts.rs`).
- **Editor.** kittest checks:
  - placing by click and by drag;
  - Repeat, Mirror and select-many;
  - a ready-made mind written into several squads as one undo step;
  - mixed values on the Mind card.
- **Pictures** are drawn from stored battle states, not live battles. They are checked at 270 x 480 through
  `test_device()`, with one full-size look scene in `full_size_look.rs` and pinned pictures on Aedan's card.
- **Speed** is timed on Aedan's PC by the Remote Control recipe, on the processor, and written into the notes.
- **Other modes.** Balls and Water goldens, pinned pictures and sound must not change in any part.

## Parts

Each part is its own thread and pull request, merged once at the end of the part (Aedan, 2026-11-27), with one Opus
review. Each part ends with something Aedan can open.

1. **Army scenes open.**
   - `SimKind::Army` and the Army tile in the chooser.
   - The things and cards as data.
   - The stage as a shell with the rail, and the tray placing squads as marks that don't move yet.
   - Select, select-many, Repeat, Mirror, and the Mind card with ready-made minds.
   - Every place that branches on the scene kind given an Army path.

   Balls and Water are shown unchanged. Aedan can already set up a whole fight in this part.
2. **The battle core**, in two halves.
   - **2a. Fighters and squads.**
     - In `bpe-army`: bodies with weight and momentum, pushing, facing and turning, shields and strikes.
     - The crush on flat ground, and archers and slingers.
     - Formations, and squads that move to a place and fight with a plain mind (advance and attack).
     - The plain drawing, playing live in the editor.
     - Spearmen, swordsmen, archers, slingers and riders.
     - The same battle on 1 and 16 cores.
     - Speed measured on Aedan's PC, with how many fighters play live reported to Aedan.
   - **2b. Minds.**
     - Every choice of section 2, the Mind card's dials, Goal, Likes to hit and Keeps away from, and the ready-made
       minds.
     - Morale, running away and rallying.
     - Squads of one, the end of a battle, and Show thinking.
3. **The battle checkpoint.** Aedan gets three clips: a free battle, the same armies with two different minds, and a
   battle with Show thinking on. Aedan judges whether the fighting looks right. What Aedan says is fixed before
   anything more is built on it, because every later part stands on how well they fight.
4. **Drafts, scrubbing and export.**
   - Restart points and scrubbing.
   - Run drafts, the drafts strip and the squads' lanes, opening a draft, and Video length.
   - Export from the editor and `bpe-render-next` (no sound yet), and Preview final frame.
   - Army clips in a video and in the Scenes window.

   After this part a battle video can be made from start to end.
5. **Ground and the crush at full strength.** Ground kinds, hills, the Ground and Hills tools, paths round
   obstacles, chokepoints, ledges and deep water.
6. **Sight, news and goals.** Sight, news passed from squad to squad, ambush, goals (all but the siege ones), and
   reserves coming on from beyond the edge.
7. **Chariots and war elephants**, going wild included.
8. **Sieges**, as section 10: walls, gates, towers, the wall walk, ladders, siege towers, rams, catapults, rubble, and
   the siege goals and minds.
9. **Sound from the battle**, as section 9.
10. **Weather and time of day**, as section 6.
11. **Big numbers.**
    - Fields bigger than the screen, Camera path and Follow the fighting.
    - Hundreds of squads.
    - The engine made faster until tens of thousands of fighters play well, measured on Aedan's PC.

**Order:**

1. Parts 1, 2a, 2b and the checkpoint, in a row.
2. Then part 4, so a battle video can be exported early.
3. Then parts 5, 6 and 7.
4. Then parts 8, 9, 10 and 11. Sound (part 9) can move earlier if Aedan wants to hear the battles sooner.

## Risks

- **The AI looks dumb.** This is the biggest risk, and the reason for the checkpoint after 2b. The battle checks
  catch the worst problems: jitter, blobs and stuck squads. Only watching tells whether it looks like a real battle.
  Show thinking makes it possible to see why a squad did something odd and fix the cause.
- **Squads alone may look disorganised.** With no generals, nothing coordinates a whole side. Teamwork, Guard a squad
  and news passed between squads have to make a side look like an army. The checkpoint judges this too.
- **Speed.** The fighter count that plays live is unknown until 2a measures it. If it is low, playback steps ahead in
  the background (section 5), and part 11 makes it faster.
- **Drafts take too long.** 40 full battles in the background could take minutes for a big battle (*estimate*). The
  strip fills as drafts finish, so the first ones can be looked at straight away, and the card's count can be
  lowered.
- **Readability on a phone.** Thousands of small marks can turn into noise. The plain look keeps marks clean and
  colours strong. Part 11 checks a full battle at phone size.
- **Sound density.** Thousands of events a second can turn into mush. Caps and beds keep it clear, and part 9 is
  judged by listening.
- **Same battle on every computer.** Any platform maths, or any order that depends on threads, breaks drafts. The
  clippy rule and the 1-core and 16-core check guard against it.
- **Shooters that can't be caught.** **(Review round.)** Aedan chose no tiredness and arrows that never run out. A
  fast shooting squad that keeps away from a slower one can then never be caught and never has to stop. The edge of
  the field, shields that stop most arrows from the front, and the standoff ending keep this from spoiling battles.
  The checkpoint watches for it, and if it still looks wrong the choice goes back to Aedan.

## Answered by Aedan

- **2026-11-26:** units act on their own battle AI, with no scripted events or orders. There are options for how a
  group behaves. No music timing; the simulation's quality comes first.
- **2026-12-01**, picks on the advanced army clash page:
  - **Yes:** all three battles; mind dials, ready-made minds, goals and sight; weight, facing, crush and ground; big
    numbers, sieges, sound and weather.
  - **Maybe:** fair fights.
  - **Later:** counts and the end card.
  - **No:** personality, practice, tiredness, wounds, panic spreading, ammo, friendly fire, camera director,
    tiny bodies and heroes.
- **2026-12-01:** start with the Ancient era only and add other eras later.
- **2026-12-01:** no generals for now, just squads. Each unit and squad is a piece to place, and each squad's Mind is
  changed on its own.
- **2026-12-01**, picks on the editor page:
  - **Yes:** both readings (a lone unit is a squad of one; goals on each squad's Mind), the tray of pieces, the Mind
    card in the inspector, select many, Repeat and Mirror.
  - **Not picked:** ready squads, the brush, the card on the field and mind names with a stamp.
- **2026-12-01:** "The purpose is to have the freedom to place whatever units on either side however I want."

## The review round (2026-12-01)

A second thread read this design against Aedan's picks and against the code. It found nothing that goes against what
Aedan asked for, and the engine choice (approach 1) stands. It filled the gaps marked **(Review call)** above. The
rest is waiting on Aedan, on https://claude.ai/artifact/8eAhLQGhhPkQqo3PnDfcrU (picks in the page's `picks` store).
This section is replaced by Aedan's answers when they come.

**Six choices with sketches** (the review's suggestion in brackets):

1. **The view.** Straight down; straight down with shadows and light (suggested); or tilted, seen from a hill. The
   engine is the same for all three, so this decides which is drawn first.
2. **How close one screen is.** About 60 m, 120 m (suggested) or 240 m across. It sets the size the plain look is
   drawn for and the scale section 2 is tuned at.
3. **Fighting as an army with no general.** Three habits that grow with Teamwork, each a yes or no (all suggested):
   - *Keep the line you placed:* squads that start side by side stay level as they advance, and squads placed
     behind stay behind until the one in front is in trouble. The setup is the plan.
   - *Go in together:* when a squad charges, neighbours with high Teamwork charge with it. This spreads a choice,
     not fear, so it is not the panic spreading Aedan turned down.
   - *Come to help:* a squad that has beaten its own enemy turns to the nearest friend in trouble before it chases
     runners, unless Chase the runners is high.
4. **How many sides.** Two; up to four with everyone against everyone (suggested); or up to four where each Side
   card lists the sides it fights. More than two changes section 1's Side thing, the tray's side picker, Mirror
   (it becomes Copy to a side) and the drafts strip's colours, so it is cheaper to decide before part 1.
5. **What is drawn over squads in the video.** Nothing (the first draft); a banner for each squad that falls when
   the squad breaks (suggested, and it can be switched off); or the Show thinking words, arrows and strength, off to
   start with.
6. **What the fallen leave.** Marks that fade (the first draft, suggested), a puff of dust, a splash of paint that
   stays, or marks that stay to the end. All four stay on the Look card; this picks the one a new battle starts
   with.

**Eight quick calls** (each is what the review would do):

- **Drafts run when asked.** The first draft re-runs all drafts by themselves after every edit, which keeps every
  core busy while Aedan is placing squads. Run drafts would start them, an edit would only mark them out of date,
  and a Keep drafts fresh switch would give the automatic way back.
- **Elephants can go wild** and trample their own side. Aedan said no to friendly fire, and this is the one thing
  that would hurt a squad's own side, so it is Aedan's call. The review would keep it, with the switch.
- **Battle speed in the video.** New: a setting that plays the whole battle at 2 or 4 times speed in the video, with
  the sound following. The battle does not change. It is not the slow motion and replays Aedan turned down.
- **The video ends with the battle**, as the first draft has it.
- **Reserves pick their own moment**, as the first draft has it.
- **Sound sooner.** Move the first battle sounds (weapons, arrows, hooves, the roar) to right after part 4, and let
  siege and weather sounds join in parts 8 and 10.
- **Starting sounds** from recordings that are free to ship, checked one by one, with code-made sounds only where no
  good recording exists.
- **Try it at the checkpoint.** As well as the three clips, Aedan gets a build to place fights with, because odd
  setups placed by hand are the best test of the minds. (A build is only made when Aedan asks for it.)
