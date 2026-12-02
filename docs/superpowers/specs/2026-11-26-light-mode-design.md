# Light mode: a scene type built only for light (design)

Owner: Aedan. Brainstorm thread 2026-11-26 ("Shape a Light Table mode"). Idea pages, each with live sketches:
all light ideas https://claude.ai/artifact/KKxkeDk62xp9VHPKeHJerz, the Light Table
https://claude.ai/artifact/SeWYB621hhg3U9PCMjJF1e, the Lighthouse and Slow Light
https://claude.ai/artifact/XZC7g6MDvcz2gkJypcUDZb. Their sources are in the project files under
`ballphysics/new-modes/`. The sketches are small JavaScript sims; they show the behaviour, not the engine.
The editor mockups (2026-11-26/27, with Aedan's picks) are https://claude.ai/artifact/T2QcxmJC6uwnLupfXjKNE9,
source in the project files under `ballphysics/light-mode/`.

**Changed 2026-11-27:** slow motion is its own mode, **Slow light**, beside Light, at Aedan's request. Sections,
ramps and the two clocks are gone; section 7 describes the new shape. Later the same day Aedan asked for the
video's Length to be set as normal and the light speed to be its own setting, so nothing about the timeline
comes from the light.

**Changed 2026-12-02 (review round two):** a second thread reviewed the design and brainstormed additions. Aedan
picked all eleven ideas on https://claude.ai/artifact/B4YBHKeP1XS9Aw3MfMe81m (source in the project files under
`ballphysics/light-mode/review-source/`; findings in `ballphysics/light-mode/review-round-findings.md`). They are
folded in below and marked **(Round two)**: pieces inside pieces, a Look card where the light draws the pieces,
living air, a floor the light shows, the aim guide, videos that loop, rippling shapes, light that curves, words made
of glass, sensors that play notes, and HDR export. The review's own fixes are folded in too. The plan grows from 8
parts to 11; the first five still end with the first video.

Every number marked *target* or *estimate* is unmeasured. Lines marked **(My call)** are choices Aedan was not
asked about; they are cheap to change before the part that builds them.

## Intent

Aedan, 2026-11-26, in order:

- "Brainstorm what a 'light' or 'laser' simulation type could be."
- "I specifically like the light table. Expand upon that as the main premise."
- "I would make a video most similar to the 'rainbow lighthouse' example. I'm also thinking about a potential
  'slow mo' idea where the video is slowed down to show the light actually traveling. I imagine this could lead
  to some extremely high fidelity visuals."
- "My goal is to have pieces you can place like you had in the light table mode. Any of them can move or rotate
  during the video. Tools to make rigs (object X orbits object Y). Real time and both ways of slow motion you showed
  here. The most important thing to get right is the quality of the light simulation itself, and the different
  things it refracts/reflects off of through."
- (2026-11-27, after the editor mockups) "I'd rather have a separate mode for the slow motion stuff, because I
  can't think of a situation where I'd want both real time and slow motion lights in the same video. That way the
  slow motion mode could have slightly different settings for the lights and be more intuitive rather than having
  it be in the timeline."
- (2026-11-27, on the Slow light mockup) "instead of having the scene time be determined by the light, the scene
  time is set like normal, and a light simulation speed is chosen separately."
- (2026-12-02) "I am very happy with the design so far." Asked for a review and "another round of brainstorming for
  improvements, refinements, things that might be missing, or new ideas that fit nicely", then picked yes on all
  eleven ideas of that round (section "Answered by Aedan").

Standing rules that apply (project memory): it must feel like a real simulation, not a scripted video; simulation
quality comes before music timing; as much customisation as possible, psychedelic and experimental looks welcome.

Success: Aedan picks **Light** for a new scene, drops a white beam and a ring of six prisms on the table, makes the
ring spin with one rig tool, and sees the rainbows sweep round live. Aedan starts a **Slow light** scene with the
same pieces, sets the beam to one flash, and watches it cross the wheel, slow down in the glass and split into
colours; then gives the wheel a spin and watches the crawling beams curl. Aedan exports a 1080 x 1920 mp4 that is exactly what the preview showed, with no grain.

## Goals

- **Scene types.** A new scene is Balls, Water, **Light** or **Slow light**. Light and Slow light share their
  things, engine and editor stage; Slow light runs the whole video slowed down (section 7). Balls and Water scenes
  do not change.
- **A light table.** A flat table seen from above, in a dark room with a little haze, so light shows everywhere it
  travels. Pieces are placed, dragged and turned on it like the Light Table sketch.
- **Light quality first.** Light is simulated, never painted on: every beam, rainbow, focus point and shadow is
  light that got there by the rules of optics, in real colours, clean enough at Final quality that no grain shows.
- **A wide set of materials** light passes through, bends in, splits in, bounces off, is coloured by and lands on
  (section 3), each with its real behaviour. Pieces can sit inside one another (a glass ball in a tank of water, an
  air bubble in a block), and the light bends by the difference between the two materials **(Round two)**.
