# The gate work plan (2026-12-23)

The question: a pull request's gate should end within 20 minutes when several run at once. Can the
gate reach that by leaving out more lanes, and what would it miss? This note counts the last 100
gates that finished with a verdict, replays them under other rules, and proposes one change. It
changes no lane, step, script or workflow. It is the first part of the roadmap task `gatework`.

The short answer: no. Choosing lanes better saves 3 to 4 percent of the job minutes and moves 16 of
the newest 60 green gates within 20 minutes to 16 or 17. The aim needs 42. With unlimited runners
the best choice of lanes gives 21. Two things hold a gate above 20 minutes, and neither is a lane
that ran for nothing:

- **The long browser lanes.** `e2e-timed` works 18.4 minutes at the median and `middle-wide` 17.2,
  and both start only after a build.
- **A moved git pin.** 33 of the 100 gates move a first-party library by revision. The nix builds
  then compile every third-party crate again. None of the 33 ended within 20 minutes.

The proposal is to shorten that chain, a build and then a long browser lane, and to keep today's
rule for leaving lanes out. In the model it gives 37 of 60 with 20 runners and 48 with unlimited
runners. So the aim of 42 is near, and this note does not promise it.

## 1. What was counted

Everything here was read on 2026-12-23 from GitHub's Actions API, the job logs and this
repository's history.

| | |
|---|---|
| the gates | the newest 100 pull request runs of `gate.yml` that finished green or with a red lane |
| created | 2026-12-20T23:44:02Z to 2026-12-23T05:19:45Z, on 53 branches |
| verdict | 76 green, 24 red |
| job minutes | 16,841 in all, 183 per gate at the median; 145 of them in the reruns of 9 gates |
| jobs | 1,845 ran, 251 were left out, 0 ended with `no verdict` |
| cancelled in the same span | 11 runs, 914 job minutes; 6 of them already held a red lane |
| cancelled after it, before the reading | 14 runs, 375 job minutes |

**Terms.** *Work* is a job's start to its end. *Wait* is its creation to its start; GitHub creates
a job when its `needs` are done. *Wall time* is a run's creation to the end of its last job, on the
first attempt. A *flake* is a lane that went red and then green on a rerun of the same commit.

**Wall time.** The brief gave 29 minutes at the median and 16 of 60 within 20. My reading:

| gates | median wall, min | within 20 min |
|---|---:|---:|
| the newest 60 green | 27.0 | 16 |
| all 76 green | 27.0 | 19 |
| all 100 | 26.9 | 27 |

In the newest 60 green gates the last lane to end was `e2e-timed` 35 times, `middle-wide` 13,
`pr-nix` 4, `plugins` 3, `guards` 3, `e2e-3` once and `phone-light` once.

**Waits are short, except in bursts.** Over the 2,084 first-attempt jobs the wait was 1.6 minutes
on average, 0.1 at the median, 5.0 at the 90th percentile and 19.1 at the 99th. The long waits stand
in two bursts, on 12-21 near 08:13 and on 12-23 from 04:43 to 05:19, where they reach 44 minutes.
The gate in the brief, whose jobs mostly waited longer than they ran, is what a burst looks like. At
least 18 of these jobs ran at once in 288 of the 1,846 minutes in which any ran, which is 16
percent.

## 2. How often the gate leaves a lane out today

| gates | what was left out |
|---:|---|
| 55 | nothing |
| 24 | `script-guards` alone |
| 13 | the Rust lanes: 5 gates that change only `web/`, and 8 that change only `docs/`, which leave out the web lanes too |
| 8 | the web lanes: changes to `app/cli` or `scripts/` alone |

A lane that was left out still takes a runner for about 0.6 minutes. The 251 of them cost about 150
minutes, under 1 percent of the work. The rule itself is cheap.

**Why not more often: these declared reads are wide.** The names are those of
`app/tooling/src/steps/table.rs`.

