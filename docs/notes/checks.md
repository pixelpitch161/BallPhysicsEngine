# Checks and running tests

How the online checks are laid out, and how to run only the tests a change needs. The plan is
`docs/superpowers/plans/2026-11-21-faster-checks.md`.

## The online checks (`.github/workflows/ci.yml`)

Every job starts as soon as "What changed" has picked it, each on its own machine (the gate waits for the four test
machines). A pull request and a push to main run only what their changes can affect; the nightly and a manual run
check everything. A push to main skips the owner's graphics card: the nightly checks main there instead
(plan `docs/superpowers/plans/2026-12-02-trim-checks.md`).

| Job | What it does | Usual time |
| --- | --- | --- |
| What changed | `.github/scripts/affected.py`: the changed crates plus every crate that depends on them | seconds |
| Format | `cargo fmt --all --check` | under 1 min |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` | 1-2 min |
| Tests 1/4 ... 4/4 (debug, no drawing) | every test in the workspace, split four ways by cargo-nextest, two at a time per machine; the tests that draw end at once as passed (`BPE_SKIP_GPU_TESTS=1`) | see the PR |
| Pictures (owner's graphics card) | the tests that draw (and every other test but the Ubuntu-pinned goldens) on the owner's AMD card, native Windows; then the card-pinned pictures in release; timings only in the nightly or when asked. Pull requests, the nightly and manual runs, not pushes to main | about 14 min expected (23 before the December trims) |
| Tests | green only when all the test machines and the card passed: the one name to look for | seconds |
| Goldens (release) | physics goldens, sound goldens and the Army golden in `--release` | 10-15 min |
| Windows cross-build | the editor and the renderer for Windows | 3-10 min |

- **Splitting**: `cargo nextest run --workspace --profile ci --partition slice:<k>/4`. The slice partition lines up
  the tests of every test binary together and deals them out to the four machines, so a big binary (bpe-kit's unit
  tests) is shared out too and the one-test binaries don't all land on one machine (`count:` splits each binary on
  its own and piles them onto machine 1). nextest is pinned in `ci.yml`; move it on purpose. Each test runs in its
  own process. More machines means a shorter wait; more threads per machine doesn't work (the picture tests on the
  software driver run out of memory above two).
- **Only what a change affects** (plan `docs/superpowers/plans/2026-11-21-affected-checks.md`): notes and docs
  alone run only Format. A change in `crates/<x>/` tests `x` and every crate that depends on it (nextest `-E
  'package(..)'`, filtered before the four-way split); Goldens run only when bpe-kit, bpe-sound or bpe-army is picked, the
  Windows build only when bpe-studio or bpe-cli is. Anything else (`Cargo.lock`, `Cargo.toml`,
  `rust-toolchain.toml`, `.github/`, `.config/`, `assets/`, `crates/*/assets/`) runs everything. A push to main picks
  the same way against the last push to main whose run passed (falling back to `github.event.before`; fetched on
  its own; no commit to compare with checks everything), so a notes-only merge runs only Format, and a merge whose
  run was cancelled while waiting (main's group keeps one waiting run) or failed is checked again with the next. Try it locally with
  `python3 .github/scripts/affected.py main`. A new file outside these places runs everything until the script
  learns about it; a crate that reads another crate's files must be added to `SHARED_IN_CRATES` there.
- **Doc-tests**: nextest doesn't run them, so shard 1 runs `cargo test --workspace --doc` (there are none yet).
- **Caches**: Rust build files through `Swatinem/rust-cache` (shard 1 saves for the four test machines), and the
  downloaded system packages through `.github/actions/apt` (a slow Ubuntu mirror once cost 32 minutes). Change a
  cache's `prefix-key` / `cache-name` version to start it fresh.
- **Settings**: `.config/nextest.toml`. The `default` profile (local runs) and the `ci` profile both run two tests at a
  time and print SLOW for a test past two minutes; `ci` also keeps going after a failure. There are no retries: a
  flaky test should stay visible.

## On the owner's PC

Design `docs/superpowers/specs/2026-11-21-pc-test-runner-design.md`, plan
`docs/superpowers/plans/2026-11-21-pc-test-runner.md`, setup scripts `tools/pc-runner/`.

- **Where the jobs run**: "What changed" also picks the machines. When the repository variable `BPE_PC_HEARTBEAT`
  is under 180 seconds old and the change isn't a pull request from a fork, Clippy, the tests, Goldens (release) and
  the Windows cross-build run on the owner's PC (`runs-on: [self-hosted, bpe-pc]`) and the tests are one job
  (`Tests 1/1`) with the `pc` nextest profile (12 at a time with two lavapipe threads each, the slowest tests first). Otherwise they run on GitHub's
  machines as above. Format, "What changed" and the gate always run on GitHub's machines. The step summary of "What
  changed" says which and why. A manual run (Actions, CI, "Run workflow") can tick "Run on GitHub's machines".
- **The PC side**: WSL2 distro `bpe-ci` (Ubuntu 24.04, on `D:\WSL\bpe-ci`, `.wslconfig` 44 GB / 16 threads) with
  four runners `bpe-pc-1..4` (one per heavy job) as systemd services `bpe-runner@1..4` (user `runner`, `Nice=10`). Same glibc and Mesa
  lavapipe as GitHub's machines (each runner's `.env` forces lavapipe), so the goldens and pinned pictures match.
  Windows drives aren't mounted and Windows programs can't be started from it. Build files stay in
  `/home/runner/target/<job>` between runs (one folder per job, set by a `ci.yml` step, since a job can land on any
  runner); a job-start hook (`job-started.sh`) empties them past 150 GB when no other job is running. nextest and the pinned Rust are installed once by `setup-wsl.sh` (move nextest's version there and in
  `ci.yml` together). `bpe-heartbeat.timer` sets `BPE_PC_HEARTBEAT` every minute while GitHub lists a `bpe-pc` runner
  online, as user `beat`, whose `gh` login the jobs can't read. The Windows task "BPE checks (WSL)" starts the
  distro at logon.
- **Steps skipped on the PC** (`if: runner.environment == 'github-hosted'`): Free disk space, the apt action (the
  packages are installed once by `setup-wsl.sh`), rust-cache and the nextest install. `rustup toolchain install`
  runs under `flock`, since the four runners share one `~/.rustup`.
- **Fork pull requests**: their workflows need the owner's approval (repository setting "Require approval for all
  outside collaborators"). A fork can edit `ci.yml` to name the PC's label, and the runners keep their files between
  jobs, so **never approve a fork's run without reading its workflow changes**.
- **If the PC switches off mid-run**, its picked jobs stay queued until it is back (GitHub cancels them after 24
  hours). Cancel the run and use "Re-run all jobs" once the PC has been off 3 minutes ("Re-run failed jobs" keeps
  the old pick), or start a manual run with "Run on GitHub's machines".
- **Looking after it** (from Windows): `wsl -d bpe-ci -u root -- systemctl status 'bpe-runner@*'`; stop with
  `systemctl stop bpe-heartbeat.timer 'bpe-runner@*'` (the next run picks GitHub's machines after 3 minutes);
  `bpe-register` (as root) registers any runner GitHub dropped (it deletes runners offline for 14 days). Remove each
  runner with `./config.sh remove` in `/home/runner/actions-runner-<n>` and `wsl --unregister bpe-ci`.
- **Timings** (November 2026, all tests): see the PR that added this; cold start 41 minutes.

## The owner's graphics card

Design `docs/superpowers/specs/2026-11-22-gpu-picture-checks-design.md`, plan
`docs/superpowers/plans/2026-11-22-gpu-picture-checks.md`, setup scripts `tools/pc-runner/windows-gpu/`.

- **What runs there**: job "Pictures (owner's graphics card)" (`gpu-pictures` in `ci.yml`), on the native Windows
  runner `bpe-gpu-1` (labels `self-hosted, Windows, bpe-gpu`), an AMD Radeon RX 9070 XT. It runs the workspace with
  the nextest `gpu` profile, whose `default-filter` leaves out only the sound goldens (pinned to Ubuntu's maths
  library, which the sound's oscillators still use; the physics goldens run here too, `bpe_core::maths`), then `unlit_pictures`, `lit_flat_pinned` and `golden_liquid` in
  release, then (nightly, or a manual run that ticks "timings") the liquid, light and water timings into the job
  summary. The Linux test machines set
  `BPE_SKIP_GPU_TESTS=1`, so every test that draws ends there as passed at `test_device()` (under nextest it exits
  the test's process with 0; under plain `cargo test` it returns an error). The sound job's tests
  (`sound_job::tests`) each run alone there, as on the `pc` profile: they time themselves against real time, and
  beside seven other tests on a processor the Linux checks share they failed now and then (2026-11-22).
- **No fallback**: while the PC is off this job waits in the queue and the "Tests" gate stays pending (GitHub cancels
  a job queued 24 hours; re-run it once the PC is back). A fork's pull request never runs there, so its gate fails.
- **When it runs** (owner's choice 2026-12-02, "All four trims"): on every pull request with code, on a manual run,
  and each night. A push to main skips it (the "Tests" gate passes with the card skipped, `card=false` from "What
  changed"): the pull request already checked its merge with main, and the nightly checks main as it now is. The
  nightly (`schedule`, 10:17 UTC, its own concurrency group so a merge can't cancel it while it waits for the card)
  checks everything on main, timings too, unless main is at the commit the last *passing* nightly checked (then it
  does nothing; a failed nightly runs again the next night). Two merges that break a picture only together show up
  in the nightly, or in the next pull request's card check. From 2026-11-24 to 12-02 after-merge card checks mostly
  caught crashes at a test's end, not clashes.
- **Timings only when asked**: "Timings on the card", "Army speed on the owner's PC" and "Sand speed on the owner's
  card" never fail; the first took 9 of the job's 23 minutes (`water_final`'s ignored timing tests alone 511 s), so
  they run only in the nightly and in a manual run (Actions, CI, "Run workflow") with "Also run the speed timings on
  the card" ticked (`timings=true`; Sand's also needs `bpe-sand` picked). "Refresh GPU pictures" starts CI without
  it. For Sand, the "Sand on the owner's card" workflow (`sand-card.yml`, label `sand-card-pace` on a pull request)
  still measures a branch on demand.
- **Build store** (`sccache` 0.10.0, step "Build store (sccache)"): every branch builds in the card's one build
  files folder, so a job after another branch's rebuilt every workspace library (about 4 minutes). sccache keeps
  compiled libraries by their contents in `F:\bpe-gpu\target\sccache\cache` (10 GB, oldest dropped first; under
  `target` because the runner account can't add folders to `F:\bpe-gpu` itself); linked programs (test programs,
  the editor, build scripts, proc-macros) still build each time. The step downloads the pinned release once into
  `F:\bpe-gpu\target\sccache` with curl's retries, checks the zip's and the exe's SHA-256 (the exe's again each run),
  starts the server (below normal, two hours idle at most; every sccache call goes through `Invoke-Sccache`,
  `Start-Process` with output to files, because a native program's stderr ends a step on the card's PowerShell and
  a server left running must not hold the step's output open) and only then sets `RUSTC_WRAPPER`; any failure leaves it
  unset and the job builds as before. "Build store hits" puts sccache's counts in the job summary and stops its
  server. Never add it to "Refresh GPU pictures" (its write token and own build folder keep pull requests' builds
  away from it). To start the store fresh, delete `F:\bpe-gpu\target\sccache\cache`.
- **Pictures pinned to the card**: `crates/bpe-kit/tests/golden-unlit*.txt`, `golden-lit-flat*.txt`,
  `golden-liquid*.txt`, `crates/bpe-gfx/tests/golden-shapes.txt` (`paths_tests::shapes_draw_as_before`) and
  `crates/bpe-water/tests/golden-plain.txt` (`plain_pinned`, the plain water drawing of drops laid out by hand; one
  file for debug and release) and `crates/bpe-kit/tests/golden-water-looks.txt` (`water_looks_pinned`, the seven
  ready-made Water looks on hand-laid drops; one file too). Their first line names the card and driver they were made on (`bpe_gfx::card_golden`). On
  another card (a cloud container's lavapipe) the tests draw and check what they can, print "not compared" and pass;
  on the same card a difference fails, and says so when the driver changed.
- **Refreshing them**: Actions, "Refresh GPU pictures" (`gpu-pictures.yml`), "Run workflow", naming the branch (not
  main). It blesses those files on the card in debug and release, checks a second run matches, commits them to
  the branch, and starts CI there (a push with the workflow's token starts nothing by itself). Threads use it when a
  change is meant to move those pictures and after a driver update; the owner runs nothing.
- **The runner**: a Windows service running as the standard local user `bpe-gpu` (session 0 reaches the card; checked
  with `vulkaninfo`). Everything lives in `F:\bpe-gpu` (runner, `rustup`, `cargo`, MinGW, ffmpeg, build files in
  `F:\bpe-gpu\target\<job>`). Its `.env` turns off the overlay Vulkan layers installed on the PC
  (`VK_LOADER_LAYERS_DISABLE=~implicit~`), so OBS or Steam can't change a picture.
- **Known on the card** (2026-11-22, the owner chose to switch first and fix after): tests are left out of the
  `gpu` profile until each is fixed in its own change, which takes it out of the list there. All four are fixed
  and none is left out now.
  `swarm_tests::part_3_forces_move_a_swarm_as_the_exact_engine_does` was fixed (Pull toward its ball was 87 px off:
  the card fuses `place + velocity * dt`, and a pull flung particles passing by its centre whichever way that last
  bit said; a pull and a magnet's pull now fade to nothing inside 4 px of their centre, `docs/notes/particles.md`).
  `alloc::render_does_not_allocate` was fixed and runs on the card again (the sound's physics threads all start
  before the engine's first step returns; `docs/notes/sound.md`, "No memory taken while a block plays").
  `library::every_scene_plays_its_full_length_and_lands_its_payoff` was fixed (stem-battle's payoff came 26.5 s on
  Linux, 30.9 s on Windows): the physics called each platform's own maths library for sin, cos, exp, powf and the
  rest, and Windows' rounds a hair differently, which the chaotic fight grew into a different winner time. The
  physics now uses `bpe_core::maths` (the `libm` crate, plus glam's `libm` feature), the same on every platform;
  the payoff is 30.9 s everywhere, and the physics goldens run on the card too.
  `shadow_quality::a_shadow_edge_moves_on_smoothly` was fixed too (the lighting field's footprint maths, `foot_span`
  in `docs/notes/lighting.md`).
- **Finding a card-only difference**: a temporary test that reads back the pictures in question and fails on purpose
  (so nextest prints its output), pushed to the branch with CI started by hand (`workflow_dispatch`); the card job's
  log holds the prints. Compare them with the same test on lavapipe. WGSL allows a division to be 2.5 ULP off, and
  the card uses that freedom where lavapipe doesn't: never floor or ceil the result of a division meant to be whole.
- **Aborts after "test result: ok"** (0xc0000409, 2026-11-22): a graphics test passed, then its program was killed
  as it closed, a different test each time (about one run in nine). Windows' crash reports named AMD's OpenGL driver
  (`atio6axx.dll`, fast fail 7, the same offset each time): wgpu's default instance opens every graphics interface,
  OpenGL too, and that loads the card's OpenGL driver even though Vulkan draws. `bpe_gfx::headless_adapter` now looks
  on Vulkan, DX12 and Metal first and opens OpenGL only when they find no card (`headless_backends`; `WGPU_BACKEND`
  overrides). `a_test_device_does_not_load_the_opengl_driver` checks it on Windows. Make any new instance through it.
- **Reading crash reports on the card**: the runner account can read the Application event log
  (`Get-WinEvent -FilterHashtable @{LogName='Application'; Id=1000}`: faulting module, code, offset), and dumps land in
  `C:\Users\bpe-gpu\AppData\Local\CrashDumps`. Print them from a temporary step started by `workflow_dispatch`.
- **Timings**: the nightly's job summary, "Timings on the owner's graphics card" (`tests/liquid_speed.rs`,
  `light_speed.rs`, `water_final.rs`, bpe-water's `look_speed`).
- **Army mode's engine** (`bpe-army`, on the processor): `crates/bpe-army/tests/golden-army.txt` pins a hash of
  every fighter once a second for three setups and two Lucks; one file for debug and release (bless with
  `BLESS_GOLDEN=1 cargo test -p bpe-army --test golden`, then run it again without the variable in debug and with
  `--release`). It runs in debug on the test machines and on the card like every test, and in release in "Goldens
  (release)" whenever `bpe-army` is picked (`goldens_army` in `affected.py`). The card job's step "Army speed on the
  owner's PC" (`tests/speed.rs`, ignored by default; nightly, or when asked) adds its `army speed:` lines (fighters, milliseconds a step,
  times real time) to the job summary; it never fails the run.

## Running only the tests a change needs

Project rule: test what the change touches, CI runs the rest. In the cloud container (4 cores, 15 GB) keep picture
tests at two at a time.

```sh
# One crate's unit tests
cargo test -p bpe-core --lib
# One test file (tests/golden.rs)
cargo test -p bpe-kit --test golden
# Tests whose name contains a word
cargo test -p bpe-kit --lib liquid
# A crate with picture tests: two at a time or it runs out of memory
cargo test -p bpe-gfx --lib -- --test-threads=2
```

With cargo-nextest (`cargo install cargo-nextest --locked`, a few minutes once), the same picks work and the
two-at-a-time limit comes from `.config/nextest.toml`:

```sh
cargo nextest run -p bpe-kit --test golden
cargo nextest run -p bpe-kit -E 'test(liquid)'
cargo nextest run --workspace --profile ci --partition slice:1/4   # what CI shard 1 runs
```

- A cold build of the tests takes about 6 minutes; keep `CARGO_INCREMENTAL=0` and delete `target/debug` if the disk
  fills.
- Slowest test binaries (CI, November 2026): bpe-kit lib (~36 min alone), bpe-gfx lib (~18 min), `liquid_sound`
  (~9 min), `golden_liquid` (~7 min, one test), `ready_look_pictures` (~6 min, one test). Avoid running them unless
  the change touches them.
- Goldens: re-bless with `BLESS_GOLDEN=1`, once in debug and once with `--release` (CLAUDE.md). The pictures pinned to
  the owner's card can't be blessed in a container: use the "Refresh GPU pictures" workflow.