- **The light draws the pieces.** A new piece has no outline in the video: its surfaces catch a little of the light
  that meets them, so it shows only where light touches it **(Round two; Aedan's pick)**.
- **Anything moves.** Any piece, light included, can move, turn and scale during the video.
- **Rig tools**: spin, orbit ("object X orbits object Y"), swing, slide along a path, attach, gear links, aim at,
  copy around a centre, and chains of these. Shapes can move within themselves too: ripple, jiggle and breathe
  **(Round two)**.
- **Videos that loop.** The editor says whether the last frame runs into the first and can nudge speeds so it does
  **(Round two)**.
- **Two modes for time**: **Light** runs in real time. **Slow light** slows the whole video until light visibly
  travels; pieces that stand still give true slow motion (light flying through a frozen table), and pieces given a
  move meet the crawling light where they are, so beams curl (the "what if").
- **Camera and looks**: pan and zoom, exposure, long exposure, film glow, haze, and looks from lab bench to full
  psychedelic. Shared with other scenes: keyframes and the timeline, undo, copy and paste of values, Effects, Grade
  and Grade mode, export.

## Non-goals (for now)

- **Real 3D.** The table is flat and light travels in its plane (approach 1 below). A 3D look painted on the pieces
  may come later on top.
- **Pieces that fall and collide** (marbles, beads). Pieces move by rigs and keyframes only. Physics-driven pieces
  are a later idea and the engine must not rule them out.
- **Sound in the first video.** Parts 1 to 9 have no sound cards and export an mp4 with no sound of its own **(My
  call)**. The mode's first sound comes with sensors, part 10 (section 11) **(Round two)**.
- The Text thing, Balls things and Water things in a Light scene. Words on the table are a Word piece made of glass,
  mirror or card (section 5) **(Round two)**.
- Light as waves (ripples and interference stripes, page 1's Light Waves). Later, as a separate way to run.
- Polarising filters, crystals that split a beam in two, and stress rainbows. Later; the engine carries what they
  need from part 1 (section 2).
- Glow paint that stores light and fades. Later; it needs light from earlier frames.
- Water from Water mode as glass. Later, once both modes exist.
- Light scenes in Video mode. Later, with the same clip source Water mode needs.

## Anti-goals

- A Balls or Water scene must be byte-for-byte what it is today: same goldens, same pinned pictures.
- **Nothing faked in the light.** No painted rainbows, flares or glows pretending to be light paths. Effects and
  Grade may sit on top of the finished picture, as in every scene, and are labelled as effects.
- An export must never differ from the preview at the same quality and time.
- Smooth glass must never show facets or steps in its light: curves bend light as curves.
- The editor must not stall: the light is worked out off the frame, and dragging never waits on it.
- Speed numbers given to Aedan as facts are measured on the RX 9070 XT. An estimate is always called one.

## Constraints from the project

- Editor colours come only from `style/` tokens. Controls are named for kittest. No `ComboBox`.
- Windows-friendly code, cross-built with MinGW. Aedan never runs commands.
- wgpu without a window goes through `bpe_gfx::headless_device`; picture tests use `bpe_gfx::test_device()`.
- Tests that draw run on Aedan's card in CI; pinned pictures refresh only through "Refresh GPU pictures".
- `bpe-core`, `bpe-runtime` and `bpe-kit` keep refusing platform maths. The light engine is a new crate with no
  such rule: it never feeds the balls' physics. Rig motion is worked out in `bpe-kit` or the new crate from
  `bpe_core::maths`, so a rig's positions are the same on every machine **(My call)**.

## Approaches considered

1. **A flat table, light travelling across it, on the graphics card** (**my pick**, told to Aedan 2026-11-26
   with the invitation to choose 3D instead). Light is traced in the table's plane. This is what the sketches
   show and what Aedan asked for, it lets every path be exact and clean, and real time and both slow motions come
   from one engine.
2. **The flat table with a 3D look painted on the pieces.** Not a starting point; a later layer on top of 1.
3. **A full 3D scene with a camera.** Most photographic, but 3D light takes many times longer to come out clean,
   Slow light becomes very costly, and the editor would have to be 3D.

Inside approach 1 there are two ways to turn traced light into a picture, and part 1 builds both and keeps the
better (section 2, "Drawing the light").

## The design

### 1. Scene type and the Light scene's things

- `SimKind` gains `Light` and `SlowLight` (after `Water`; the field already defaults to Balls and is left out of a
  Balls file). Both allow the same Light thing kinds; they differ in the root's cards, each light's timing card and
  the timeline (sections 4, 7, 8) **(My call: two kinds rather than one kind with a switch, so the chooser, the
  toolbar chip and the scene-kind rule treat Slow light as its own mode, as Aedan asked)**.
  `Scene::FORMAT` moves on only if an older program would otherwise misread a Light scene **(My call: move it to
  14 so 13-only programs refuse it cleanly)**.
- **The chooser** gains two tiles, Light and Slow light. In part 2 each opens a Plain scene; from part 5 the tiles
  offer the starting looks (section 6), shared by both. File > New is the same chooser.
- The root is the same Scene settings thing with the same `SceneSettings` (Width, Height, fps, Length), shown as
  Water mode shows them. The Camera thing is shared, with its ball-only settings hidden.
- A Light scene is a tree of things that own their settings, so the inspector, right-click Copy Value / Paste
  Value / Create Keyframe, undo and save all work unchanged, and the scene-kind rule in `bpe-core` (`in_sim`,
  `WrongScene`) keeps the kinds apart.
- Things in a Light scene:

| Thing | What it is | Cards |
| --- | --- | --- |
| Scene settings (root) | The table, the room and the picture | its own settings as today, **Table** (size in metres, walls, floor, how much the floor catches light), **Air** (haze, haze patches, Drift, Dust), **Engine** (quality, bounces, scatter bounces, colour split), in Slow light also **Light speed** (section 7) beside the usual Video **Length**, Effects, Grade |
| Camera | Shared | Camera, **Exposure** (exposure, long exposure, film glow, tone) |
| Light | A source: white beam, laser, lamp, spotlight, strip, sun, panel | **Source** (type and shape), **Spectrum**, **Switching** in Light or **Fires** in Slow light (section 4), Moves |
| Piece | Anything light meets: glass, mirror, filter, grating, stop, screen, a word | **Shape**, **Material**, **Look** (section 3), Moves |
| Rig | An empty centre that pieces can be attached to and that can itself move: the hub of a wheel, a pendulum's pivot | Moves |
| Volume | A patch of something light passes through: smoke, milky water, fog | **Shape**, **Medium**, **Look** (Outline and Tint only), Moves |
| Sensor (part 10) | A small piece that notices light and plays a note (section 11) | **Shape**, **Hears**, **Sound**, Moves |
| Folder | Grouping | none |

- Kind ids start with `light_` (`light_source`, `light_piece`, `light_rig`, `light_volume`, later `light_sensor`), as
  Water's start with `water_`, so they never clash with the Balls mode's own Light and Rig kinds.
- New `SlotId`s for the new cards; `Form`, `Material`, `Moves` and `Main` already exist from Water mode and are
  reused where the meaning matches. Light's cards must use section names no ball setting groups under (the Water
  lesson: `a_water_section_is_no_ball_settings_group`).

### 2. The light engine

A new crate, **`bpe-light`** (after `bpe-gfx`, before `bpe-kit`), on the graphics card in WGSL compute. It takes a
frozen description of the table at a moment (or across a shutter) and returns a picture of the light.

**What is simulated.** Light is a great many paths. Each path starts at a light, carries one wavelength, a
strength, its share in each polarisation (in the table's plane and across it) and the time it has been travelling.
It goes in straight lines through air and uniform materials and is changed at every surface it meets by that
surface's material (section 3), until it is used up, leaves the room, or reaches the bounce limit. Weak paths are
ended at random with their strength raised to match (so the picture stays right on average), never simply cut.

**Pieces inside pieces (Round two; Aedan's pick; part 1).** Pieces and Volumes may overlap freely.

- Where they overlap, the one **higher in the list** (earlier in the tree) wins: the light is in that one's
  material there. This is what the review page told Aedan. So a ball inside a tank is listed above the tank.
- At every surface a path meets, the engine looks up the material just before and just after the surface (the
  winning piece that holds each point, or air) and bends the light by the ratio of those two indexes. So the same
  crown glass ball is a strong lens in air and a weak one under water, with nothing special-cased.
- If both sides have the same index at that wavelength, the path goes straight on with no reflection. Two touching
  or overlapping pieces of one material therefore act as one piece, and a surface shared by two pieces is met once.
- An **Air** material (section 3) makes a piece a hole: a bubble in a block, a hollow prism.
- **The list order only decides which see-through material fills a place** (glass, liquids, Air, Volumes).
  Everything else always acts, wherever it is in the list **(My call, from the builder check)**:
  - A piece drawn as an open line has no inside: a flat or curved mirror, a half mirror, a grating, a soap film, a
    stop, a screen. A path that meets it is handled by it, in whatever material surrounds it there.
  - A closed piece of something light cannot pass (metal, black velvet, a screen material) is solid. A path that
    meets its surface is handled by it, even inside a tank listed above it.
  - A surface finish or coating (frosted, dichroic, thin film) belongs to the piece whose surface it is, and
    applies whenever a path meets that surface with that piece winning on one side of it. Where two pieces' surfaces
    lie on each other, the higher piece's finish is used. "Straight on when both sides match" applies only to a
    surface with no finish.
- The search structure answers two questions: what a path hits next, and which pieces hold a point. Part 1 builds
  both.

**Scattered light keeps going (review fix; My call).** Light scattered by a white wall, a screen, frosted glass or
smoke goes on as paths and can light other things. The Engine card's **Scatter bounces** (0 to 8, default 2) limits
how many times one path may be scattered; 0 means scattering surfaces only glow.

**Room for curved paths (Round two; Aedan's pick; room in part 1, materials in part 9).** Between surfaces a path
is moved on by its medium. Uniform media move it in one straight step. A graded medium (section 3) moves it in
short steps along a curve (the direction changes by the slope of the index). Part 1 builds the path loop around
that split and tests it with one graded test medium, so part 9 adds materials and not a new engine. The time a path
has been travelling is added up along the same steps, so Slow light works in graded media.

**Real colour.**

- Wavelengths from 380 to 780 nm. Each light's paths take wavelengths in proportion to its real spectrum
  (section 4), spread evenly over the spectrum rather than picked at random, so white stays white and only real
  splitting shows colour (the Light Table sketch's lesson).
- Each material's index is a curve over wavelength from published data (Sellmeier formulas for named glasses,
  water, diamond and the rest). The Colour split setting scales how far the curve departs from its middle, from 0
  (no splitting) through 1 (the real material) to larger for show.
- Light is added up per pixel as XYZ (the CIE 1931 2° curves), not as RGB, and turned into the screen's colours
  only at the end. Laser lines and pure rainbow colours lie outside what a screen can show, so the turn into RGB
  maps them inside while keeping their hue, and very bright light goes towards white the way it does on a real
  camera, instead of clipping into flat blobs.

**What the camera sees.** The camera looks straight down at the table. Light shows where:

- **Haze** in the air sends a little of every path towards the camera, in proportion to the haze's thickness and
  the length of path through it. This is what makes beams visible. Haze can thin a beam over a long way when it
  is thick (on by default at a gentle amount).
- **Surfaces that scatter** (white walls, screens, paper, frosted glass, smoke) glow where light lands on them, in
  proportion to the light they scatter.
- **The floor** (Round two; Aedan's pick; part 5) catches a share of the light passing over it and shows it in the
  floor's own colours: invisible in the dark, visible only where light passes. It is the path's light times the
  floor's colour at that spot times the Table card's **Floor catches light** (0 to 1, default 0). It takes nothing
  from the path **(My call: the floor only shows the light, it does not dim beams)**. Separately, the Table card's
  **Floor shows by itself** (0 to 1) lays the floor's own colours under the light as a plain picture, as if the
  room had a little light of its own; that is how a look has a dark grey or blue table. A hidden picture is Floor
  shows by itself at 0 and Floor catches light turned up **(My call, from the builder check)**.
- **The pieces themselves** show through their **Look** card (section 3). By default the light draws them: each
  surface sends a little of the light that meets it to the camera (**Edge catch**), and a material can show a
  little of the light passing through it (**Glow inside**). Both are shares of real paths, never painted. An
  **Outline** can be drawn on top as a separate layer, off by default.
- **Living air** (Round two; Aedan's pick; part 5): the Air card's **Drift** makes the haze uneven and slowly
  moving (wisps), and **Dust** adds motes that glint as they cross a beam. Both multiply how strongly the haze shows
  a path at a place and moment, worked out from position and time alone, so a frame still needs no earlier frame.
  Both are off in a new scene **(Aedan's pick: start with even air)**. Neither changes where light goes.

**Drawing the light.** Part 1 builds both of these and keeps the one that is cleaner at full size for the same
time on the RX 9070 XT, or a mix of both:

- **Lines.** Every path segment is added to the picture as a line, spread over the pixels it crosses by exactly
  how much of each pixel it covers (the sketches' fix for seams). Simple and exact; clean only with very many
  paths.
- **Fans.** Paths are sent in fans of neighbours. Where two neighbours meet the same surfaces in the same order,
  the strip between them is filled, brighter where the strip narrows and dimmer where it widens, so beams and
  focus lines come out smooth from far fewer paths. Where neighbours part (one hits an edge the other misses), the
  fan splits and falls back to lines. Balls mode's bent light already spreads by neighbours (`bent_light.rs`).

Fans cannot help light that has been scattered (frosted glass, smoke, white walls, brushed metal), and that light
is where grain comes from. So part 1's comparison scenes include a frosted piece, a smoke patch and a white wall,
and the verdict is given for clear and scattered light separately **(review fix)**.

**Sums.** Light is added up on the card in whole numbers, so a frame is the same every time it is drawn on the
same card, driver and program version, and the order paths finish in never matters (Water mode's lesson). Whole
numbers cannot be blended by the card's ordinary triangle drawing, so part 1 decides how fans are added: filled in
compute with whole-number adds, or drawn as triangles into a fractional picture if that proves repeatable on the
card. The "same frame twice" check (section 10) decides **(review fix)**. With Loop on (section 5) the frame
number is counted round the video's length, so the frame after the last is the first again. Each
frame's paths are chosen from the frame number and the scene, never from the clock, so a frame is drawn the same
in the editor and in export.

**Quality and time.**

- **Quality**: Draft, Good, Best and Final, each a number of paths a frame (the numbers come from part 1's
  measurements). The editor plays at Draft and drops lower while something is dragged.
- **Clean when still.** When nothing on the table moves, the editor keeps adding paths to the same picture until
  it is spotless, and says so.
- **Moving pieces and the shutter.** Each path picks its own moment inside the frame's shutter, and the table is
  posed at that moment for that path, so a turning wheel blurs exactly as a camera would see it. Shutter length is
  a setting on the Camera's Exposure card (0 = frozen frames). **The engine does this from part 1**: its test
  harness turns the lighthouse wheel by a plain formula, which is what lets part 1 measure a moving frame. Part 4
  adds the Shutter setting, the rigs and the editor around it.
- **Long exposure** keeps the shutter open over many frames, adding their light, for light-painting patterns.
- A frame never needs the frame before it (except slowed light, section 7, and long exposure, which adds earlier
  frames' light), so scrubbing is instant and export can draw frames in any order.

**Size targets** (*targets*, measured in part 1 on the RX 9070 XT): Draft plays at 30 frames a second or better
with the Lighthouse scene at the stage's size; Final draws a 1080 x 1920 frame of that scene, clean, in under 5
seconds.

**Export time (review fix; told to Aedan 2026-12-02).** Five seconds a frame is about two and a half hours for a
30-second video at 60 frames a second. A frame with moving pieces needs far fewer paths than a still one, because
the shutter's blur hides grain. So part 1 also measures the paths a clean *moving* Lighthouse frame needs, and the
second *target* is: a 30-second video with moving pieces at **Best** exports in under 30 minutes. The Export window
shows an estimate before it starts, from a timed test frame.

**Geometry.** Pieces are made of exact pieces of outline: straight lines, circular arcs and pen curves. Pen curves
are split finely into arcs, so their normals turn smoothly and no facets show in the light. Lenses are two exact
arcs. The outlines are posed (section 5) and gathered into a search structure on the card so a path finds the next
surface quickly with hundreds of pieces on the table. Because each path has its own moment inside the shutter, the
structure must serve any moment in the frame: either it carries each outline's motion across the shutter, or it is
built for several moments across the shutter and a path uses the nearest. Part 1 measures both and keeps one
**(left to the builder)**. A shape whose outline moves within itself (Ripple, Jiggle, Breathe, section 5), or whose
Shape numbers are keyframed, is posed the same way: its outline is worked out for the moment.

**Bounces.** Up to 64 surface events a path by default, settable to 512 **(My call)**.

### 3. Materials

Each material is a set of real behaviours with settings in the owner's terms. A Piece has one Material; a Volume
has one Medium. Every behaviour below works with every light and every kind of motion.

**Glass and clear things** (light bends going in and out, by the exact Fresnel equations for both polarisations,
with total internal reflection and the Brewster angle coming out on their own):

- Named kinds with real index curves: **Crown glass**, **Flint glass** (strong splitting), **Fused quartz**,
  **Acrylic**, **Water**, **Ice**, **Sapphire**, **Diamond**, **Cubic zirconia** (stronger splitting than diamond),
  and **Custom** (index and splitting set by hand, up to well past diamond for show).
- **Coloured glass**: soaks up light by wavelength as it travels through (deeper colour where it is thicker), from
  real filter curves (red, amber, yellow, green, cyan, cobalt blue, violet, magenta) or a drawn curve.
- **Frosted glass**: rough surfaces that spread the light that passes, from lightly hazy to fully milky, on one
  side or both.
- **Opal / milky glass**: glass that scatters inside, blue scattered more than red, so it looks blue from the side
  and passes orange light.
- Light pipes and fibres need no material of their own: a bent glass rod carries light by total internal
  reflection.
- **Air** (Round two): index 1. A piece of Air inside another piece is a hole in it.

**Graded materials (Round two; Aedan's pick; part 9)**, where the index changes gradually and light curves:

- **Sugar water**: thicker towards the bottom of its piece (how much, how sharply), so a laser bends into arcs.
- **Graded glass**: index falling from the middle of the piece to its edge (a flat slab that focuses), or along a
  direction.
- **Heat**: a Volume of warm air that rises and wavers from time alone (strength, width, speed), so beams behind it
  shimmer.

**Mirrors and metals**:

- **Silver**, **Aluminium**, **Gold**, **Copper**, **Chrome**, each reflecting with its real colour curve (gold
  reflects warm, copper warmer), smooth or **brushed** (rough, spreads the reflection).
- **Half mirror** (beam splitter): reflects a set share and passes the rest.
- **Corner reflector**: sends light back the way it came.
- The room's **walls** can be open (light leaves), black, white (scatter) or mirror (section 6).

**Things that sort colours**:

- **Dichroic glass**: reflects one band of colours and passes the rest, with the band moving towards blue as the
  light comes in more slantwise, as real coated glass does (worked out from a thin stack of layers).
- **Thin film** (soap film, oil sheen): the colours of interference from a film of a set thickness, which can vary
  along the piece, so colour shifts with angle and thickness.
- **Diffraction grating** (and a CD-like surface): fans light into rainbows by the grating equation, in orders on
  both sides, reflecting or passing, with lines per millimetre as the setting.
- **Colour filters** are coloured glass in a thin slab; a **stop** passes nothing.

**Things light lands on**:

- **Screen / white card / paper / white wall**: scatters what lands on it, so it shows where light falls, with its
  own colour.
- **Black velvet**: soaks up everything (beam dumps, blades, gobo cut-outs).
- **Fluorescent** (highlighter ink, uranium glass): soaks up violet and ultraviolet and gives it back as a longer
  colour, so it glows under an ultraviolet light or a blue laser. Ultraviolet lights show nothing in the air on
  their own, only on fluorescent things.

**Volumes** (Mediums): **Smoke** and **Fog** patches (thicker haze, so beams show brighter there), **Milky water**
(scatters blue, passes orange: a sunset in a tank), **Clear water** with soft blue-green soaking.

**The Look card (Round two; Aedan's pick; part 3).** Every Piece has one. A Volume has the Outline and Tint rows
only (it has no surfaces to catch light, and its Medium already says how it shows light):

| Setting | What it does | A new piece starts with |
| --- | --- | --- |
| **Edge catch** | The share of light each surface sends to the camera where light meets it (0 to 1) | on, a small share *(the number is tuned in part 3)* |
| **Glow inside** | How much the material shows light passing through it, like haze inside the piece (0 to 1) | a little |
| **Outline** | A drawn line on top: off, thin, or thick, with a colour | off |
| **Tint** | A faint fill in the material's colour | off |

So a new piece is "drawn by the light" (the page's look B). The other looks Aedan saw are the same settings:
outline only (A), both (C), invisible with a dark inside (D). Edge catch takes its share from the path, so energy
is still kept. The editor always shows its own thin helper outlines so unlit pieces can be found (section 8); those
are never in the video.

Materials as built in part 3: Crown glass, Flint glass, Fused quartz, Acrylic, Water, Diamond, Custom and Air;
smooth Silver, Aluminium and Gold; the half mirror; screens and black velvet; coloured glass; frosted glass; haze
and smoke. Graded materials in part 9. Everything else in section 3 comes in part 8 (Ice, Sapphire, Cubic
zirconia, Copper, Chrome, brushed finishes, opal, dichroic glass, thin films, gratings, fluorescence, corner
reflectors, milky water).

### 4. Lights

- **Types**: **White beam** (parallel, a set width and edge softness), **Laser** (a thin beam of one or more real
  lines), **Lamp** (a point or small disc sending everywhere), **Spotlight** (a cone), **Strip** (a line of light,
  like a tube), **Sun** (parallel light over the whole table from a direction), **Panel** (a line sending one way).
- **Rays** on White beam and Sun **(My call, from the round two sketches)**: 1 gives one solid beam; more splits it
  into that many thin beams with dark gaps, like a classroom ray box. Separate beams show what a shape does far
  more clearly than even light.
- **Fades with distance** on Lamp and Spotlight **(review fix; My call)**: *Gently* (default) is the flat table's
  own falloff, one over the distance. *Like a real lamp* also divides each path's strength by the distance it has
  travelled from the lamp, which is what a point lamp does in a real room above pieces that are straight up and
  down.
- **Spectrum** presets with real shapes: Daylight (D65), Sunlight, Candle (1900 K), Warm bulb (2800 K), Halogen
  (3200 K), white LED (blue plus phosphor), Fluorescent tube (mercury lines and phosphors), Sodium street lamp,
  Neon, Mercury lamp, Red, green and blue lasers (638, 532, 450 nm), any laser line, Ultraviolet (365 nm),
  Blackbody at any temperature, and a drawn custom spectrum.
- **Brightness** in one number per light, with the haze and exposure doing the rest, so lights mix as real light
  does.
- **Switching** (Light mode): Steady, Blink (on time, off time), Off then on. Brightness is also keyframed. A light
  set to flash more than three times a second shows a gentle note in the inspector, because strobing video can be
  flagged by the platforms and is hard on some viewers **(review fix)**. The same note covers Flashes in Slow light.
- **Fires** (Slow light mode, in place of Switching) **(My call, shown on the mockup page)**: **Steady** (already
  shining everywhere when the video starts), **One flash** (at, pulse length), **Flashes** (first flash, pulse
  length, every), **Switch on** (at), **Switch off** (at). The pulse length is set in video seconds and also shown
  as how long the streak of light is on the table and how long the flash would be in real life ("a streak 7.5 cm
  long: a 0.25 ns flash"). Each light's lane on the timeline draws what it sends over time, and its flashes drag
  there too.

### 5. Placing, motion and rigs

- **Every Piece, Light, Volume and Rig has a pose**: position, turn and scale. Each pose setting can be
  keyframed.
- **Moves card**: a list of motions, applied in order on top of the pose. Each is a few settings in plain terms,
  and each can be keyframed (so a spin can speed up):

| Motion | Settings |
| --- | --- |
| **Spin** | Turns a minute, direction, speeding up and slowing down |
| **Orbit** | Around (a thing or a point), radius, turns a minute, start angle, oval shape, keep facing the centre or not |
| **Swing** | A real pendulum: pivot, length, starting angle, how fast it dies down |
| **Slide along a path** | A pen-drawn path, speed, there and back or loop |
| **Wobble** | Smooth wandering in position and turn: how far, how fast |
| **Attach to** | Rides on another thing, taking every motion it has (chains: X orbits Y, which orbits Z) |
| **Gear link** | Turns at a set ratio of another thing's turning (3 to 2 makes long exposures close up) |
| **Aim at** | Keeps pointing at another thing (a laser that tracks a moving mirror) |
| **Ripple** (Round two) | Waves that travel along one edge of the shape or its whole outline: height, length, speed, and up to three sets of waves laid over each other |
| **Jiggle** (Round two) | The outline wobbles like a drop of water: how much, how fast, how many lobes |
| **Breathe** (Round two) | The shape grows and shrinks, or fattens and thins along one direction (a lens changing strength): how far, how fast |

- Ripple, Jiggle and Breathe change the outline itself, from the time alone, like every other move. A sheet of
  water with Ripple under a Sun gives the moving net of bright lines seen on a pool floor.
- **Every number on a Shape, Material and Look card takes keyframes** (a lens fattening, a prism's angle opening, a
  Custom glass sliding from water's index to diamond's). Stated here because the engine must re-pose shapes and
  re-read materials for each path's moment; a test covers it **(review fix)**.

- **Rig tools that make things** **(My call)**, so every thing keeps owning its own settings (the project's rule:
  nothing shared, linked or inherited):
  - **Copy around**: makes a Rig at a centre and N separate copies of the chosen piece spaced round it, each
    attached to the Rig. A prism wheel in one step: spin the Rig and the wheel turns. **Re-space** on the Rig lays
    its pieces out evenly again after some are added or removed.
  - **Mirror copy**: makes a separate mirrored copy across a line.
  - **Copy in a row** and **Copy in a grid** **(review fix; My call)**: N separate copies along a line or in rows and
    columns, each owning its settings (rows of lenses, a wall of prisms). No Rig is made.
  - **Word** (Round two; Aedan's pick; part 3): type a word, pick one of the Text thing's fonts and a size, and get
    one Piece per letter, grouped in a Folder, each letter's Shape being its outline as pen curves (the text engine
    in `bpe-kit/src/text/` already makes them). Each letter is an ordinary Piece: any Material (glass, mirror, black
    card, coloured glass), any Look, any Moves. The word is not kept live: to change the spelling, make it again
    **(My call, the same rule as Copy around: nothing stays linked)**.
  - To change all six prisms at once, select them and edit: in a Light scene the inspector applies a change to
    every selected thing that has that setting (each still its own value afterwards).

- **Motion is worked out from time alone.** Every rig gives the pose of every thing for any moment directly, with
  no history (a pendulum dying down has a formula, or is worked out once on the processor and kept as a table).
  That is what lets the light engine pose the table at any moment inside a frame, lets Slow light meet each
  piece where it is when the light arrives, and lets export draw frames in any order. Attach chains are worked out from the
  root down; a loop (X attached to Y attached to X) is refused with a sentence.
- **Nothing is scripted.** The light is never told where to go; rigs only move pieces, and the light does the
  rest. Switching is a setting of each light.
- **Videos that loop (Round two; Aedan's pick; part 4).** Because motion is worked out from the time alone, the
  editor can check whether the video's last moment equals its first:
  - A **Loop** switch on Scene settings (Video), off in a new scene **(My call, from the builder check)**. The
    readout and Nudge below work either way; the switch is what changes the picture so the join is seamless (the
    last line of this list).
  - A **Loops cleanly** readout on the timeline, green when it does. When it does not, it names what is out ("Wheel
    ends 0.2 of a step out").
  - It knows sameness: a Rig made by Copy around with N equal pieces looks the same every 1/N of a turn, and a
    shape with its own symmetry (a square mirror drum) likewise. Pieces count as equal when their Shape, Material
    and Look values are equal.
  - **Nudge to loop** changes each move's speed to the nearest one that loops (13 turns a minute becomes 12.5 for a
    wheel of six in a 4-second video) as one undoable edit, and lists what it changed.
  - What the readout checks: every move's phase, every keyframed setting's value, Blink timing and, in Slow light,
    that the Fires repeat with the Length.
  - What the Loop switch does when on: Drift and Dust patterns repeat over the Length; long exposure gathers light
    across the join; each frame's paths are chosen with the frame number counted round the Length (section 2); and
    in Slow light the light still in flight at the end is there at the start (traced with a run-up of one Length).

### 6. The table, the room and the camera

- **Table**: its size in metres (default 1 m tall, the width from the scene's shape), used for Slow light's
  timings. **Walls**: Open, Black, White or Mirror, each side on its own. **Floor**: dark, a colour, a ready paper
  (Graph paper, Dot grid, Blueprint, Wood, Brushed metal) or a picture, with **Floor catches light** (section 2;
  Round two). With a picture and a dark room, the picture is hidden until light sweeps over it.
  Tables bigger than one screen with a travelling camera come later; the engine works in table units from the
  start so that is only an editor part **(My call)**.
- **Air**: haze thickness (how strongly beams show), haze patches, haze that thins long beams, **Drift** (amount,
  size of the wisps, speed and direction) and **Dust** (how much, how big, how fast it drifts and twinkles), both
  off in a new scene (section 2; Round two).
- **Camera**: position, zoom and turn, keyframed; follow a thing.
- **Exposure card**: Exposure, Long exposure (how many seconds of light add up), Shutter, Film glow (amount, size,
  colour), Tone (filmic curve and how highlights go to white), and Colour maps for psychedelic looks laid over the
  real light (hue shift, false colour by wavelength, by brightness). False colour by wavelength is given to
  each path before its light is added up (other colour curves in place of the eye's), since the finished picture
  no longer knows wavelengths; the other maps work on the finished picture **(review fix)**.
- **New pieces** **(My call, from the builder check)**: a small card on Scene settings holding the Look values a
  piece gets when it is made (section 3's starting values, which are Aedan's pick, unless a look changes them). A
  new piece copies them once; nothing stays linked.
- **Looks** are a table in the kit like Water's `looks.rs`: plain setting values for the Table, Air, Exposure,
  Effects, Grade and the New pieces card. Picking one writes the values; nothing stays linked. Picking a look in a
  scene that already has pieces asks once whether to give those pieces the look's piece values too. Starting looks
  **(My call)**: Lab bench (dark grey table, light haze, crisp), Night haze (thick haze, film glow), Neon club
  (black, strong glow, saturated), Blueprint (blue table, white outlines), Stained glass (warm, soft), Full
  psychedelic (colour maps on), and Plain.

### 7. Time: Light is real time, Slow light is its own mode

Aedan asked (2026-11-27) for slow motion to be its own mode rather than sections on the timeline: a video is either
real time or slow, never both, and a slow mode can give lights settings that suit it. So there are no sections,
ramps or second clock. (If a video ever needs both, Video mode can put a Light scene and a Slow light scene back to
back with a transition, `docs/notes/video.md`.)

**Light** (real time): light is everywhere at once each frame (it crosses a 1 m table in about 3.3 ns). Pieces,
rigs and keyframes all run on the one timeline.

**Slow light**: the whole video is slow.

- **Length and Light speed are separate** (Aedan, 2026-11-27). The video's **Length** is the usual Scene setting
  (Video, 1 to 600 s), and the timeline is in plain seconds as in every mode. **Light speed** is its own card on
  Scene settings with one setting, **Speed**: how far light moves in one second of video, in cm a second on the
  1 m table (5 to 150, default 25). Under it a note says what that means: "crosses the table in 4.0 s, about
  1,200,000,000 times slower than real light". Changing the speed never changes the Length or the times on the
  timeline (flashes, keyframes), and changing the Length never changes the speed. One speed for the whole video
  **(My call; it could take keyframes later if wanted)**.
- **How light looks** (same card): **Afterglow** (how long a place keeps glowing after light has passed, 0 to 2
  s) and **Front glow** (how bright the leading edge of a flash or switch-on is). Both are drawn from the light's
  own timing, not painted.
- **Pieces stand still unless given a move** **(My call: one mode holds both kinds Aedan asked for)**:
  - A table where nothing moves is **true slow motion**: light at its real relative speed in each material (three
    quarters in water, two thirds in crown glass, about two fifths in diamond, blue slower than red, from the group
    index), flying through a frozen table. All paths are traced once with the time light reaches every point and
    drawn exactly for any moment, so scrubbing is instant and the path count can be far higher than a real-time
    frame's. Echoes are exact shares, so faint ones come out clean. This is where the highest fidelity comes from
    (*target*: the Final frame of a flash in the Lighthouse is clean at full size; numbers from the part that
    builds it).
  - Giving any piece a move (spin, orbit, keyframes) makes it meet the crawling light where it is when the light
    arrives, so a turning wheel curls beams into spirals and a spinning mirror throws galaxy arms (the "what if",
    once called slowed light). Here light needs its history: it is stepped forward on the card, with checkpoints
    every second; scrubbing goes back to the nearest checkpoint and steps forward. Each bit of light lives at its
    own moment inside its frame, so beams stay continuous (the sketch's lesson). The mockup steps about 4,000 bits
    of light and rebuilds a moment in about 0.1 s on a laptop processor *(estimate for the real engine: faster, on
    the card)*.
  - **Doppler colours** (off by default): light reflected off a mirror moving at a fair share of the light speed
    shifts colour, as real light would.
- **Each light's Fires** (section 4) says when it sends light. A light left Steady fills the table from the start.
- **Camera delay** (off by default): light from far parts of the table reaches a camera above it later, which bends
  the fronts as real high-speed footage of light shows; the camera's height sets how much.
- Export turns each frame number into a video time; a still table needs nothing else, a moving one steps from the
  nearest checkpoint, so any frame can still be drawn on its own.

### 8. The editor

Aedan's picks on the mockup page (2026-11-27): **layout A**, the **piece pictures**, the **material list** (not
tiles), all three **rig tools** (drag to link, Copy around and Mirror copy, handles with "where things go"), the
**light probe**, the **status readout** and the **keys**. The New scene window was a maybe; layouts B and C were
not picked. For Slow light: the mode itself, its own tile, **Fires** on the light's card, flashes on the light's
lane, moving pieces curling the light, and **Afterglow** and **Front glow** were yes; the light speed setting was a
maybe, with the change in section 7 (Length set as normal, Light speed chosen separately).

- **Layout A, like Water mode** (Aedan picked it there too): the tree on the left, the tool rail down the stage's
  left edge, the tool's options in a strip above the stage, the inspector on the right, the timeline below. The
  Light stage is a sibling of the Water stage (`water_mode/stage.rs`) and reuses its view and rail code where it
  fits: the table fitted to the room, the camera's 9:16 shot as a frame, the live light under the pieces' outlines.
  Light and Slow light use the same stage.
- **Rail**: Select, Light, Glass, Mirror, Filter, Screen, Volume, Pen (draw any glass or mirror shape), Rig,
  Camera. Picking Light, Glass, Mirror, Filter or Screen fills the options strip with that group's pieces, each
  with a **picture made by the real engine** of what it does to light (a prism splitting a beam, a lens focusing,
  a grating fanning rainbows); later pieces show greyed. The Pen's options also hold **Word** (section 5).
- **Palette** of ready pieces: Prisms (equilateral, right angle, any angle), Lenses (convex, concave, flat on one
  side, meniscus, a Fresnel lens, a rod), Ball, Half ball, Block, Rod and bent rod, Gem (a cut diamond outline),
  Glass ring, Flat, curved, parabolic and oval mirrors, Mirror drum (any number of sides), Corner reflector, Half
  mirror, Grating, CD, Soap film, Slit, Blades, Screen, Black stop, Smoke patch, Tank of milky water.
- **Material list**: the Material card opens a list grouped by family (Liquids and ice, Glass and crystal,
  Coloured and frosted, Mirrors and metal, Coatings and gratings, Where light lands), each row with an engine-made
  picture and plain facts ("Bends 1.517 · Splits colour a little · Light slows to 65%"). Several pieces on one rig
  can be changed together with a tick box.
- **Rig tool** with options Orbit, Ride on, Aim at, Spin, then Copy around (with a count) and Mirror copy: drag
  from the thing that moves to what it goes round, rides on or points at (or to an empty spot for a point); a
  dashed line and a label ("go round Mirror") show what the drag will do. The inspector's **Moves** section lists
  each move with Stop / Let go and has + Spin, + Orbit, + Ride on, + Aim at (more later).
- **Handles**: drag to move, a round handle to turn, corners to scale; a picked moving thing shows its own handles
  (a spin's arrow you drag to change turns a minute, an orbit's ring and a square to change its size). **Show where
  things go** draws faint ghosts of where the picked thing will be over the next seconds.
- **Keyboard**: arrows move (Shift further), `[` `]` turn, N picks the next, Delete removes, Space plays, Esc goes
  back to Select.
- **Status**: Draft while moving (it plays live), then "Gathering light" and "Clean" as the still picture builds.
  In Slow light it says whether the table stands still or pieces move, and the light speed.
- **Light probe** **(My call)**: hover a beam to see its colours as a small spectrum and its strength.
- **Aim guide** (Round two; Aedan's pick; part 3): for the picked light, or the lights that reach the picked piece,
  a crisp dotted line shows where the middle of the beam goes, surface by surface, with a dot at each one. It is
  worked out on the processor the instant anything moves (one path a light at the middle colour, 550 nm; it bends
  through glass, bounces off mirrors and where glass turns it back, takes the stronger way at a half mirror, and
  stops at a screen or stop), so it stays sharp while the live light is still grainy. A switch in the Select tool's
  options turns it off. It is an editor helper and is never in the video.
- **Helper outlines** (follows from Aedan's Look pick): because a new piece has no outline in the video, the stage
  always draws its own thin helper outline for every piece, brighter for the picked one, so unlit pieces can be
  seen and picked. A **Preview** switch on the toolbar hides every helper to show exactly what the video will
  show. Helpers are never exported.
- **Everyday tools, written down (review fix)**: duplicate (Ctrl+D), copy and paste of things, snapping to a grid
  and to 15° turns (Alt turns snapping off), align and space evenly for several picked things, lock and hide in
  the tree. Where the Water stage already has one of these, Light uses the same code.
- **Timeline**: in Light, keyframes as today, plus the **Loops cleanly** readout and **Nudge to loop** (section 5).
  In Slow light: the same plain seconds ruler (no light-time ruler),
  each light's lane drawing what it sends over time (flashes as pulses, drag them), a **Light reaches** lane
  marking when the first flash reaches each piece or rig, and a lane for each moving rig.
- Toolbar: a **Light scene** or **Slow light scene** chip, **Quality**, **Export**. Build | Grade modes; Grade works
  on the light picture with the masks the Light renderer hands the shared finish (section 9).

### 9. Where the code goes

- `bpe-core`: `SimKind::Light` and `SimKind::SlowLight`, the new `SlotId`s, the Light things' data (outlines,
  motion lists, Fires).
- **`bpe-light`** (new crate): the engine (`trace/`, WGSL compute, with the lookup of which piece holds a point and
  the step that moves a path through its medium), materials and spectra (`optics/`: index curves,
  metal colour curves, filter curves, CIE curves, light spectra), drawing (`draw/`: lines, fans, tone and colour
  mapping), time (`time/`: arrival times, still-table flight frames, moving-table stepping and checkpoints), and
  `reference/`, a slow exact tracer on the processor used only by tests (section 10). It hands the
  shared finish a colour picture, a light picture and silhouettes for each piece, as Water mode's renderer does
  (`2026-11-24-water-mode-design.md`, section 6, step 7). The colour picture it hands over is already in ordinary
  screen range (tone and colour mapping are `bpe-light`'s last step), so the shared finish is untouched and Balls
  and Water stay byte-identical. `bpe-light` keeps its full-range picture up to that last step, so part 11 can take
  it from there; how Effects and Grade apply to an HDR export is settled in part 11's own design round **(My call,
  from the builder check)**.
- `bpe-kit`: the Light thing kinds, cards and settings (`things/light_*`, `modules/light_*`), rig motion (worked
  out with `bpe_core::maths`), the looks table, the palette's ready pieces.
- `bpe-studio`: `light_mode/` (stage, rail, options strip, handles, palette, material list, probe, aim guide,
  helper outlines, loop readout, Slow light timeline lanes).
- `bpe-sound` (part 10): the notes sensors play, through the voices it already has.
- `bpe-cli`: a Light clip source in `FrameMaker`, so a Light scene exports. Water mode needs the same clip source
  (its part 8); whichever mode gets there first builds it for both **(My call)**.

### 10. Checks

- **Optics tests** check the numbers against the textbook: Snell's law and total internal reflection angles,
  Fresnel shares at several angles for both polarisations, the Brewster angle, a prism's deviation against the
  formula at several wavelengths, a lens's focus against the lens formula, the index curves against their data,
  the time through a slab against its group index, the grating's angles, energy kept (light in = out + soaked
  up), and metal colours.
- **Against a slow exact tracer (review fix).** `bpe-light` carries a second, very simple tracer that runs on the
  processor in double precision and is used only by tests. For each test scene the card engine's light picture is
  compared with it, region by region, within a stated tolerance. Light quality is measured, not judged by eye.
- **Pieces inside pieces**: a glass ball's focus in air and under water against the lens formula with the ratio of
  indexes; an air bubble in glass spreads light; two touching blocks of one glass bend nothing at the join.
- **Loops**: a scene the readout calls clean has an identical first frame and frame at Length; a nudged scene too.
- **The same frame twice** on the same device is identical.
- **Pictures**: picture tests at 270 x 480 through `test_device()`; full-size look scenes in `full_size_look.rs`
  (the Lighthouse, a prism, a lens focus, a mirror room, a flash in flight, a frosted piece with smoke and a white
  wall, a dim smooth glow); pinned pictures on Aedan's card. The dim glow is also looked at after it has been
  packed into an mp4, because that is where banding shows; the shared finish already dithers (`post.wgsl`), and the
  Light picture must go through it **(review fix)**.
- **Edits**: every setting of every Light thing kind changes the picture when it should (the Light twin of
  `restarts.rs`).
- Speed is timed on the RX 9070 XT by the Remote Control recipe and written into the notes.
- Balls and Water goldens and pinned pictures must not change in any part.

### 11. Sensors that hear the light (Round two; Aedan's pick; part 10)

A **Sensor** is a small piece that notices light. This is an outline: the part starts with its own short design
round with Aedan (which sounds, what else a sensor may trigger), as Army mode's later systems do.

- **What it is**: a thing of its own (`light_sensor`) with a **Shape** (dot or bar), **Hears** (any light, or only
  a band of colours; how much light counts as lit) and Moves. It takes in the light that reaches it.
- **What it does first**: plays a note each time it goes from unlit to lit. Its **Sound** card picks the note (from
  a scale set on Scene settings, or by hand) and the voice, reusing `bpe-sound`. A beam swept by a mirror drum
  across a row of sensors plays a run; two wheels at different speeds make rhythms nobody wrote. The simulation
  leads and the music follows.
- **Timing**: note times must be right to a few thousandths of a second, finer than a frame. They are worked out
  before playback by following only the light that can reach a sensor at many moments a frame, from the scene and
  the time alone, so the preview and the export agree.
- **Later, in the same part or after it**: a sensor switching another light on or off, or starting and stopping a
  move. That makes motion depend on what the light did earlier, so the sensor times are worked out once and kept as
  a table (like the pendulum in section 5), and everything after reads the table.
- A Light scene's export then carries sound through the same mix as a Balls scene.

### 12. Brighter, purer colour on phones: HDR export (Round two; Aedan's pick; part 11)

The engine already adds light up as real colour and brightness and only squeezes it into ordinary video at the end
(section 2). Laser and rainbow colours lie outside what ordinary video can hold, and phone screens show more.

- **First step, before anything is built**: export one short clip by hand as HDR and upload it to YouTube,
  Instagram and TikTok from Aedan's accounts, to see what each does with it. YouTube and Instagram document HDR
  uploads; TikTok was not confirmed in the review. The part goes ahead only for the platforms where it holds up.
- **Then**: an **HDR** choice in the Export window beside the ordinary one. It keeps beams brighter than white and
  colours out to the wide range HDR video carries, packed as 10-bit HEVC (today's export is 8-bit, `bpe-cli`).
  The ordinary export stays the default and does not change.
- The editor's stage shows what Aedan's monitor can show; the Export window says so.

## Parts

Each part is its own thread and pull request, ends with something Aedan can open or watch, and gets one Opus
review.

1. **The light engine.** `bpe-light` on its own: paths with real colour, exact Fresnel, index curves, total
   internal reflection, crown glass, water, Air, a mirror, black and white walls, haze, white beams, lasers and
   lamps; **pieces inside pieces**; scattered light that keeps going; the path loop with **room for curved paths**
   and one graded test medium; both ways of drawing (lines and fans) compared at full size for cleanness and speed
   on the RX 9070 XT, and the better kept; whole-number sums; the slow exact tracer the tests compare with; quality
   levels set from measurements, for a still frame and for a moving one; test scenes (prism, lens focus, glass
   ball in air and under water, a bubble in a block, a six-prism lighthouse posed at several moments, mirror room,
   a frosted piece with smoke and a white wall). Ends with full-size pictures and a short film for Aedan from a
   test harness, a verdict on the drawing method, and measured export times.
2. **Light scenes open.** `SimKind::Light`, the Light tile, the Light things and cards as data, the Light stage in
   layout A with the rail and options strip, the engine's light live under the pieces, Draft and Clean when still,
   helper outlines and the Preview switch.
3. **Pieces and materials, first set.** The palette with engine-made pictures, handles and pen shapes; the
   materials listed at the end of section 3 and the material list; the **Look card** (pieces drawn by the light);
   the remaining light types (Spotlight, Strip, Sun, Panel), real light spectra, Switching, Rays on beams and
   Fades with distance; the light probe and the **aim guide**; the **Word** piece; the everyday tools (duplicate,
   copy and paste, snapping, align, lock and hide).
4. **Motion and rigs.** Keyframed poses and keyframes on every Shape, Material and Look number, every motion in the
   table of section 5 (with **Ripple, Jiggle and Breathe**), attach chains, Copy around, Mirror copy, Copy in a row
   and in a grid, Re-space, editing several selected pieces at once, Show where things go, the Shutter setting,
   the **Loops cleanly** readout and **Nudge to loop**.
5. **Camera, looks and export.** Camera moves, the Exposure card, film glow, colour mapping and tone, the looks,
   the **floor that catches light** and the ready papers, **Drift and Dust** in the air, the shared finish with
   Effects and Grade, the Light clip source and mp4 export with a time estimate, the fast-blink note. **Aedan can
   export the Rainbow Lighthouse video here.**
6. **Slow light, still table.** `SimKind::SlowLight` and its tile, the Light speed card, each light's Fires,
   arrival times and group speeds, exact echoes, still-table tracing at high path counts, the Slow light timeline
   lanes (Fires lanes, Light reaches), camera delay, loops that include the flashes. **Aedan can export a flash
   crossing the Lighthouse here.**
7. **Slow light, moving pieces.** Stepping with checkpoints, light meeting moving pieces, Doppler colours.
8. **Materials, second set.** Dichroic glass, thin films, gratings and CD, fluorescence and ultraviolet lights,
   corner reflectors, opal, milky water, and the remaining glass kinds, metals and brushed finishes (listed at the
   end of section 3).
9. **Light that curves.** Sugar water, Graded glass and Heat (section 3), in Light and in Slow light.
10. **Sensors and sound.** Section 11, starting with its own short design round.
11. **HDR export.** Section 12, starting with the test uploads.

Order: 1, 2, 3, 4, 5 in a row (5 gives the first video). Then 6, 7, 8 and 9 side by side. 10 and 11 come after the
first video and need nothing from 6 to 9; Aedan says when **(My call: he picked yes on both, and I placed them after
the first video so each new system can be tried on its own)**.

**How it sits with Water mode** **(My call)**: part 1 touches only the new crate, so it can start whenever Aedan
says without disturbing Water mode's checkpoint after C2. Part 2 changes the chooser and `SimKind`, which Water's
part 2b also touches, so the two are not run at the same time.

## Risks

- **Clean enough at full size.** Grain-free light at 1080 x 1920 is the whole point. Fans are the main lever,
  more paths the second; part 1 measures both before anything else is built on them.
- **Whole-number sums can overflow** in a focus point thousands of times brighter than the haze. Part 1 picks the
  sizes and scale so a frame cannot overflow, and tests a laser focused to a point.
- **Screen colours for laser light.** Pure colours lie outside what a screen shows; mapping them badly makes
  lasers look flat or wrong. Part 1 shows Aedan red, green and blue lasers and a rainbow at full size.
- **Slow light with moving pieces is the one part with history**, so scrubbing it is slower than the rest.
  Checkpoints are the cure; if stepping is too slow at Final it draws at Good while editing.
- **Many pieces.** Hundreds of pieces with long bounce chains may be slow. The search structure and the bounce
  limit are the levers, measured in part 1 with a mirror room.
- **Export time.** At the Final target a 30-second video is hours. Part 1 measures a moving frame and sets the
  Best target (section 2); if it cannot be met, Aedan is told before part 2.
- **Surfaces that touch.** Two pieces sharing an edge, or one just inside another, put two surfaces at nearly the
  same place, where rounding could let light leak or bend twice. The rule in section 2 (look up the material on
  each side, go straight on when they match) is the cure; part 1 tests touching blocks, a ball resting on a tank
  wall, and a piece half out of the water.
- **Pieces that cannot be seen.** With the light drawing the pieces, an unlit piece is invisible in the video by
  design. The editor's helper outlines are what keep that workable; part 2 builds them before part 3 turns outlines
  off.
- **Scattered light is the grain.** Scatter bounces, frosted glass and smoke are where clean pictures cost most.
  Part 1 measures them; the lever is the quality level's path count for scattered light, set apart from clear
  light.

## Answered by Aedan (2026-11-26)

- The light table is the main premise of the mode.
- First video: most like the Rainbow Lighthouse; slow motion that shows light travelling.
- Goal: placeable pieces, any of which move or turn; rig tools ("object X orbits object Y"); real time and both
  slow motions; the quality of the light simulation and the range of things it meets matter most.
- (2026-11-27) Slow motion is its own mode, not timeline sections. Editor picks: layout A, piece pictures, the
  material list, all three rig tools, the probe, the status readout and the keys (section 8).
- (2026-11-27) Slow light: the video's Length is set as normal and Light speed is chosen separately (section 7).
  Slow light picks: the mode, its tile, Fires, the Fires lane, moving pieces and the glows (section 8).

- (2026-12-02, review round two, picks on https://claude.ai/artifact/B4YBHKeP1XS9Aw3MfMe81m) Yes to all eleven:
  pieces inside pieces, the Look card with **new pieces drawn by the light** (look B), living air with **a new
  scene starting even** (A), a floor the light shows, the aim guide, videos that loop, rippling glass, light that
  curves, words made of glass, sensors that hear the light, and HDR export. No notes, and no objection to the
  review's fixes (export time, hard cases in part 1, the exact checker, scattered light going on, lamp falloff,
  everyday tools, keyframes on every number, the fast-blink note, the banding check).

Told to Aedan as my calls, open to change: a flat table rather than 3D, pieces move by rigs only (no falling and
colliding yet), no sound at first, Light and Slow light as choices beside Balls and Water. Settled after the builder
check, also open to change: Copy around makes separate pieces on a Rig, edited
together by selecting them, rather than live copies. From round two, my calls: sensors and HDR come after the first
video; the floor shows light without dimming it; a Word is made once and not kept live; Rays on beams; Copy in a
row and in a grid. From the round two builder check, my calls: the list order only decides between see-through
materials (mirrors, stops and screens always act); a Loop switch on Scene settings; Floor shows by itself; a New
pieces card that looks can set; the engine poses each path at its own moment from part 1; the Light picture reaches
the shared finish in ordinary range.