| step | its declared reads | why that is wide |
|---|---|---|
| `nix-module` | `Paths::All` | it runs four nix builds, and I found none that reads `docs/` or `memory/`; the `nix` lane ran in all 100 gates |
| the cargo steps (`RUST`) | everything but `web/`'s sources, `docs/`, `memory/`, `android/` and the changelog | this holds `README.md`, `.github/`, `nix/` and all of `scripts/`; outside `app/` I found the code reads two scripts, `tokens.typ` and two style sheets |
| `e2e` | everything but `app/`, `docs/`, `memory/`, `android/`, plus what the web build reads | this holds `README.md` and `.github/`; #503 changed READMEs and one fragment, ran every browser lane, and met three flakes there |
| `public-tree` | everything but the private history, `docs/`, `memory/`, `android/` | it holds the root prose files |
| `guards` | `Paths::All` | this one is right: three red gates of #524 came from `docs/` alone |

`deployed-shape` and `changelog` keep no pass, so `pr-nix`, `pr-history` and `build (app)` always
run.

**One read is too narrow.** The `e2e` scenes drive the real `suzatary serve`, but the step declares
neither `app/cli/src`, `app/server/src` nor `app/io-*/src`. A pull request that changes only those
leaves every browser lane out. 6 of the 100 gates changed `app/cli/src` and left them out: two
runs of #509, two of #533, and one each of #511 and #513. No nightly went red for it, but that says
little: #509 is not merged, #533 merged after the last nightly, and one nightly followed the others.

## 3. Table 1: each lane

Work is the median, with the 10th and 90th percentiles. The median wait is 0.1 minutes in every row
but `e2e-4`, where it is 0.2, so the table gives the mean and the 90th percentile. "Ran" counts
jobs, so a rerun counts again. No lane ended with `no verdict`.

| lane | ran | left out | work, min | wait mean / p90 | red by the change | red by a flake |
|---|---:|---:|---|---|---:|---:|
| `build (app)` | 100 | 0 | 7.8 (1.3–18.6) | 1.2 / 3.1 | 0 | 0 |
| `build (web)` | 100 | 0 | 6.0 (1.2–16.2) | 0.8 / 2.1 | 0 | 0 |
| `build (web-dev)` | 84 | 16 | 6.9 (1.2–15.6) | 0.9 / 2.4 | 0 | 0 |
| `checks` | 87 | 13 | 6.6 (4.2–8.8) | 1.3 / 4.1 | 7 | 0 |
| `e2e-1` | 85 | 16 | 10.3 (7.9–12.8) | 1.8 / 5.8 | 9 | 1 |
| `e2e-2` | 85 | 16 | 10.1 (7.7–11.9) | 2.0 / 5.0 | 8 | 1 |
| `e2e-3` | 88 | 16 | 12.2 (9.1–14.0) | 1.6 / 5.1 | 8 | 4 |
| `e2e-4` (old lane set) | 6 | 2 | 11.5 | 0.2 / 0.3 | 0 | 0 |
| `e2e-timed` | 84 | 16 | 18.4 (14.8–19.6) | 2.1 / 5.8 | 8 | 0 |
| `guards` | 100 | 0 | 7.2 (5.5–8.2) | 1.1 / 3.6 | 5 | 0 |
| `journeys` | 84 | 16 | 9.5 (7.5–10.8) | 2.1 / 5.0 | 6 | 0 |
| `middle-wide` | 78 | 14 | 17.2 (13.6–18.1) | 2.2 / 6.2 | 10 | 0 |
| `nix` | 100 | 0 | 4.1 (3.0–5.2) | 2.3 / 6.6 | 3 | 0 |
| `phone-dark` | 79 | 14 | 12.6 (10.2–13.9) | 2.1 / 6.3 | 9 | 1 |
| `phone-light` | 83 | 14 | 13.1 (10.3–14.2) | 2.0 / 6.9 | 10 | 2 |
| `plugins` | 87 | 13 | 10.8 (7.9–14.3) | 1.4 / 3.1 | 3 | 0 |
| `pr-history` | 100 | 0 | 5.8 (4.4–6.4) | 1.0 / 2.1 | 4 | 0 |
| `pr-nix` | 100 | 0 | 3.6 (2.9–4.7) | 2.1 / 4.8 | 6 | 0 |
| `script-guards` | 57 | 43 | 6.1 (4.4–6.5) | 1.4 / 4.6 | 0 | 0 |
| `test` | 87 | 13 | 8.5 (6.3–10.6) | 1.4 / 5.0 | 4 | 0 |
| `test-fixture` | 87 | 13 | 7.7 (5.8–8.8) | 1.3 / 4.5 | 2 | 0 |
| `web` | 84 | 16 | 8.2 (7.0–8.5) | 1.5 / 3.6 | 5 | 0 |

