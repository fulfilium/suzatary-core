# The operator's notes: GitHub's settings, the caches, a deploy and a restore

This file is for the person who runs `scripts/train.sh` on the box. The root
[`OPERATOR.md`](../OPERATOR.md) is a different manual: the triage agent reads it.

## What runs where

GitHub's runners run the merge gate's tree half (`scripts/merge-gate.sh --no-live`)
for each pull request to `master`, and full every night
(`.github/workflows/gate.yml`). Its matrix holds the jobs, and its `pr-` lanes hold
the steps that need no cache of their own. `app/cli/tests/guards/gate_lanes.rs`
fails when the jobs and the lanes do not hold every step between them. Every job
runs on `ubuntu-24.04-arm`: the box is aarch64, and no step needs x86_64. To read
the nightly results, run `gh run list --workflow gate.yml --event schedule`.

A draft runs only the lanes `checks`, `guards` and `test`, and no build. Marking it ready
starts the whole gate on the same head. No check is required on `master`: GitHub refuses
to merge a draft, and the maintainer merges a ready pull request only when the whole gate
is green.

The box runs the live half, which reads the owner's stores. `scripts/deploy.sh`
runs it before it pins a revision. `scripts/train.sh nightly` runs it on `master`
every night, in the background class, and files a todo on the upkeep chain when it
is red.

GitHub's runners also build what a deploy needs. Each push to `master` runs
`.github/workflows/publication.yml`, which builds the outputs of
`scripts/app-builds.sh` for aarch64-linux and pushes them to the `bmabsout` Cachix.
The box downloads them from there.

## The settings, once

Run `scripts/train.sh core-settings` at a terminal, with `gh` logged in as an
administrator of the repository. The command reads three secrets from secretspec,
and `secretspec.toml` says how to make each one:

- `CACHIX_AUTH_TOKEN`, the push token of the `bmabsout` cache, scoped to that cache;
- `PUBLIC_ANDROID_KEYSTORE_B64` and `PUBLIC_ANDROID_KEYSTORE_PASSWORD`, the signing
  key of the public Android app and its password.

It stops at the first one that is missing and names it. `--dry` prints each change
and makes none.
The command sets:

- **Actions on**, allowing GitHub's own actions,
  `cachix/install-nix-action` and `nix-community/cache-nix-action`'s
  `restore` and `save` alone. Every workflow pins each by its commit.
- **The workflows of `CORE_WORKFLOWS` on, every other workflow off**
  (`app/tooling/src/core_settings.rs`).
- **A run's token reads only** (`default_workflow_permissions=read`) and
  cannot approve a pull request.
- **An outside contributor's run waits for the maintainer's approval**
  (`all_external_contributors`), because `gate.yml` runs on each pull request.
- **The ruleset `master-updates-admin-only`**: only a repository administrator
  may move `master`. A run's token is never an administrator, even when its
  workflow asks for `contents: write`.
- **Two environments, which only a run on `master` may enter**: `cachix`, with
  the secret `CACHIX_AUTH_TOKEN` that `publication.yml` alone names, and `android`,
  with `ANDROID_KEYSTORE_B64` and `ANDROID_KEYSTORE_PASSWORD`, which `android.yml`
  alone names. The command gives each secret to `gh secret set` on its stdin, so it
  is never in an argument or printed. It deletes a repository-wide copy of each.

A second ruleset keeps `master` fast-forward only and undeletable; no script sets
it.

The update rule matters because `default_workflow_permissions=read` is only a
default. A workflow file on a pushed branch runs on that push, and it may ask for
`contents: write`. Without the rule, it could move `master` to a commit of its own,
and the next publication run would run that commit's code.

The credential that merges or pushes a change under `.github/workflows/` needs a
fine-grained token's Workflows permission, read and write.

## The public Android app

When the app changed, start "Public Android app" (`android.yml`) on `master` with the
newest release tag. It builds the app of that tag, signs it and makes the tag's
GitHub release with it. The header of the workflow says who can reach the key. A tag
that has a release already is refused, so a new app needs a new release.

## Who can reach the Cachix token

`publication.yml` has two jobs, so the code that reads a tree and the token
are never in one job:

- **`build`** enters no environment and holds no secret. Its token reads
  this public repository and nothing else. It checks out master at `.` and
  the commit to build apart, at `./tree`. It evaluates and builds the tree, and
  measures what a push would add. Then it exports the unserved paths
  (`nix-store --export`) and the list of served references as an artifact.
