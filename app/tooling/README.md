# suzatary-tooling

The repository's own tool, the binary `train`, which `scripts/train.sh` builds from its own
checkout before every verb: the nightly gate and its verdict table under `.git/train/gates`,
the release, the deploy, the merge gate's steps and the lock.

## Use

- `train nightly` gates origin's master in the live half, full, in one worktree under `.git/train`,
  and runs every step whatever one finds. GitHub runs the tree half (`.github/workflows/gate.yml`,
  scheduled). HUP, INT or TERM stop the run before anything waits, write
  no row and exit 128 plus the signal. It waits for the lock of another run. A red night files one
  todo on the instance's `[upkeep]` chain, once per tree, naming the failing steps and their logs.
- `train release` (`scripts/train.sh release`): the release of origin's master, cut only when that
  head's cached app loads the plugins the instance pins (`plugins.rs`, which the deploy asks too).
- `train core-settings [--dry] [<owner>/<repo>]`, at a terminal: core's Actions, workflows, rulesets
  and the secrets of its environments, the cache token and the public Android app's key. `--dry` sends the reads and prints each write.
- `train cache-unserved closure|list <in> <dir>` (publication.yml): the store paths neither cache
  serves, in `<dir>/unserved.txt`, and refused when a cache cannot answer or the push is over its limit.
- `train adopt-signatures`: device signatures adopted on the fetcher, the writers stopped for it
  and started again however it ends.
- `train journeys` (the gate's `journeys-live` step): the core journeys over a copy of the stores,
  against the checkout's `web/dist` and the fixture of its environment (`journeys.rs`, which the
  deploy runs against the bundle the units serve).
- `train context`: the context budget (`context.toml`, `scripts/context.sh`).
- `train merge-gate` (the flags of `scripts/merge-gate.sh`, which builds the tool from its own
  checkout and runs it): the merge gate's step table (`steps::table`), where each tracked path
  stands (`steps::places`: built, the web's alone, or in no program), which steps a run or a
  change runs, the units a unit step re-runs (`steps::units`), the passes it keeps
  (`steps::kept`), the files a set of steps declares it does not read (`--unread`) and the run of
  the steps, lanes and heavy turns (`steps::run`). The commands are shell functions in the script.
- `train deploy <rev> [--instance <file>] [--flake <file>] [--ref <branch>]` (`scripts/deploy.sh`,
  builds it with Nix): the one commit that moves the user repository's lock. Where a stop leaves it
  is `deploy::ending::Reached`.
- Exit 64 is a usage error, 3 a needed step that could not run. A table row that does not parse
  (`row::Row`) is an error naming its file and line.
- The `seams` feature reads the guards' `SUZATARY_TRAIN_GATE` and `SUZATARY_TRAIN_BIN`. The build
  that `scripts/train.sh` makes has no `seams`.

## Depends on

No member of the workspace; `thiserror`, `rustix` (a process group signalled and reaped)
and `signal-hook`. It runs `git`, `gh`, `nix`, `systemctl`, `curl`, its
scripts (the merge gate, the deploy's) and the deployed or new
`suzatary`, as subprocesses.

## How a gate run works

`verbs.rs` takes the lock, reads the data the night judges at and writes the one row;
`gate_run.rs` opens the worktree and runs the merge gate there; `report.rs` files the todo.
`supervisor::Supervisor` runs the child in its own process group, as the subreaper of all it starts,
and stops the group at a signal or past a bound. The journeys run through it too.

## Develop

`cargo test -p suzatary-tooling` runs the laws (`tests/laws.rs`) and the `compile_fail` doc tests of `admitted.rs`. The guards in
`app/cli/tests/guards/train.rs` run `scripts/train.sh nightly` against a stub gate.
