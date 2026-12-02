# Trim the checks: less work on the owner's graphics card

Owner's choice 2026-12-02 15:13Z ("All four trims", thread "Trim the full checks"). The analysis behind it is in
the project files, `ballphysics/checks-trim/findings.md`: the card job ("Pictures (owner's graphics card)", one
runner, bpe-gpu-1) is the only check anyone waits for. It took ~23 min a run on 2026-12-02 (~10 in late November),
was busy 746 of the last ~1,140 minutes, and threads queued up to 91 min. Everything else runs side by side on the
PC in ~7 min and stays as it is.

## Goal

Cut the card's work by ~40% without dropping any check that can fail on a pull request:

- **A. Timings only at night or when asked.** "Timings on the card" (now ~9 min, 511 s of it `water_final`'s
  ignored timing tests) and "Army speed on the owner's PC" only write numbers to the job summary and never fail.
  They stop running on pull requests and pushes; they run in the nightly check and in a manual run that ticks a new
  "timings" box.
- **B. A merge into main checks what it changed.** A push to main runs `affected.py` against the commit before the
  push (`github.event.before`) instead of `--all`, so a notes-only merge runs only Format (it ran the whole card job,
  ~26 min, six times in nine days).
- **C. The card checks main once a night, not after every merge.** A push to main skips the card job; the fast PC
  checks still run on every merge. A scheduled run checks everything on main each night (card included, with the
  timings), unless main hasn't moved since the last nightly that passed.
- **D. A build store on the card.** The card job keeps compiled pieces by their contents (sccache, local disk), so
  switching between branches stops rebuilding every workspace library from scratch.

## Files

- `.github/workflows/ci.yml`: all four trims.
- `docs/notes/checks.md`: the table, "Only what a change affects", the card section (nightly, timings, build store).
- This plan (with an "As built" section once it lands).

Not touched: `.github/workflows/gpu-pictures.yml` (Refresh GPU pictures), `.github/scripts/affected.py` (its
`<commit>` argument already does what B needs), `.config/nextest.toml`, the PC runners and the card runner's setup.

## Design decisions

### Triggers and concurrency (`ci.yml` top)

- Add `schedule: - cron: '17 10 * * *'`: 10:17 UTC, 2:17 AM in Los Angeles in winter (3:17 AM in summer). Off the
  hour, where GitHub's scheduled starts bunch up and slip.
- Add a `workflow_dispatch` input `timings` (boolean, default false): "Also run the speed timings on the card".
  The Refresh GPU pictures workflow starts CI through `workflow_dispatch` with only `ref`, so its runs keep
  `timings` false and don't add 9 minutes.
- Concurrency group: `ci-${{ github.event_name == 'schedule' && 'nightly' || github.ref }}`. A scheduled run gets
  its own group: in the shared `ci-refs/heads/main` group a merge arriving while the nightly waited for the card
  would cancel the pending nightly (GitHub keeps one pending run per group). Pull requests keep their group
  (`refs/pull/N/merge`) and their cancel-in-progress.

### "What changed" (`changes` job)

- Job-level `permissions: contents: read, actions: read` (the nightly lookup lists workflow runs). Every other job
  keeps the workflow's `contents: read`.
- The pick, by event:
  - `pull_request`: `affected.py HEAD^1`, as now.
  - `push`: the base is the head SHA of the last *successful* push run of `ci.yml` on main
    (`gh api …/runs?branch=main&event=push&status=success&per_page=1`), falling back to `github.event.before` when
    the lookup fails or returns no SHA. If the base is not all zeros and `git fetch --no-tags --depth=1 origin <base>`
    works, `affected.py <base>` (the diff needs only the two trees). Otherwise `--all`, so a branch creation or a
    failed fetch can never skip a check. Why not just `before` (review): main's group keeps one running and one
    waiting run, so a third merge cancels the waiting one, and a run that fails would be followed by a green run
    that checked only the next merge. Against the last passing push, every merge since main was last green is
    checked again.
  - `schedule`: the head SHA of the latest *successful* scheduled run of `ci.yml`
    (`gh api repos/<repo>/actions/workflows/ci.yml/runs?event=schedule&status=success&per_page=1`). Same as HEAD:
    nothing to check (empty input to `affected.py`, which prints `code=false`), the night's run is a handful of
    seconds. Anything else, including an API error or no earlier nightly: `--all`. A failed nightly therefore runs
    again the next night even if main stayed put, so a red main keeps showing.
  - `workflow_dispatch`: `--all`, as now.