- **`push`** enters the environment `cachix`, so GitHub hands it the token
  when the job starts. It runs on a fresh runner with master's checkout
  alone. It builds master's `cachix` and the train's tool before it reads the
  artifact. It fetches the served references from the two caches, with their
  signatures checked, and then imports the export. It measures the paths again
  (each in the store, none served, at most 1 GB together) and pushes that list.

So a build that the tree compromises can choose what one push contains, at
most 1 GB in the paths its list names. It never holds the token.

Only master's copy of the workflow runs these jobs. The environment admits
`master` alone, and both jobs refuse any other ref and any run that the owner
(`github.triggering_actor`, `bmabsout`) did not start. A run starts from a push to
`master`, which a merge makes, or from the owner's dispatch on `master` with a
`commit` input. No job of `gate.yml` holds a secret, and it reads the `bmabsout`
cache as a plain substituter.

The only code from the tree that runs is in the `build` job:

- Nix's pure evaluation of its flake, with `accept-flake-config = false` and
  `--no-update-lock-file`, so it locks no input from the runner's disk;
- its builds, which run in Nix's sandbox as build users that the daemon
  ends after each build.

## What reaches the cache

The check before a merge keeps private words out: the gate's `public-tree` step on
GitHub, and `scripts/pr-scan.sh` with the owner's lists on the box. Beyond that:

- No script or Nix file on the box pushes to the Cachix. `publication.yml` is this
  repository's one writer.
- Every build is pure (no `--impure`, no environment read), so no build
  reads the deployment.
- A run on `master` reads only the Actions caches saved on `master`. So a
  lane of `gate.yml`, which runs a pull request's code outside Nix's sandbox,
  cannot plant a store entry that the `build` job restores. `gate-store.yml` writes
  those caches, and so could any job of a run on `master`. Planting an entry there
  takes an escape from Nix in the `build` job, which holds no token. That risk is
  accepted.

`app/cli/tests/guards/publication.rs` holds the jobs to these rules.

## The two caches and their budgets

- **The `bmabsout` Cachix** holds 5 GB on Cachix's free plan and evicts the
  least recently used past it; the Prodrome's CI pushes to it too. The step
  "Measure what the push adds" prints the size of what no cache serves yet. It
  fails, and the run pushes nothing, when one commit would add more than 1 GB. A
  deploy of that commit then refuses.