- The build jobs also failed 7 times, all by the change. They continue on error, so the lanes after
  them carry the verdict: `build (app)` 3 times, the other two twice each.
- The lane set changed on 12-21 near 02:30 UTC. The oldest 8 or so gates have `e2e-4` and lack the
  three gallery lanes, `phone-light`, `phone-dark` and `middle-wide`.
- **The start of a job is a large part of the work.** From the start to the lane's first step
  takes 2.1 to 2.2 minutes at the median, 1.4 for `nix`, `pr-nix`, `script-guards` and `web`, and
  1.0 for the builds. Together with the left-out jobs that is 3,552 of the 16,841 minutes, 21
  percent.

## 4. Table 2: each red that a change caused

116 lanes went red. 107 of them, in 24 gates, came from the change, and 9 were flakes. One row is
one gate; lanes that went red from the same defect share it. "All browser lanes" means `e2e-1` to
`e2e-3`, `e2e-timed`, `journeys`, `phone-light`, `phone-dark` and `middle-wide`. The step is `e2e`
where the row names none. **The change could reach the lane in every row.** The last column names
the dependency that carries it.

| PR | commit | lanes that went red (step) | changed paths | what carries the change to the lane |
|---|---|---|---|---|
| #500 | `d091d7df` | `phone-light`, `phone-dark`, `middle-wide` | `scripts/web-e2e.sh`, `scripts/e2e-part.sh`, `gate.yml`, `app/cli` | `e2e` runs both scripts |
| #503 | `6f1491d5` | `pr-history` (`changelog`) | `README.md`, `web/README.md` | the step reads the branch's diff and asks for a fragment |
| #506 | `cebd8fd3` | `e2e-1`, `e2e-3` | `app/pages` | `suzatary-pages` → the pages' wasm module → `build-web` → `e2e` |
| #512 | `5a694f51` | all browser lanes but `journeys`; `checks` (`libraries`); `pr-history` (`changelog`); `pr-nix` (`public-tree`, `deployed-shape`) | `app/pages`, both pins, `docs/libraries.md`, `context.toml` | `app/pages` as #506; `libraries` reads the lock and `docs/libraries.md`; `flake.nix` moved without `flake.lock`, which both nix steps evaluate |
| #512 | `f1892f91` | `checks` (`libraries`); `pr-history` (`changelog`); `pr-nix` (`public-tree`, `deployed-shape`) | both pins, `docs/libraries.md`, `context.toml` | as the row above |
| #516 | `9b85cac2` | `e2e-2`, `phone-light` | `app/pages`, `web/src`, `web/e2e`, a pin | `web/src` and the pages' module → `build-web` → `e2e` |
| #516 | `b51cac37` | `web` (`web-test`) | the same | `web-test` reads `web/src` |
| #516 | `bf88fbe0` | all browser lanes | `app/pages`, `web/src`, `web/e2e` | as `9b85cac2` |
| #516 | `5314e90b` | `middle-wide` | the same | as `9b85cac2`; no later head has run, so this could still be a flake |
| #523 | `2077df24` | `checks` (`libraries`); `e2e-1`, `e2e-3`, `e2e-timed`, `journeys`, `phone-light`, `phone-dark` | `app/pages`, `web/src`, a pin | the lock → `libraries`; the pages' module → `e2e` |
| #523 | `c80674e7` | `e2e-1`, `e2e-3`, `e2e-timed`, `middle-wide` | `app/pages`, `web/src`, `web/static`, a pin | as `9b85cac2` |
| #523 | `ae17b655` | all browser lanes and `web` (`build-web`); `nix` (`nix-web`); `pr-nix` (`public-tree`) | the same | a type error in `web/src/pages/program.ts`, which each of these builds compiles |
| #524 | `cf636f8b` | `guards` | `docs/design` | the leak guard reads every tracked file |
| #524 | `2fc9bcf5` | `guards` | `docs/design` | the same |
| #524 | `15e5c8fd` | `guards` | `docs/design` | the same |
| #533 | `b0b9e7c1` | `checks`, `guards`, `plugins`, `test`, `test-fixture`, `pr-history` (`changelog`), `pr-nix` | one file of `app/cli` | the crate `suzatary` did not compile, and each lane builds it or depends on it |
| #535 | `7866e7ac` | `e2e-timed` | `app/pages`, `web/src`, a pin | as `9b85cac2` |
| #535 | `96cd6926` | `web` (`web-test`); `e2e-2`, `phone-light`, `phone-dark`, `middle-wide` | the same | as `9b85cac2` |
| #536 | `544d74e4` | `test`, `test-fixture`; `journeys` | 89 files: `app/plan`, `app/cli`, `app/secretary`, `app/todo`, … | the crates under test; `suzatary` → `suzatary-server` → `suzatary-plan` is the served program, and `suzatary-wasm` → `suzatary-api` → `suzatary-plan` the browser's |
| #540 | `beeab01f` | `guards` | `scripts/`, `nix/`, `flake.nix`, `.github/`, `docs/` | a guard compares the scripts with the step table |
| #543 | `2e36cb54` | all browser lanes and `web`; `checks`; `test`; `plugins` (`build`); `nix` (`nix-web`); `pr-nix` | `app/wasm` | `suzatary-wasm` did not compile, and each lane builds the workspace or the module |
| #543 | `cd2f2512` | the same 14 lanes | `app/wasm` | the same |
| #545 | `99868ad0` | `checks` (`clippy`, `clippy-fixture`) | `web/src`, `app/api`, `app/lines`, `app/topics`, … | clippy reads `suzatary-topics` |
| #549 | `266ae243` | `e2e-1`, `e2e-2`, `phone-light`, `phone-dark`, `middle-wide` | `app/plan`, `app/pages`, `app/cli`, `scripts/web-e2e.sh`, … | `suzatary-wasm` → `suzatary-api` → `suzatary-plan`; `suzatary-pages`; `e2e` runs the script |

