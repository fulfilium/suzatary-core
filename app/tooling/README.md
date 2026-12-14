# suzatary-tooling

The merge train's typed program, the binary `train`. `scripts/train.sh` builds it from its own
checkout before every verb and calls it: the verdict table under `.git/train/gates`, the nightly
gate, the poller of core's merge queue, the lock, and the one door a status leaves by.

## Use

- `train nightly` gates origin's master in the live half, full, in one worktree under `.git/train`,
  and runs every step whatever one finds. The tree half runs on GitHub (`.github/workflows/gate.yml`,
  on a schedule). HUP, INT or TERM stop the run before anything waits, write
  no row and exit 128 plus the signal. It waits for a running train's lock. A red night files one
  todo on the instance's `[upkeep]` chain, once per tree, naming the failing steps and their logs.
- `train live [--dry] [--watch]` polls core's merge queue and judges the head that `poll::step`
  names with the train's live half (`gating::Plan::live`), under its lock (below, "How a poll
  works"). `--dry` prints and touches nothing; `--watch` polls every minute until a signal.
- `train admit <pr> <commit>`, at a terminal: the maintainer read `<pr>` at its head `<commit>`,
  which must be its head on GitHub now (below, "What the box runs").
- `train core-settings [--dry] [--queue shadow|off [--timeout <minutes>]] [<owner>/<repo>]`, at a
  terminal: core's Actions, workflows, rulesets and cache token, and its merge queue. `--dry` sends
  the reads and prints each write; a queue timeout below the live half plus one poll is refused.
- `train cache-unserved closure|list <in> <dir>` (publication.yml): the store paths neither cache
  serves, in `<dir>/unserved.txt`, and refused when a cache cannot answer or the push is over its limit.
- `train adopt-signatures`: device signatures adopted on the fetcher, the writers stopped for it
  and started again however it ends.
- `train context` prints the context budget (`context.toml`, `scripts/context.sh`).
- `train merge-gate` (the flags of `scripts/merge-gate.sh`, which builds the tool from its own
  checkout and runs it): the merge gate's step table (`steps::table`), which steps a run or a
  change runs, the units a unit step re-runs (`steps::units`), the passes it keeps
  (`steps::kept`) and the run of the steps, lanes and heavy turns (`steps::run`). The steps'
  commands stay shell functions in the script.
- `train deploy <rev> [--instance <file>] [--flake <file>] [--ref <branch>]` (`scripts/deploy.sh`,
  which builds the tool with Nix): the one commit that moves the user repository's lock. Where a
  stop leaves it is `deploy::ending::Reached`.
- Every verb exits 64 on a usage error and 3 when a step it needs could not run. A line of the
  table that does not parse (`row::Line`) is an error that names its file and line.
- The `seams` feature reads the guards' `SUZATARY_TRAIN_GATE`, `SUZATARY_TRAIN_PUBLIC`,
  `SUZATARY_TRAIN_BIN`, `SUZATARY_TRAIN_GH` and `SUZATARY_TRAIN_POLL`. The train's own build has
  no `seams`: its leak guard's matcher is the deployed app (`Matcher::deployed`), and its driver
  the checkout's `scripts/public-tree.sh`.

## Depends on

No member of the workspace (law 9); `thiserror`, `rustix` (a process group signalled and reaped)
and `signal-hook` (signals as messages). It runs `git`, `gh`, `nix`, `systemctl`, `curl`, the
scripts it drives (`scripts/public-tree.sh`, the merge gate, the deploy's), and the deployed or the
new `suzatary`, as subprocesses.

## How a gate run works

`gating::step` is pure: a `Plan` (a tree step list and a live step list, run one after the other
in the one worktree) is run by messages (a child's group gone, a timer, a signal) into effects.
`supervisor::Supervisor` is the one runner: every child in a process group of its own, the train
its subreaper, and every event on one channel. `gate_run.rs` does the effects.

## How a poll works

`poll::step` is pure over the queue (`queue::Queue`, its units front first, a native stack one
unit) and the table's reading of each head. A green train is judged once, at its deepest head; on
a red, every head at or behind the least red unit gets `failure`, and those ahead are judged in
`bisect::Search`'s order. A status goes out only as a `Checked` text, from `outbound::publishable`. A
verdict on a head stands for that head, one commit, whatever the stores were (`Judged::head`):
the stores' digest decides only whether a row of another head of the tree may be reused. So no
head is judged twice while it stands, however often the stores move.

**What the box runs.** Anything with write access to core can queue a pull request, and core has
one login, which the maintainer, `gh` on the box and every coding session act as. So every fact
GitHub keeps of an entry (who wrote, queued or approved it) names that login, and no review can
be given, since GitHub refuses an approval of one's own pull request: a session working from a
poisoned brief could queue a change nobody read. The fact that closes this is the box's own:
`train admit <pr> <commit>` runs only at a terminal on the box (`Terminal`) and records a head
that is the pull request's head on GitHub now (`entries::Entries`). A session has no shell on the
box, and a later push is another head. No unit runs, nor anything behind it, unless its heads are
admitted, and before a head runs, every merge on its first-parent chain above core's master must
merge an admitted head, read from git rather than from the answer.

## Develop

`cargo test -p suzatary-tooling` runs its laws (`tests/laws.rs`, `tests/gating.rs`), the poller's
step (`src/poll/laws.rs`) and the `compile_fail` doc tests of `admitted.rs`. The guards in
`app/cli/tests/guards/train.rs` run `scripts/train.sh nightly`, and so this tool, against a stub
gate.
