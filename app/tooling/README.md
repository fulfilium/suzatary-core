# suzatary-tooling

The merge train's typed program, the binary `train`. `scripts/train.sh` builds it from its own
checkout before every verb, and calls it for each verb that has moved out of shell: the verdict
table under `.git/train/gates`, publication to the public repository (the remote `core`), the gate
runs, and the lock.

## Use

- `train table read <commit> [--half tree|live] [--full]` prints one word: `ok`, `failed`,
  `unknown` or `finding`. With `--half`, the word is that half's `Reading` of the commit's tree.
  Without it, the word is the train's verdict, the half that weighs more in the `LandOrder`
  (ok < unknown < failed < finding). With `--full`, the rows of full gates alone count.
- `train table land <commit>` and `train table set-aside <half> <task> <words>` (at a terminal):
  `reading::Judged`.
- `train publish [--skip <sha>]... [--admit <path>]... [<rev>]`: core's master gains the public
  tree of each landed commit after the newest it publishes, through `<rev>` (origin's master),
  oldest first, one row each (`Source:`, `Skipped:`, `Admitted:` trailers). `--admit` is taken
  only when stdin is a terminal. Exits 0 when published or already published, 1 when refused or
  stopped by a leak or a held path.
- `train publishable <commit>` and `train push-gate <commit> <branch> <subject> <trailer>`: the
  one check before a gate branch, and the push after it; the pushed commit on stdout. Both exit 0
  publishable, 1 a leak, 3 the check could not run, 4 held (a new admission no row holds).
  Every push to core goes through one door, `outbound::publishable`: it checks the tree, and the
  commit message as a tree of one file, and only a commit of a checked tree and a checked message
  is pushed. A message the door refuses stops the push with status 1.
- `train published <rev>` prints the row of core's master whose `Source:` is `<rev>`, or nothing.
- `train gate [--full] [--remote github]`, `train bisect [--remote github]`, `train nightly` and
  `train check <pr>` run the merge gate's halves (`gating::Plan`, one for each) and report, as
  `scripts/train.sh` did: the rows go to the table, a red half stops the other (not on a nightly),
  and HUP, INT or TERM stop every half before anything waits, write no row, close the gate branch
  and exit 128 plus the signal. `nightly` waits for a running train's lock; `check` takes none and
  writes no row. Each gate half runs as a process group whose id the train prints. `gate` and
  `nightly` run no pre-check. A live `bisect` names the stores its probes run at.
- `train live [--dry] [--watch]` polls core's merge queue and judges the head that `poll::step`
  names with the train's live half (`gating::Plan::live`), under its lock (below, "How a poll
  works"). `--dry` prints and touches nothing; `--watch` polls every minute until a signal.
  `train live --ruleset [--timeout <minutes>]` prints the queue's ruleset for
  `scripts/core-settings.sh`, refusing a timeout below the live half plus one poll.
- `train admit <pr> <commit>`, at a terminal: the maintainer read `<pr>` at its head `<commit>`,
  which must be its head on GitHub now (below, "What the box runs").
- `train locked <verb> -- <command>...` runs `scripts/train.sh <verb>` under the lock, and passes
  a signal on to it; another train's lock refuses with exit 1, naming its holder.
- Every verb exits 64 on a usage error and 3 when a step it needs could not run. A line of the
  table that does not parse (`row::Line`) is an error that names its file and line.
- The `seams` feature reads the guards' `SUZATARY_TRAIN_GATE`, `SUZATARY_TRAIN_PUBLIC`,
  `SUZATARY_TRAIN_BIN`, `SUZATARY_TRAIN_GH`, `SUZATARY_TRAIN_POLL` and
  `SUZATARY_TRAIN_CACHE_TIMEOUT`. The train's own build has no `seams`: its leak guard's matcher is the
  deployed app (`Matcher::deployed`), and its driver the checkout's `scripts/public-tree.sh`.

## Depends on

No member of the workspace (law 9); `thiserror`, `rustix` (a process group signalled and reaped)
and `signal-hook` (signals as messages). It runs `git`, `gh`, `scripts/public-tree.sh`,
`scripts/publication-run.sh`, `scripts/app-bin.sh --deployed`, the deployed `suzatary leaks`, the
merge gate and `scripts/train.sh sync` and `nightly-report` as subprocesses.

## How a gate run works

`gating::step` is pure: a `Plan` (for each half a list of pieces, each perhaps waiting for the
other half's piece) is run by messages (a child's group gone, a poll's answer, a timer, a signal)
into effects. `supervisor::Supervisor` is the one runner: every child in a process group of its
own, the train its subreaper, and every event on one channel. `gate_run.rs` does the effects.

## How a poll works

`poll::step` is pure over the queue (`queue::Queue`, its units front first, a native stack one
unit) and the table's reading of each head. A green train is judged once, at its deepest head; on
a red, every head at or behind the least red unit gets `failure`, and those ahead are judged in
`bisect::Search`'s order. A status goes out only as a `Checked<Text>` to `Post::Status`. A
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

`cargo test -p suzatary-tooling` runs its laws (`tests/laws.rs`, `tests/publication.rs`,
`tests/gating.rs`), the poller's step (`src/poll/laws.rs`) and the `compile_fail` doc tests of `admitted.rs`. The guards in `app/cli/tests/guards/train.rs`
run `scripts/train.sh`, and so this tool, against stubs.