**One defect often makes many lanes red.** #543 needed one compile error to turn 14 lanes red,
twice.

**The flakes.** The first eight went green on a rerun of the same commit. The ninth was not rerun. I
count it as a flake because the change was two READMEs, the next head was green, and the same
assertion failed in #507 and #525.

| PR | commit | lane | changed paths |
|---|---|---|---|
| #497 | `fe3e20da` | `e2e-3`, twice | one file of `app/google` |
| #500 | `2f735c76` | `e2e-2` | as #500 above |
| #503 | `98eea7da` | `e2e-1` | `README.md` |
| #503 | `34d0023a` | `e2e-3` | two READMEs and a fragment |
| #507 | `959eba5e` | `phone-light` | `app/tooling` |
| #510 | `9dc4388b` | `e2e-3` | a pin |
| #525 | `f18c5b8b` | `phone-dark` | `app/cli`, `app/secretary`, `app/server`, `nix/`, … |
| #503 | `6f1491d5` | `phone-light`, not rerun | `README.md`, `web/README.md` |

## 5. Reds that master found later

**In the period of the 100 gates: none.** The nightlies of 12-21 (`cefd8f156`) and 12-22
(`8124f2654`) were green, and so was the only `gate/**` run (50758233419, 12-21). The 12-23 nightly
had not run at the reading.