- Two new outputs, written in the same step after `affected.py`'s lines so the step summary shows them:
  - `card=true` when `code=true` and the event isn't `push`. (`fork` stays separate.)
  - `timings=true` for `schedule`, and for `workflow_dispatch` with the `timings` box ticked; else `false`.
- The "Pick the machines" summary line about the card says, on a push, that a merge into main skips the card and
  the nightly checks main instead.

### Card job (`gpu-pictures`)

- `if: needs.changes.outputs.card == 'true' && needs.changes.outputs.fork == 'false'`.
- "Timings on the card": `if: needs.changes.outputs.timings == 'true' && !cancelled()` (was `goldens_kit`).
- "Army speed on the owner's PC": `if: needs.changes.outputs.timings == 'true' && !cancelled()` (was
  `goldens_army`).
- New step "Build store (sccache)" after "Which card", before "Tests on the card", `continue-on-error: true`:
  - sccache 0.10.0 (released 2025-02-24), the `x86_64-pc-windows-msvc` zip from the project's GitHub release; its
    CRT is linked in (imports only system DLLs, checked), so it runs without a Visual C++ runtime.
  - Kept in `$env:BPE_GPU_TARGET\sccache` (`F:\bpe-gpu\target\sccache`). Not `F:\bpe-gpu\sccache`: the runner
    account may only look inside `F:\bpe-gpu` itself and write the folders `setup-gpu-runner.ps1` lists (`target`
    is one; review). The exe's SHA-256 (`f3eff601…00d7`) is checked every run; a missing or different exe is
    downloaded again with `curl.exe --retry 10 --retry-all-errors` (as `common.ps1`'s `Get-Download`: this PC's
    network damages downloads now and then) and the zip's SHA-256 (`6d8823b5…0578`, the release's published one)
    checked before unpacking.
  - Starts the server in this step (after `--stop-server` for any server an earlier job left), with
    `SCCACHE_DIR=…\sccache\cache`, `SCCACHE_CACHE_SIZE=10G` (sccache drops the oldest pieces past that itself;
    the build files' own 100 GB limit is unchanged) and `SCCACHE_IDLE_TIMEOUT=7200` (past the job's 90 minutes, so
    one server lasts the job but can't stay forever). Then sets the server to below-normal priority, like the tests,
    and only then writes those settings and `RUSTC_WRAPPER` to `GITHUB_ENV`. A wrapper whose server can't start
    fails every compile instead of falling back, so the start is checked here, not left to the first compile.
  - Any failure: the step fails softly before setting `RUSTC_WRAPPER`, and the job builds exactly as before.
- New last step "Build store hits", `if: always() && env.RUSTC_WRAPPER != ''`, `continue-on-error: true`: prints
  `sccache --show-stats` and puts the request, hit and miss lines in the job summary, so the saving can be measured.
- What sccache can and can't keep: libraries (rlibs) are kept, which covers every dependency and the workspace
  crates as other crates use them. Test programs, the editor binary, build scripts and proc-macros are linked
  programs and always build. So part of the ~4 min stays; how much goes is measured on the runs after the first.

### Gate (`test` job)

- "The tests that draw passed on the owner's graphics card": the fork check stays; then
  `test gpu = success || { test gpu = skipped && test card = false; }` (was `code = false`). On a push to main the
  card is skipped on purpose and the gate passes once the PC checks do.

## Things not to do

- Don't add sccache to the Refresh GPU pictures job: it holds a write token and keeps its own build folder so that
  nothing a pull request built can reach it. A shared store would undo that.
- Don't add sccache to the PC's Linux runners or GitHub's machines: they aren't what anyone waits for, and rust-cache
  already covers GitHub's.
- Don't make the timings or Army speed steps fail a run, and don't drop them: the nightly keeps the numbers coming.
- Don't touch the card runner's queue (Light and Sand threads are using it).
- Don't change what a pull request checks (apart from dropping the timings).

## Edge cases

- Merges land seconds apart: main's group runs one and keeps one waiting, so a third merge cancels the waiting run.
  The next run compares with the last push that passed, so it covers the cancelled merge too. A failed push run
  likewise leaves its merge in the next run's range until one passes.
- A push that only changes notes: `code=false`, every heavy job skipped, gate passes (as for a notes-only PR).
- A push that changes `.github/` or `Cargo.lock`: `full=true`, everything on the PC; the card waits for the night.
- The PC is off at night: the nightly's PC jobs run on GitHub's machines, its card job waits in the queue like any
  other (GitHub drops it after 24 hours; the next night starts a new one). It is then first in line when the PC comes
  on, about 25 minutes ahead of that morning's pull requests. Accepted for now (review, minor): skipping the card
  while the PC is off would let the nightly pass without a card check and then look "done" the next night.
- No successful nightly yet (the first night): `--all`.
- A manual run on main without the box ticked: everything except the timings, as a manual run did before minus them.
- A fork pull request: unchanged (card skipped, gate fails with the fork message).

## Verifying

1. `python3 -c 'import yaml; yaml.safe_load(open(".github/workflows/ci.yml"))'` parses; read every changed `if:` and
   output name against the job that sets it.
2. The pick logic, run locally as a script copy for each event with stand-in variables: a notes-only push (`before`
   = `553ddad^` for #238's commit `3acb826` → `code=false card=false`), a code push (#267 → `code=true card=false`),
   a pull request (`card=true timings=false`), a nightly with HEAD = last nightly (`code=false`), a manual run with
   the box ticked (`timings=true`).
3. The nightly lookup's `gh api` query, run here, returns a SHA or nothing without error.
4. This pull request's own CI (it changes `.github/`, so it runs everything): every job green; the card job's log
   shows "Build store (sccache)" set up, the timings and Army speed steps skipped, and "Build store hits" printed.
5. After merging: the push to main skips the card and the gate is green; the first nightly (10:17 UTC next day) runs
   the card and the timings; a later card run shows cache hits. Report the measured card times.

## Review (2026-12-02, before the first push)

One review of the whole change. Fixed: the build store's folder was outside what the runner account may write (it
would have failed softly every run); the server is now started and checked in the setup step (a wrapper whose
server can't start fails every compile); the download retries; the idle limit is two hours instead of never; main
pushes compare with the last passing push instead of `before` (cancelled waiting runs and failed runs); the
concurrency comment's reason. Left: the nightly being first in line when the PC was off (above).

## Merged with Sand S1 (#272)

Sand S1 landed on main while this was in review and added "Sand speed on the owner's card" to the card job (a
continue-on-error pace table, on every change that picks `bpe-sand`). It is a timing like the others, so it follows
trim A too: `timings == 'true' && sand == 'true'`. A branch can still be measured on demand with the
`sand-card-pace` label (`sand-card.yml`).

## As built

- PR #273 (merged 2026-12-02, main 5a26fbe): trims A, B and C, and D's step. Its own full run passed every job.
  The card job showed the new shape: "Timings on the card", "Army speed" and "Sand speed" skipped. Its test step
  still took about 30 minutes, almost all of it bpe-sand's GPU tests (behaviour tests 1,090 to 1,378 s each),
  which Sand S1 had just added. They are the card job's length now whenever bpe-sand is picked (any change
  reaching bpe-core, bpe-gfx or bpe-water). The Sand thread was told; that is its call or the owner's.
- D failed softly on that run, as designed: `sccache --stop-server 2>$null` with no server running printed to
  stderr, and under the card's PowerShell a native program's stderr becomes an error that ends the step. So
  `RUSTC_WRAPPER` stayed unset and the job built as before. The follow-up runs every sccache call through
  `Invoke-Sccache`, which uses `Start-Process` with output to files and waits for that one process only (at most a
  minute). Output to files also means a server the call leaves running can't hold the step's output open. The
  repository's other steps get round the same stderr trap with `cmd /c "… 2>&1"`.
