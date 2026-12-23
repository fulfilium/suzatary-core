# suzatary-tooling

The repository's own tool, the binary `train`, which `scripts/train.sh` builds from its own
checkout before every verb: the merge gate's steps, the nightly gate and its verdict table under
`.git/train/gates`, the deploy, the release, the context budget, and the poller of GitHub's merge
queue, which is off.

## Use

- `train nightly` gates origin's master in the live half, full, in one worktree under `.git/train`,
  and runs every step whatever one finds. GitHub runs the tree half (`.github/workflows/gate.yml`,
  scheduled). HUP, INT or TERM stop the run before anything waits, write
  no row and exit 128 plus the signal. It waits for the lock of another run. A red night files one
  todo on the instance's `[upkeep]` chain, once per tree, naming the failing steps and their logs.
- `train live [--dry] [--watch]` polls core's merge queue and judges the head that `poll::step`
  names with the live half (`gating::Plan::live`), under its lock. `--dry` prints and touches
  nothing; `--watch` polls every minute until a signal.
- `train admit <pr> <commit>`, at a terminal: the maintainer read `<pr>` at its head `<commit>`,
  which must be its head on GitHub now.
- `train core-settings [--dry] [--queue shadow|off [--timeout <minutes>]] [<owner>/<repo>]`, at a
  terminal: core's Actions, workflows, rulesets and cache token, and its merge queue. `--dry` sends
  the reads and prints each write; a queue timeout below the live half plus one poll is refused.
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
- The `seams` feature reads the guards' `SUZATARY_TRAIN_GATE`, `SUZATARY_TRAIN_PUBLIC`,
  `SUZATARY_TRAIN_BIN`, `SUZATARY_TRAIN_GH` and `SUZATARY_TRAIN_POLL`. The build that
  `scripts/train.sh` makes has no `seams`: its leak guard's matcher is the deployed app
  (`Matcher::deployed`), and its driver the checkout's `scripts/public-tree.sh`.

## Depends on

No member of the workspace; `thiserror`, `rustix` (a process group signalled and reaped)
and `signal-hook`. It runs `git`, `gh`, `nix`, `systemctl`, `curl`, its
scripts (`scripts/public-tree.sh`, the merge gate, the deploy's) and the deployed or new
`suzatary`, as subprocesses.

## How a gate run works

`gating::step` is pure: a `Plan` (a tree step list and a live step list, run one after the other
in the one worktree) is run by messages (a child's group gone, a timer, a signal) into effects.
`supervisor::Supervisor` runs every child in its own process group and is the subreaper of them
all, with every event on one channel. `gate_run.rs` does the effects.

## How a poll works

No repository setting turns the queue on today, so nothing runs this. `train core-settings --queue
shadow` turns it on.

`poll::step` is pure over the queue (`queue::Queue`, its units front first, a native stack one unit)
and the table's reading of each head. A green group is judged once, at its deepest head; on a red,
the least red unit and all behind it get `failure`, and those ahead are judged in `bisect::Search`'s
order. A status goes out only as a `Checked` text, from `outbound::publishable`. A verdict stands
for its head, one commit, whatever the stores were (`Judged::head`): their digest decides only
whether a row of another head of the tree may be reused, so no head is judged twice while it stands.

**What the box runs.** Anything with write access to core can queue a pull request, and core has one
login: the maintainer, `gh` on the box and every coding session act as it, so no fact GitHub keeps
of an entry says who did it, and no review can approve one's own pull request: a session working
from a poisoned brief could queue a change nobody read. The box's own fact closes this:
`train admit <pr> <commit>` runs only at a terminal on the box (`Terminal`) and records the pull
request's head on GitHub now (`entries::Entries`). A session has no shell there, and a later push is
another head. A unit and all behind it run only with admitted heads, and before a head runs, every
merge on its first-parent chain above core's master must merge an admitted head, read from git.

## Develop

`cargo test -p suzatary-tooling` runs the laws (`tests/laws.rs`, `tests/gating.rs`,
`src/poll/laws.rs`) and the `compile_fail` doc tests of `admitted.rs`. The guards in
`app/cli/tests/guards/train.rs` run `scripts/train.sh nightly` against a stub gate.