The three nightlies before the period were red, each in one scene:

| nightly | run | commit | lane | scene |
|---|---|---|---|---|
| 12-17 | 50028092918 | `bd725b9b9` | `e2e-2` | `lensrestore`: the Inbox opens at its offset |
| 12-18 | 50270342825 | `d4a526e01` | `e2e-1` | `links`: a link from a new origin is allowed |
| 12-19 | 50470669054 | `3fcf2d48b` | `e2e-2` | `still`: Done moves its row into the pile |

Pull request gates built on those three commits ran the same lane green 29, 37 and 41 times in the
next 36 hours, and none of 40 later reds of those lanes failed in the same scene. So I infer that
all three were flakes. Nobody reran them, so this is not proven. I found no red on master that came
from a pull request whose own gate was green.

## 6. What each choice would have given on the same 100 gates

**The model.** I replayed the recorded jobs over 20 runners, first come first served, with the
recorded creation times, `needs` and lengths. The cancelled runs are in the queue too, and other
workflows are not. A lane that a choice adds takes its median length. This is a model, not a
measurement.

**Its error under today's rule.** My copy of the `affected` rule chose as the gate did in all 2,084
recorded cases. The replayed wall time is off by 0.04 minutes at the median, 5.3 at the 90th
percentile and 20.4 at worst, in a burst. It puts each of the 100 gates on the same side of 20
minutes as the record does.

**The choices of lanes:**

| choice | job minutes | lanes left out | newest 60 green within 20 min | the same, unlimited runners | reds it would have missed |
|---|---:|---:|---:|---:|---:|
| A. today's rule | 16,687 | 251 | 16 | 19 | – |
| B. A with narrower reads | 16,205 (−2.9 %) | 312 | 16 | 19 | 0 |
| C. B, with the web lanes chosen by the crates that the wasm modules depend on | 15,984 (−4.2 %) | 332 | 17 | 21 | 0 |
| D. C, with the served program's crates among the reads of `e2e` | 16,824 (+0.8 %) | 260 | 11 | 15 | 0 |
| E. A, with the served program's crates among the reads of `e2e` | 17,321 (+3.8 %) | 197 | 11 | 15 | 0 |
| F. A with fewer, fuller jobs | 15,920 (−4.6 %) | – | 17 | 19 | 0 |

- **B narrows these reads.** Root prose files leave every step but `guards`. `.github/` leaves the
  cargo and web steps. `scripts/` and `web/` leave the cargo steps, except the two scripts and two
  style sheets that the code reads. `nix-module` drops `docs/`, `memory/`, `web/` but its static
  files, the changelog, and the sources of crates other than `cli` and `tooling`. These are
  candidates; each needs a check before use.
- **F merges four pairs of lanes:** `checks` with `pr-history`, `test` with `test-fixture`, `nix`
  with `pr-nix`, `guards` with `script-guards`.
- **B and C would also have avoided three flakes**, all in #503.
- More runners do not help either: 30, 40 or 60 of them under today's rule give 19 of 60.

**No choice of lanes comes near 42 of 60, even with unlimited runners.** Most gates change
something that the long browser lanes do read, so those lanes still run.

**How far 100 gates can carry the zero in the last column.** Only the lanes that a choice newly
leaves out say anything about it: 61 for B and 81 for C, with no red by the change among them. By
the rule of three, the true rate of missed reds can still be about 5 percent of those lanes for B
and 4 percent for C. The gates are also not independent, since 100 gates came from 53 branches. The
count shows no reason against B or C. It does not show that they are safe.

## 7. What does hold a gate above 20 minutes