- **The Actions cache** holds 10 GB and evicts past it. On each push to `master`,
  `gate-store.yml` builds what no binary cache serves (the dependency builds and
  Prosopon's typeset module) and the cargo lanes' `app/target`, saves them, and
  deletes each older entry; a cargo build that is not green is neither saved nor
  purged. A run on a branch reads only the caches of that branch
  and of `master`, so the entries are saved on `master`. A gate job restores the
  newest one and saves none; a miss makes the job slower, never red. The job's last
  step fails when the store's entry is over 5 GB, so that two of them fit while a
  new one is saved. Deleting an entry needs `actions: write`, which `gate-store.yml`
  alone holds.

## A deploy downloads its builds

`scripts/deploy.sh <rev>` compiles none of the app. When a cache or the store
already holds the builds, it does not wait. Otherwise it waits for the publication
run of the commit it pins, and says which way it went:

- the run succeeded: the deploy downloads every output;
- the run failed, was still going after `SUZATARY_DEPLOY_CACHE_TIMEOUT` seconds
  (3600), never appeared within `SUZATARY_DEPLOY_CACHE_APPEAR` seconds (120), or
  GitHub could not be asked: the deploy refuses and moves nothing.

For a commit that is not on `master` (`--ref <branch>`), first run
`gh workflow run publication.yml --ref master -f commit=<sha>`; the deploy waits
for that run.

The first fetch that misses leaves a miss in the host's nix-daemon, which keeps it for
`narinfo-cache-negative-ttl` (Nix's default is 3600 s). A deploy runs as an untrusted user,
and the daemon honours that option only from a trusted one, so no option on the
fetch clears the miss. After a run succeeded the deploy therefore fetches again
every `SUZATARY_DEPLOY_FETCH_RETRY` seconds (20), for at most
`SUZATARY_DEPLOY_FETCH_BOUND` seconds (300), and refuses past that, naming the
host's TTL. Set `nix.settings.narinfo-cache-negative-ttl = 60;` on the host, so that
the miss ends well inside the bound.

With the builds fetched, the deploy runs the new `verify`, then asks it to load the plugins the
instance pins, then runs the live half. `scripts/train.sh release` asks the same plugin question of
the head it is about to cut, from the cache alone.

## The daily level of a situation

`suzatary measure` runs once a day. For each situation that `[[measures]]` in the
instance file names, it reads the source and writes the level as the actor
`measure`. The situation's reason must hold a line
`anchors <reading> = 0.1, <reading> = 0.9`. When the line is missing or the source
gives no reading, the command writes no level and says why.

## After a restore, a pull or a merge of the data tree

A store reads what changed in its `objects/` by a door it does not own (the vault's restore, a
`git pull` or merge of the data repository, a copy of files) only once a hold of its lock lists
them. After any of them, run

```
scripts/app-bin.sh --deployed prodrome record
```

which records every store's heads under its lock and ends non-zero naming any store it could
not record. `scripts/app-bin.sh --deployed verify` is the evidence: it names a store whose record
of heads is older than its objects. `scripts/bootstrap-box.sh` restores before the app is
deployed, so it prints this step and does not run it. `scripts/roadmap-push.sh` runs the verb
itself after it joins origin's commits into a public store's clone.

The lines' store DEPENDS on this step: it is opened as written by this application alone, so
its writes, not only its reads, trust the mark of its last hold. What the box guarantees where
the step is skipped: the lines' heads are recorded at the latest by the first data push after
the box's next write (a push with nothing to commit verifies nothing). In detail:

- Before each of its holds, the box looks at when `secretary-lines/objects/` last gained or lost
  a file, at the mark of the store's last hold, and at the data tree's `HEAD`, branch and index.
  A git command (a pull, merge, checkout, reset, rebase or stash) or a file that entered or left
  `objects/` since the box's last hold, by a door (a copy, an unpack, `git clean`) or by another
  process's write, makes the box record the heads before that hold decides. A mark that moved
  with no file, a record by another process, records nothing. Until its next write the server's
  pages show the lines as they were.
- The look rests on the directory's time for every door but a git command. It cannot see a door
  that lands during one of the box's own holds, nor, on a file system whose clock is coarse (Linux
  before 6.13, or a file system other than ext4, xfs, btrfs and tmpfs), one in the same tick as
  the box's last write. For such a door, the server rests its next lines on the heads it last
  read. `verify` then finds the lines' heads stale, and the data push records the stores opened
  as alone (`prodrome record --opened alone`), verifies again, and commits. A dry run
  (`train data-push dry`) records nothing: it says that a push would record, and fails.
- What such a missed door costs: an added line is never lost; the conversation forks into two
  heads, which the next line after the record joins. A removed line (a `git clean` of a line not
  yet pushed) is lost however the store is opened. Where the look missed the removal, the lines
  the server rested on it before the push's record are cut off from the history: the push's
  second `verify` names the chain broken at the removed line, and the push commits nothing until
  a person moves those unpushed lines out of `objects/` and runs `prodrome record`. The removed
  line cannot be brought back, since git never held it.

A write to a live store by a binary of another pin (a build from a checkout with
`scripts/app-bin.sh` and no `--deployed`, or a deployed app from before the Prodrome at
`85e5083`) is seen by no reader that had read the store, and `prodrome record` does not cure it:
such a binary writes a true record of heads, which the app's memo then keys a stale reading on
until the store's next append. Restart the server (`systemctl --user restart suzatary-web`). A
live store is written only by a binary at the deployed pin of the store library.

A deploy pauses every timer and the mail watcher while it moves the app, and starts them again
before it pushes, however it ends. It prints each one's state and ends non-zero naming any that
is not running; a kill it cannot catch leaves them stopped, and its "paused" line names the
`systemctl --user start` that starts them.

## A deploy restarts every unit that runs the app

The units that run the app for longer than one job are the ones part of
`suzatary-app.target`, declared by `longRunning` in `nix/units.nix`,
and once the roots run links the new app a deploy try-restarts each of
them that is running and checks that it runs the new app (today the web and
the IMAP watcher).

## The triage says its verbs were not offered

The line means `suzatary ran` exited 15: the CLI's `init` event listed no `mcp__suzatary__` tool,
a failure of the tooling and not of the model (that is exit 11, "called none"), and the mail
waits for the next pass. The CLI waits 5 seconds for the server `.claude/mcp-suzatary.json`
marks `alwaysLoad`; look at `mcp_servers` and `mcp_server_errors` in the first line of
`~/.local/state/suzatary/triage-session.jsonl`, and time the resolved binary's `mcp` start.

A third way it can look: the verbs are offered and called, and each one that reads mail fails
with `notmuch could not be run: … (no such program here: the deploy did not bring it)`. The
server's mail programs come from the package's `libexec/suzatary/bin`, which the pass puts first
on the CLI's PATH; check that directory under the store path `scripts/app-bin.sh` prints.
