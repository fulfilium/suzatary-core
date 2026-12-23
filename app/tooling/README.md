# suzatary-tooling

The merge train's typed program, the binary `train`, which `scripts/train.sh` builds from its own
checkout before every verb: the verdict table under `.git/train/gates`, the nightly
gate, the release, the deploy, the merge gate's steps and the lock.

## Use

- `train nightly` gates origin's master in the live half, full, in one worktree under `.git/train`,
  and runs every step whatever one finds. GitHub runs the tree half (`.github/workflows/gate.yml`,
  scheduled). HUP, INT or TERM stop the run before anything waits, write
  no row and exit 128 plus the signal. It waits for a running train's lock. A red night files one
  todo on the instance's `[upkeep]` chain, once per tree, naming the failing steps and their logs.
- `train core-settings [--dry] [<owner>/<repo>]`, at a terminal: core's Actions, workflows, rulesets
  and cache token. `--dry` sends the reads and prints each write.
- `train cache-unserved closure|list <in> <dir>` (publication.yml): the store paths neither cache
  serves, in `<dir>/unserved.txt`, and refused when a cache cannot answer or the push is over its limit.
- `train adopt-signatures`: device signatures adopted on the fetcher, the writers stopped for it
  and started again however it ends.
- `train context`: the context budget (`context.toml`, `scripts/context.sh`).
- `train merge-gate` (the flags of `scripts/merge-gate.sh`, which builds the tool from its own
  checkout and runs it): the merge gate's step table (`steps::table`), which steps a run or a
  change runs, the units a unit step re-runs (`steps::units`), the passes it keeps
  (`steps::kept`) and the run of the steps, lanes and heavy turns (`steps::run`). The commands
  are shell functions in the script.
- `train deploy <rev> [--instance <file>] [--flake <file>] [--ref <branch>]` (`scripts/deploy.sh`,
  builds it with Nix): the one commit that moves the user repository's lock. Where a stop leaves it
  is `deploy::ending::Reached`.
- Exit 64 is a usage error, 3 a needed step that could not run. A table line that does not parse
  (`row::Line`) is an error naming its file and line.
- The `seams` feature reads the guards' `SUZATARY_TRAIN_GATE` and `SUZATARY_TRAIN_BIN`. The train's
  own build has no `seams`.

## Depends on

No member of the workspace (law 9); `thiserror`, `rustix` (a process group signalled and reaped)
and `signal-hook`. It runs `git`, `gh`, `nix`, `systemctl`, `curl`, its
scripts (the merge gate, the deploy's) and the deployed or new
`suzatary`, as subprocesses.

## How a gate run works

`gating::step` is pure: a `Plan` (a tree step list and a live step list, run one after the other
in the one worktree) is run by messages (a child's group gone, a timer, a signal) into effects.
`supervisor::Supervisor` runs every child in its own process group, the train its subreaper, with
every event on one channel. `gate_run.rs` does the effects.

## Develop

`cargo test -p suzatary-tooling` runs the laws (`tests/laws.rs`, `tests/gating.rs`) and the `compile_fail` doc tests of `admitted.rs`. The guards in
`app/cli/tests/guards/train.rs` run `scripts/train.sh nightly` against a stub gate.