**A moved git pin.** 33 of the 100 gates change `app/Cargo.lock` or `app/Cargo.toml`. In none of
them did a crate from the registry change: each moved the revision of `prosopon`, `prodrome` or
both.

| | gates that move a pin | the others |
|---|---:|---:|
| all 100: gates | 33 | 67 |
| job minutes per gate, average | 217 | 145 |
| `build (app)`, median min | 18.4 | 7.3 |
| `build (web)` | 15.4 | 1.6 |
| `build (web-dev)` | 14.4 | 2.9 |
| newest 60 green: gates | 17 | 43 |
| median wall, min | 34.5 | 22.1 |
| within 20 min | 0 | 16 |

The logs give the cause. The nix layer that holds the third-party crates is keyed by the whole
`Cargo.lock`, so a new revision of our own library compiles all of them again: about 11 minutes of
`suzatary-deps` in one `build (app)`, and 10 of `typeset-full-wasm-deps` in one `build (web)`. A
pull request saves no store, so its next head does it again. The 33 gates hold 20 pairs of a branch
and a pin, so 13 or more of them rebuilt what an earlier gate of the same branch had built.
`build (web)` and `build (web-dev)` also compile some of the same derivations at the same time.

These 17 gates are 28 percent of the 60. While they stay above 20 minutes, 42 of 60 needs 42 of the
other 43.

**The long browser lanes** (from the logs of one or two green jobs of 2026-12-23 each):

- `middle-wide` runs four scenes of 130 to 155 seconds, one after another, in one browser on a
  4-core machine. `scripts/web-e2e.sh` gives each browser whole files, and the gallery is one file.
- `phone-light` does the same with about 360 seconds of scenes. `phone-dark` is built the same way.
- `e2e-timed` is as long as its longest file, `tiles`, about 520 seconds, and then runs `bigstore`
  alone for 105. One scene of `tiles`, the fifty shows and hides, takes 195 seconds. So a split has
  to go by scene, not by file.

**What shortening them would give, in the same model.** The savings are assumptions, not
measurements: a browser lane costs 6.5 minutes before and after its scenes, `e2e-timed` divides
evenly, scenes in parallel browsers save 5 minutes on `middle-wide` and 2.5 on each phone lane, and
"pins fixed" gives a pin gate the build times of the others.

| change | job minutes | newest 60 green within 20 min | unlimited runners |
|---|---:|---:|---:|
| today | 16,687 | 16 | 19 |
| pins fixed, alone | 15,822 | 17 | 19 |
| `e2e-timed` in two, alone | 17,226 | 19 | 25 |
| 1. `e2e-timed` in two, gallery scenes in parallel browsers | 16,514 | 28 | 32 |
| 2. as 1, and a branch builds each pin once | 16,079 | 35 | 40 |
| 3. as 1, and pins fixed | 15,649 | 37 | 48 |
| as 3, with `e2e-timed` in three | 16,188 | 39 | 51 |
| `e2e-timed` in three, gallery scenes in seven jobs, pins as today | 19,760 | 27 | 36 |

- Neither end of the chain gives much alone. Together they do.
- More jobs is the worse way to divide the gallery: it costs 3,000 minutes and gives less.
- If a browser lane costs 9.5 minutes around its scenes and not 6.5, row 1 gives 25, not 28.

## 8. The proposal

**Shorten the chain, and leave the choice of lanes as it is.** In two pull requests:

1. **The browser lanes.** `scripts/web-e2e.sh` runs the gallery's scenes in parallel browsers on the
   machine the lane already has, and `scripts/e2e-part.sh` divides `timed` into two parts by scene.
   This adds one job. Expected from the model: 28 of 60. The timed scenes measure time, so each part
   must still run what observes long tasks alone.
2. **The pins.** The nix layer of third-party crates is keyed by the registry's crates and not by
   our own libraries' revisions. If crane cannot do that, a branch keeps one build per pin, within
   the 10 GB that the repository's Actions cache holds. Expected with 1: 35 to 37 of 60.

Every lane stays on every pull request it runs on today, on master and in the nightly. So the
proposal adds no way to miss a defect.

**What would show that it was wrong:**

- After 1, `middle-wide` still works more than 12 minutes at the median over 20 gates, or a part of
  `e2e-timed` more than 13. Then the scenes compete for the 4 cores, and the split has to go
  elsewhere.
- After 1, the timed scenes go red without a change that explains it more often than today's 0 in
  84 jobs.
- After 2, a gate that moves only a pin still spends more than 8 minutes in `build (web)`.
- After both, fewer than 29 of the next 60 green gates end within 20 minutes. The model says 37, and
  chance alone moves a count of 60 by about 8 either way, so under 29 the model is wrong. From 29 to
  41 the model may be right, and the aim is still not reached.

**On the aim itself.** The model does not reach 42 of 60 with 20 runners: it gives 37, and 39 with
`timed` in three. With more runners it gives 48 to 51. So if both parts work and bursts still
hold the figure under 42, the next thing to buy or free is runners, which today would change little.
And 60 gates is a small sample: a gate whose true rate is 70 percent shows 42 or more only 56 times
in 100.

**A separate decision for the reviewer: the read that is missing.** Declaring the served program's
crates as reads of `e2e` closes the hole in section 2. It costs 0.8 percent of the minutes with the
narrower reads (D) and 3.8 without (E), and about 5 gates of 60 within 20 minutes under today's
lanes. After both parts, D costs about 1. I would do it third, for that reason. Until then the
nightly is what catches such a defect.

## 9. The five design questions

1. **What is a lane's verdict, as a function of what?** Of the bytes its steps read, the toolchain
   that `flake.lock` pins, and the step's command. For the timed scenes it is also a function of the
   machine's load, and for a flake, of chance.
2. **Does the repository already hold that fact?** Mostly. The step table declares each step's
   reads, and `--affected` compares them with the diff. Cargo's graph holds the rest: `cargo
   metadata` says which crates the served program and the wasm modules are built from, so
   `WEB_APP_SKIPS` need not be written by hand. For the proposal, the scenes' names and
   `performance.now()` already say what `timed` and the gallery are, and `Cargo.lock` already says
   which crates come from the registry.
3. **Which law makes leaving a lane out safe, and where does it fail?** If no byte a step reads
   differs from master's, its verdict is master's. It fails where a read is not declared (the served
   program, today), where the verdict is not a function (a flake), and where master's own verdict is
   not yet known, because the nightly runs once a day. For the pins the law is the same: equal
   registry crates and flags give equal builds.
4. **Can a step with a missing read be unwritable?** Nearly. Run each step in a tree that holds only
   its declared reads, as a nix build does, and a missing read is a missing file. The hole in
   section 2 could then not exist, because `e2e` could not compile the program it serves. This is
   not part of the proposal, and I have not measured what it costs.
5. **What does the proposal delete?** The second and later builds of third-party crates for a pin,
   and the one-browser run of the gallery. It deletes no lane and no rule. Deriving the reads of
   `e2e` from cargo's graph would delete `WEB_APP_SKIPS`.

## 10. Measured and inferred

- **Measured:** sections 1 to 3, the red steps and paths in section 4, the runs in section 5, the
  pin figures and scene times in section 7.
- **Inferred:** the ninth flake; that `5314e90b` was red by its change; that the three red nightlies
  were flakes; which reads are too wide.
- **Modelled:** every "within 20 minutes" of section 6, and all of the last table of section 7,
  which also rests on savings that nobody has measured.

## 11. The queries

The gates of the period. This returns 111 runs: 76 green, 24 red, 11 cancelled.

```sh
R=repos/fulfilium/suzatary-core
for p in 1 2; do
  gh api "$R/actions/workflows/gate.yml/runs?event=pull_request&created=2026-12-20T23:44:02Z..2026-12-23T05:19:45Z&per_page=100&page=$p" \
    --jq '.workflow_runs[] | [.id, .created_at, .conclusion, .head_sha] | @tsv'
done
```

The jobs of one run, every attempt, with each job's outcome. A rerun lists again the jobs it did not
run, with their old times, so count a job once per name, start and end.

```sh
gh api "$R/actions/runs/<id>/jobs?per_page=100&filter=all" --jq '.jobs[]
  | (.steps | map({(.name): .conclusion}) | add // {}) as $s
  | [.name, .run_attempt, .created_at, .started_at, .completed_at,
     (if $s.red == "failure" then "red"
      elif $s["no verdict"] == "failure" then "no verdict"
      elif ($s.gate // $s.build) == "skipped" then "left out"
      else .conclusion end)] | @tsv'
```

The step that failed in a red job, and what a commit changed from master:

```sh
gh api "$R/actions/jobs/<job id>/logs" | grep -o '==> [a-z0-9-]*: FAILED'
git diff --name-only "$(git merge-base origin/master <commit>)" <commit>
```

What the gate's rule chooses for a commit, and the nightlies:

```sh
scripts/merge-gate.sh --affected origin/master --no-live
gh api "$R/actions/workflows/gate.yml/runs?event=schedule&per_page=20" \
  --jq '.workflow_runs[] | [.id, .created_at, .head_sha, .conclusion] | @tsv'
```

The crates that the served program and the wasm module are built from:

```sh
cargo tree --manifest-path app/Cargo.toml -p suzatary -e normal --prefix none | sort -u
cargo tree --manifest-path app/Cargo.toml -p suzatary-wasm -e normal --prefix none | sort -u
```

## 12. Done: the pins

`nix/deps.nix` builds the registry crates in a layer of their own, below each dependency layer. That
layer is given the lock and the manifests with the revision of every library of ours replaced by
zeros, and empty sources for those libraries, so a moved pin leaves its derivation as it was.

Measured on x86_64, `Compiling` lines after a move of the `prodrome` pin, `master` then the layering:

| layer | `master` | layered | registry crates among them, layered |
|---|---|---|---|
| `suzatary-deps` | 809 | 115 | 0 |
| `suzatary-model-deps` | 175 | 40 | 0 |
| `suzatary-wasm-deps` | 172 | 55 | 0 |
| `suzatary-wasm-dev-deps` | 172 | 55 | 0 |

The two layers together are larger than the one they replace by 24 MiB, summed over the four.

Not covered: the typesetter's dependency layer is built by Prosopon's own flake, keyed by Prosopon's
lock, so section 7's ten minutes of `build (web)` stay until that flake does the same.

## 13. Done: the two lane splits and the `e2e` read (PR #555)

The timed scenes run in `e2e-timed-1` and `e2e-timed-2`, each gallery lane's shards share the
gallery scene by scene, and `e2e` reads the server its scenes drive.

Work of each lane in two gates, beside the medians of section 3, in minutes:

| lane | before | run 51308327204 | run 51319973487 |
|---|---|---|---|
| `middle-wide` | 17.2 | 11.0 | 11.1 |
| `phone-light` | 13.1 | 12.0 | 12.1 |
| `phone-dark` | 12.6 | 12.1 | 11.8 |
| `e2e-timed-1` | 18.4 (as `e2e-timed`) | 17.1 | 13.4 |
| `e2e-timed-2` | | 11.2 (one scene failed) | 8.2 |

`middle-wide` is within the 12 minutes of section 8. `e2e-timed-1` is over its 13 minutes in both
gates, by 4.1 and by 0.4:

- the scenes are divided by position, not by length: the first lane ran them for 584 and 500 seconds,
  the second for 274 and 210;
- the two gates differ mostly outside the scenes: the `e2e` step spent about 270 and 160 seconds
  there, and about 4.1 and 3.4 minutes passed before it started;
- in the second gate `tiles` took 332 of the first lane's seconds, and `bigstore` ran alone after
  the shards for 80.

No timeout or bound was raised.
