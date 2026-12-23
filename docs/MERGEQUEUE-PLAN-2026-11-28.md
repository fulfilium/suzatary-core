# The merge queue plan (2026-11-28)

The question: should GitHub's merge queue and native stacked pull requests, on the public
repository `fulfilium/suzatary-core`, be this project's train? This note measures what the private
repository holds, what the door between it and the public repository has caught, and what a train
costs. It then compares three designs and recommends one. It writes no code. It advances the
roadmap task `gatespeed`.

The short answer: yes, by design C. The private code repository holds three files that the public
tree does not. So the projection, most of the publication machinery and the admission at a
terminal guard a difference of three files. Develop in the public repository. Let its merge queue
run the tree half. Let the box post the live half as a required commit status that it polls for.
Move the three files to the private data repository. Design B is dominated. Design A is worth
building only if C's cut-over must wait.

## 1. What the private repository holds that the public tree does not

Measured at `743f187` (release 2.1.288). I ran `scripts/public-tree.sh <out> HEAD` and compared
`git ls-files` with the files written out.

| | files | bytes |
|---|---:|---:|
| the private tree (`git ls-files`) | 2,731 | 19.9 MB on disk |
| the public tree | 2,728 | 18.7 MB |
| in the private tree alone | 3 | 132,110 |
| in the public tree alone | 0 | 0 |
| in both, with other bytes | 1 (`CHANGELOG.md`) | 1,102,494 private, 2,641 public |

The difference, by class:

| class | path | bytes | what it is for |
|---|---|---:|---|
| private history | the CLAUDE history file in `docs/` | 120,902 | the assistant's verbatim history, which CLAUDE.md tells a session to search before it assumes something was never tried |
| live pins | `app/cli/tests/live.rs` | 10,753 | SPEC §9 against this deployment's own chain: stored format, DAG, prices in [0, 1] |
| projection rules | `.gitattributes` | 455 | the `export-ignore` list that defines the projection itself |
| the changelog | `CHANGELOG.md` | 1,102,494 | the whole release history. The public tree gets a stub from `scripts/public-changelog.md` that names the version and its date |

`.gitattributes` also names `docs/reports/**` and `changelog.d/**`. Neither holds a file at this
commit. The reports directory was emptied on 2026-11-06. Fragments exist only between a pull
request and its release cut. So in practice the projection is "remove three files and replace
the changelog". Nothing else in the public tree differs from the private one.

Does anything in the public tree fail or skip without the private repository? The tree half
already runs from the public tree on core's runners (`gate.yml`), so every green remote gate
answers no for that half. Four things depend on the difference:

- `app/cli/Cargo.toml` declares the test target `live` at `tests/live.rs`, and the public tree
  does not hold that file. `test = false` keeps it out of `cargo test`, and `cargo metadata`
  passes in the public tree (I checked). `scripts/merge-gate.sh:423` and `quick.yml:93` run the
  target only `[ -f app/cli/tests/live.rs ]`. This is a declaration of a file that is not there.
- The leak guard's term, name and words rules skip without an instance file, and fail under
  `--strict`. This is by design: the lists exist only on the box.
- About 30 of the `live-guards` steps read "beyond the public tree" only because the private tree
  is not the public one. Examples are the changelog guards over the real `CHANGELOG.md`, the
  `public_tree_*` guards and `merge_gate_public_tree_skips_only_the_private_history`. With one
  tree, most of them are tree-half steps. The ones that read the term lists stay live.
- `public-tree` (a tree step) projects the public tree of the public tree, which is the guard
  `leak::public_tree_is_a_fixpoint_of_itself`.

## 2. What the door has caught

The door is the leak guard (`scripts/public-tree.sh --check`, matcher `suzatary_held::leak`) plus
admission (`scripts/public-admitted.sha256`, a line that `train.sh publish --admit` writes only
at a terminal).

**What the guard matches, by kind** (from `app/held/src/leak.rs` and the script's header). No
term is printed here.

| kind | layer | needs the box's lists? |
|---|---|---|
| a term of the two private term lists (people, places, organisations) | `Term` | yes |
| this deployment's box, tailnet or Unix user, and the instance's words | `Name` | yes |
| a path of the private history | `Link` | no (it reads `.gitattributes`) |
| a home path other than the cast's | `Home` | no |
| a `.ts.net` name that is no placeholder | `Tailnet` | no |
| an email outside the reserved example domains | `Address` | no |
| a tailnet node's address outside the documentation range | `Node` | no |
| a telephone number that is not fictional | `Phone` | no |
| a file it cannot read as words: binary, base64 or hex, escaped, an SVG | `Opaque` (4 kinds) | no; admitted by digest |
| a secret: gitleaks's default rules plus 1 rule of `scripts/secret-rules.toml` | gitleaks | no; admitted by fingerprint in `.gitleaksignore` (4 lines) |
| a symbolic link, a path with a control character, a front page's dead link | structure | no |

Of these 11 rows, 2 need the deployment's lists. The other 9 are functions of the tree and could
run on any runner.

**Admissions.** The full history (10,226 commits, after `git fetch --unshallow`) has 7 landings
that touched the manifest: four in October and three in November. There are 32 distinct digests
over its life and 23 lines today. Two of the seven landings were crate splits (#546, #630) that
moved admitted bytes, which `moved.rs` now accepts without a second word. By kind, the admitted
files are fonts (4 `woff2`), images (6 `png`, 1 `svg`), test keys and certificates (`pem`, `der`),
test fixtures that look encoded (`json`, `jsonl`, sealed attachment and key files), and 1 `ts`.
Every one is a test fixture or a static asset that the code ships. None holds the owner's data.

**Catches visible in git.** Three commit messages say the guard refused a file. Twice it found a
time zone's name in a test (kind `Term`), and once it found an encoded file (kind `Opaque`). The
box's train logs (`.git/train/logs/`) hold the full record of red `public-check` and `public-tree`
rows. This session cannot read them, and the pull request asks the reviewer for the count by
layer. What git shows: the catches were public words that happen to be in a list, and fixtures
that look encoded. None was a secret or a deployment's name.

## 3. What a train costs today

**Cadence.** From master's first-parent chain since 2026-11-01, measured from git:

- 240 trains landed (each one `release:` commit) and carried 341 pull requests, 1.42 per train.
  174 trains (73 %) carried one pull request, 42 carried two, 17 carried three, 3 carried four and
  4 carried five.
- The time between consecutive release cuts, which is an upper bound on one train plus the idle
  time before the next build: p10 29 min, p25 51 min, median 106 min, p90 319 min. 26 gaps were
  under 30 minutes. So a warm train that changes little takes about half an hour, cut to cut.

**By part.** The parts, from the code and the changelog:

| part | where | measured | source |
|---|---|---|---|
| build: fetch, merge, `Completes:` placed, release cut | box | a few minutes; no figure in the tree | `train.sh build` |
| `box_before` (fmt, changelog), then the gate-branch push | box | no figure in the tree | `gate_run.rs` |
| the tree half: 14 jobs on core's runners | GitHub | not readable from this session | `gate.yml` |
| the live half | box | 30 to 45 minutes (2.1.66, 2026-11-03) | CHANGELOG 2.1.66 |
| e2e, four shards | GitHub | 253 to 275 s each, against about 600 s in one | decision `gatekeptpasses` |
| land: push master and tag, publish (`--check --strict`, push to core), record on the roadmap (`nix flake lock` in the roadmap) | box | no figure in the tree | `train.sh land` |

This session may not read `fulfilium/suzatary-core`, so the runs' job durations (`gh run list
--branch 'gate/*'`, `gh run view --json jobs`) and the gate's own timing lines from the box's logs
are asked for in a pull request comment. The rest of this note writes the time of one gate as
**G = max(T, L)**, with T the tree half and L the live half, and plans with **G ≈ 40 min, build
b ≈ 5 min, land and publish p ≈ 8 min**. Those figures come from the ranges above. Replace them
when the reviewer pastes the runs.

**What a second candidate in parallel would save.** One remote gate is 14 jobs (4 tree lanes, 3
builds, 1 web, 4 e2e, 1 nix, 1 timed). A free plan's runners take 20 jobs at once
(docs.github.com/en/actions/reference/limits, read 2026-11-28). So a second candidate's run gets
6 jobs until the first one's jobs end. The live half is the box's, and it does not get faster when
two runs share the box. A second candidate saves time only when a train of two or more pull
requests is red: then it replaces one or more `bisect` rounds of G each. That is at most 27 % of
trains (the ones with more than one pull request), times their red rate. Even at a red rate of
30 %, that is about 8 % of G per train on average. A parallel candidate does not speed up a green
train.

## 4. GitHub's facts

All read on 2026-11-28.

1. **Who may use a merge queue.** "Pull request merge queues are available in any public
   repository owned by an organization, or in private repositories owned by organizations using
   GitHub Enterprise Cloud."
   (docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue)
   Core is public and belongs to an organisation, so it may. The private repository belongs to a
   user, so it may not. This is the rationale of the decision `train` (2026-10-03), and it still
   holds.
2. **`merge_group` and its refs.** The Actions event has one activity type, `checks_requested`.
   The webhook also has `destroyed`, sent when a pull request leaves the queue: "any group
   containing that pull request is also destroyed." The queue pushes temporary branches with the
   prefix `gh-readonly-queue/{base_branch}`. A group's commit is "the latest version of the
   `base_branch` as well as changes from pull requests ahead of it in the queue".
   (docs.github.com/en/actions/writing-workflows/choosing-when-your-workflow-runs/events-that-trigger-workflows#merge_group;
   docs.github.com/en/webhooks/webhook-events-and-payloads#merge_group; the managing page above)
3. **Concurrency, batches and ejection.** Build concurrency is 1 to 100 groups at once. A group
   holds 1 to 100 pull requests, with a wait time before the queue merges fewer than the minimum.
   "Only merge non-failing pull requests" set to No lets a pull request that failed be merged
   "as long as the last pull request in the group has passed". A status check timeout says how
   long the queue waits before it takes checks as failed. A failing entry "will be removed from
   the queue", and the queue then "recreates the temporary branch" of the entries behind it
   without the failing one. A jump to the top of the queue "will cause a full rebuild of all
   in-progress pull requests". (the managing page)
4. **A status from an outside machine.** Required status checks "can be checks or statuses",
   and "you can use the commit status API to allow external services to mark commits". "Any
   person or integration with write permissions to a repository can set the state of any status
   check in the repository". A ruleset can name an app as the expected source of a check.
   (docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets;
   docs.github.com/en/rest/commits/statuses) So a box that only polls can post the live half on
   a group's head commit with `POST /repos/{owner}/{repo}/statuses/{sha}`. The docs do not say,
   in as many words, that a REST status on a `gh-readonly-queue/*` head satisfies the queue. The
   experiment in section 9 proves this.
5. **Who may bypass.** A ruleset's bypass list holds roles, teams or apps. A pull request can be
   merged "without waiting for requirements to be met (bypass branch protections), if allowed by
   branch protection settings". "Restrict updates" lets only those with bypass push to the
   branch. (the rulesets page; docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/merging-a-pull-request-with-a-merge-queue)
6. **Native stacked pull requests.** They exist and "require no setup or enablement". "Stacked
   pull requests require all branches to be in the same repository", so a stack cannot cross a
   fork. Each pull request is judged against the stack's base. "When the bottom pull request is
   merged, a rebase happens automatically." A stack "can lose its linear history when changes
   are pushed to a lower branch or when the trunk moves ahead", and then it needs `gh stack
   rebase` or the **Rebase stack** button before it can merge. A trunk moved by a push from
   outside the merge button is that case. "Stacks fully support merge queues. All pull requests
   in the stack are added to the queue in the correct order. If a pull request is removed or
   ejected from the queue, all pull requests above it in the stack are also removed." A group may
   grow by up to 50 % to keep a stack together, and a stack lands "as a single atomic operation".
   Only the bottom pull request can be merged by bypass.
   (docs.github.com/en/pull-requests/reference/stacked-pull-requests;
   docs.github.com/en/pull-requests/tutorials/roll-out-stacked-prs)
7. **Temporary private forks** (for a security advisory). "Integrations, including CI, cannot
   access temporary private forks", and "status checks do not run on pull requests in temporary
   private forks". Someone with admin rights on the advisory merges all of its pull requests at
   once, and "GitHub won't enforce any of the protection rules".
   (docs.github.com/en/code-security/security-advisories/working-with-repository-security-advisories/collaborating-in-a-temporary-private-fork-to-resolve-a-repository-security-vulnerability)
8. **Push protection.** User push protection "is enabled by default" and "stops you from pushing
   secrets to public repositories on GitHub". Repository push protection must be turned on.
   (docs.github.com/en/code-security/secret-scanning/introduction/about-push-protection)
9. **Actions caches.** A branch's run reads its own branch's caches, then the default branch's,
   and never another branch's. (docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching)

## 5. What a train means, first

Before the designs: a train is a function. Its inputs are master M, an ordered list of reviewed
pull requests P₁…Pₙ, and the digest D of the owner's stores. Its output is the new master
M ⊕ P₁ ⊕ … ⊕ Pₖ, where k is the largest index at which both halves accept the merge, the tree
half judged as a function of the tree and the live half as a function of (tree, D). The release
cut and the publication are functions of that output. Today's train computes k by one gate of the
whole merge, then `bisect`. A merge queue computes the same k by speculation: it judges
M ⊕ P₁…Pᵢ for several i at once and ejects the first i that fails. So the queue and the train mean
the same thing. They differ in where the merges are made, who may push the result, and what the
projection costs.

## 6. Design A: keep the train, gate several prefixes at once

**What moves.** `gate --remote github` pushes `gate/<sha>` for each prefix commit of the train at
once (the first-parent merges are the prefixes). It waits for all of them and lands the longest
green prefix. The verdict table already keys rows by tree, so each prefix gets its own rows, and
`bisect` reads them before it runs anything.

**New.** A plan of k pushes in `gating.rs` instead of one, and a land of a prefix. A land of a
prefix needs its own release cut, because today's release commit sits on top of the whole train.
So the cut moves after the choice of prefix, or each prefix carries a cut, and then the prefixes
are no longer prefixes of one branch. About 300 to 500 added lines.

**Deleted.** Nothing. `bisect` stays for the live half.

**What can go wrong.** k runs ask for 14·k jobs from a 20-job pool. The live half runs k times on
one box, or the box judges only the longest prefix and is back to bisecting. Every gate branch is
a publication (decision `publication`), so k prefixes publish k trees.

**Time** (G = 40, b = 5, p = 8, minutes):

| pull requests | all green | one red |
|---:|---:|---:|
| 1 | 53 | 45, nothing lands |
| 3 | 53 | about 53 if the box could judge 3 live halves at once, and about 133 when it judges them one by one |
| 5 | 53 | about 53 to 213, as above |

**Migration.** One pull request, reversible by a revert. **The rule "nobody merges a train by
hand"** stays as it is.

A is worth building only if C's cut-over must wait for weeks. Even then it saves time only on red
trains with more than one pull request, about a quarter of trains.

## 7. Design B: the public queue is the tree half, the private side follows

**What moves.** For each ready private pull request, the box writes the projection of its branch
as a branch of core and opens a mirror pull request there. It enqueues the mirror. GitHub runs the
tree half on each merge group. The box polls the groups, runs the live half on the private
counterpart of each group, and posts a status. When the queue merges, the box makes the same
merges in the private repository and pushes its master.

**Does the projection commute with merging?** The projection P removes three paths and rewrites
one. A three-way merge works path by path, so for a removed path, P(a ⊕ b) = P(a) ⊕ P(b) whenever
both merges succeed. It does not commute in three cases. First, a conflict in a private-only path
fails the private merge and not the public one. Second, the changelog stub is a function of the
real `CHANGELOG.md` (the date of the version), so it moves only on the private side. Third, the
merge commits differ in their parents, because a mirror branch descends from core's rows and not
from the private history. So "the private side follows" is a second merge that must equal the
first by tree, checked after the fact, and two masters can disagree.

**The release cut.** It is not a pull request, so it needs a mirror of its own.

**What names a mirror.** Its title, its body and its review comments are public. Each one needs a
pass of the guard before it is posted, which is new machinery.

**A path awaiting admission.** Its mirror cannot be pushed until a person admits it at a
terminal, so it stays out of the queue until then.

**Keeping the private master equal.** A poller compares `P(private master)` with core's master
after every merge, and stops the queue on a difference.

**Deleted.** `train build` and `bisect`. Everything else stays: the projection, the guard, the
admission and the publication. **New.** Mirroring, the follower, the equality check and the
guard over posts. **Time:** C's figures (section 8) plus the follower.

**B is dominated.** It keeps all of the door's machinery and adds a mirror and a follower. Its
one reason to exist is that development must stay in the private repository, and section 1
measured that the private repository adds three files. Under B, C's door problems (section 8)
come back, because mirror titles and bodies are public. Its split-brain case has no counterpart
in A or C.

## 8. Design C: develop in the public repository

The public repository is the whole program, and it runs on its own: its own checks, the fixture
and a fresh instance. A deployment holds no code. A deployment's local parts are its instance
file, its stores, the pin of the revision it runs, and one job: to test a candidate revision
against its own stores. That job has two moments. One is a required status before a merge (the
live half). The other is a proof on a scratch copy of the stores before the pin moves, for a
change of stored formats (`deploy.sh`'s checks and `push-dry`).

### 8.1 What moves

- **The three files** go to the private data repository, beside the instance file.
  the CLAUDE history file in `docs/` goes to the data repository's `docs/`, and CLAUDE.md says "the data
  repository" where it says "private repository only". `.gitattributes`'s `export-ignore` list is
  deleted, because nothing projects any more. `app/cli/tests/live.rs` becomes a verb of the
  deployed binary, `suzatary verify --pins` (the name is open), over the instance's chains. What
  it pins (the stored format, the DAG, prices in [0, 1]) is a claim about a store, and `verify`
  already reads stores. The live half then runs the candidate's binary against the stores and
  compiles nothing local to a deployment. By `deployedverbs`, the verb lands and deploys first,
  and the gate calls it in a later pull request. The `[[test]] live` declaration and the two
  `[ -f live.rs ]` branches go.
- **`CHANGELOG.md`.** The 1.1 MB private changelog has never passed the leak guard, because the
  projection replaced it. Before the cut-over, the box runs `--check --strict` over it once. If it
  is clean, the public repository gets the real changelog. If it is not, the public repository
  keeps the stub's history from 2.1.288 on, and the old changelog moves to the data repository.
  Fragments (`changelog.d/`) are public from the first commit of a pull request. A fragment is
  the pull request's own text, so this changes nothing.
- **The tree half** is `gate.yml` with `merge_group` added to its `on:`. It also runs on
  `pull_request` for a pull request's own checks. The `gate/**` push trigger goes.
- **The live half** is a box verb, `train live`. Every minute it polls `git ls-remote origin
  'refs/heads/gh-readonly-queue/master/*'` and runs the live half on the head it chooses (8.3).
  It posts `live` with `POST /statuses/{sha}`, as a GitHub App whose key only the box holds. The
  ruleset names that app as the expected source of `live`, because a coding session also has
  write access and could otherwise post `live: success`. The verdict table stays as it is: rows
  keyed by tree and by the stores' digest. A group whose tree was already judged at the same
  digest gets the kept verdict at once.
- **Set-aside** stays a terminal act. A set-aside row makes the poller post `success` with the
  description `set aside: <task>` for that tree at that digest, and the land's printout of
  set-asides becomes the poller's line on the pull request.

### 8.2 The door, when a branch is published at its push

A session that holds only the public repository holds nothing private. A term reaches its branch
only through what it was told. So the door moves from "every tree before it leaves the box" to
"everything the box or the owner writes to the public repository". The box's writes are coding
briefs, review comments, live-half evidence, recorded decisions in `memory/` and roadmap text.
Each goes through one check before its post, `publishable` generalised from a tree to any
outbound text (8.5).

Does a check after the push and before the merge suffice? Kind by kind:

| kind | where it can come from under C | before the merge enough? |
|---|---|---|
| `Term` | the owner's own words typed into a session; a public word that is in a list (both past catches) | **Not for a person's name**: once pushed, it is public. The rule becomes: the owner gives a public-repository session no private name, and every brief the box writes passes the guard first. **Yes for a public word in a list** (a time zone): it reveals nothing alone. The box's `live` status catches it before master holds it, and the branch is deleted. |
| `Name`, `Tailnet`, `Node`, `Home` | only the box knows them | yes: the box checks its posts before it pushes, and a session cannot know them |
| `Address`, `Phone` | the owner's words, like `Term` | as `Term` |
| secrets | a session holds none. A token typed in a prompt would be the owner's act | yes, with two belts: user push protection, on by default for public repositories, and gitleaks in the tree half |
| `Opaque` | fixtures and assets a session makes, or a screenshot | **Partly.** An encoded file publishes what it hides at the push. A session's encoded file can hide only what the session holds, which is public. A screenshot of the live box is the box's to post, and the box does not post one unchecked. |
| `Link` | the private history, which is gone | moot |
| structure (symbolic links, control characters, dead links) | any author | yes: tree half, no lists needed |

**What replaces admission at a terminal.** The manifest stays as the list of opaque files by
digest. The `public-check` step on the merge group fails on an opaque file the manifest does not
list. A CODEOWNERS line makes the owner's approving review required for any change of
`scripts/public-admitted.sha256`, `.gitleaksignore` or `scripts/secret-rules.toml`. So a person's
word is still a person's word, given in a review instead of at a terminal. What is lost: the
bytes were already public before the word. A `-t 0` admission guards only what master holds.

**A security-sensitive change** is made in a temporary private fork of a draft advisory. CI does
not run there and the merge skips the protection rules. So the box fetches the fork's branch,
which it can do because it only pulls, and runs both halves locally (`train gate` without
`--remote`). The owner then merges from the advisory. This is the one sanctioned merge outside
the queue, made by a person, and the box's next poll judges the master it produced.

### 8.3 How the queue's groups map to the box

Set the group sizes that section 10 measured: a minimum of 3 entries, a maximum of 5, a wait of
2 minutes, and 5 groups built at once. With a group size of 1, each head needed its own status
(10, fact 3), so the group size of 1 that this section first proposed is replaced. With groups of
that size, one `success` on the deepest head merges the whole group, so the box judges one head
per green train. A `failure` on the deepest head stalls the group and ejects nothing (10, fact
4). So on a red train the box judges the entries in `bisect`'s order and posts a status on every
head, and `bisect.rs` stays, aimed at queue heads. The tree half runs on every group on the runners, and with 14 jobs a
group, about one group at a time fits the free pool. The status check timeout must exceed L plus
one poll. When the box is down, the queue times out and ejects. It does not merge without the
live half.

The box runs a candidate's code against the owner's stores, as the live half does today. So the
ruleset requires the owner's approving review before a pull request may enter the queue, and the
box judges only merge groups, never a pull request's branch.

### 8.4 The release cut, the version reading and `Completes:`

The queue merges pull requests as they are, so no commit can be put on top of a group. The cut
becomes a **release pull request** that the box opens: `release: <version>` folds the fragments it
finds on master, writes `app/release.toml` and carries `Release:`, `Completes:` and `Tasks:`, as
the cut commit does today. It rides the queue like any other pull request. Its gate is short: the
guard `a_release_cut_changes_no_file_a_crate_compiles` already holds, and kept passes rerun only
the steps that read the changelog. On the release pull request's merge group, the `live` status
also checks that the fragments it folded are those of the pull requests merged since the last
release. If another pull request entered the queue ahead of it, the check fails, the queue ejects
it, and the box cuts again. After the merge, the box tags `v<version>` on the release merge commit
(a tag ruleset admits only the box's app) and runs `record_release` unchanged. `landreadsdone`
already makes that step its own repair. `Completes:` is read from the merged pull requests'
bodies, as `completes_of` does today. A cut per day or per few pull requests keeps the release
pull requests off the box's critical path.

### 8.5 The one general piece

Today `publishable` checks a tree before every push to core. Under C, the box has more kinds of
outbound text: a tree (a commit it pushes), a pull request body, a comment, a status description,
a roadmap commit. Make one door, `Outbound` (a tree, or a text with its destination), and one
function, `publishable(&Matcher, Outbound) -> Result<Checked<Outbound>, Leak>`. The only
constructor of a GitHub write takes `Checked<_>`, so an unchecked post does not compile, in the
same way that `Agent` holds no send. It is about 150 lines, and it replaces `publishable.rs`,
`fresh.rs`, `known.rs` and `core_rows.rs`.

It names no Suzatary concept beyond the matcher, but the matcher is this deployment's. So it
stays here, in `app/tooling`. It is not Prodrome's.

### 8.6 What is deleted

The line counts are measured at `743f187`. The split by function is my estimate.

| what | lines today | deleted | why |
|---|---:|---:|---|
| `scripts/train.sh` `build` | 149 | 149 | the queue merges |
| `scripts/train.sh` `land`, `relock`, `on_train`, `reading`, `log_of`, gate dispatch | about 90 | about 90 | the queue lands; the poller reads the table |
| `scripts/train.sh` the rest (release, record, nightly, set-aside, lessons) | about 450 | 0 | moves to the release pull request and the poller |
| `app/tooling` publication: `publication`, `publishable`, `known`, `moved`, `core_rows`, `fresh`, `plan`, `refusal`, `public_tree`, `admission`, `admitted`, `repo_path`, `gate_branch` | 1,826 | about 1,700 | no rows to publish; `Outbound` replaces the check |
| `app/tooling` `watch.rs` (the gate branch's run) and the two-half parts of `gating.rs` and `gate_run.rs` | 1,709 | about 900 | GitHub runs the tree half; the box runs one half |
| `app/tooling` `land_order.rs` | 104 | 104 | no land |
| `scripts/public-tree.sh` projection (`materialise`, `fresh_changelog`, `store_path`) | 82 | 82 | no projection; `--check` stays |
| `scripts/public-source.sh`, `scripts/public-changelog.md`, `scripts/publication-run.sh` | 137 | 137 | no private history; `publication.yml` runs on master's push alone |
| `.gitattributes` | 10 | 10 | no projection |
| guards: `train.rs` (build, land, publish), `publication.rs`, the projection guards of `leak.rs`, `merge_gate.rs` and `gate_yml.rs` | 9,887 in those files | about 3,500 | they test the deleted machinery |
| **total** | | **about 6,700** | |

New: the poller and its status (about 300 lines, with `supervisor.rs` and the table reused),
`Outbound` (about 150), the release pull request (about 100, mostly moved from `cut_release`),
the ruleset and CODEOWNERS in `scripts/core-settings.sh` (about 40). That is about 600 added
against about 6,700 deleted. `scripts/deploy.sh` loses its lookup of "the publication whose
trailer names the source", because a landed commit is the commit it pins.

### 8.7 Cloud sessions, open pull requests and the cut-over

**Sessions** are launched with core as their source and push `claude/*` branches to core. They
open pull requests there, and stack them natively, because the branches are in one repository. A
branch push runs that branch's own workflow files, so under C, core holds **no repository
secret**. The Cachix token stays an environment secret that only master's `publication.yml` can
reach, as today, and the default token is read-only. A branch's Actions caches are its own (fact
9), so a branch cannot plant a cache on master.

**Open private pull requests at the cut-over.** The box lists them. For each one, it squashes the
branch onto core's master as one commit and passes the commit and the pull request's text through
`Outbound`. It then opens the pull request on core and closes the private one with a link. Every
commit of a pushed branch is published, not only its tip, which is why it squashes. A branch that
touches one of the three files is rebuilt by hand. A session still working on the private
repository finishes there, and its pull request moves the same way.

**History.** Core's master continues from its last row. The private history (10,226 commits) is
not published and stays in the private repository, which is archived read-only at the last stage.

### 8.8 A second deployment

Another person's deployment pins a core revision in its own user repository, as every deployment
does today. It runs `suzatary verify --pins` and the deploy's scratch proof against its own stores
before its pin moves. It is never asked to post `live` on core, to hold anyone's term lists, to
cut a release or to record the roadmap. Those are this deployment's jobs, because core's `live`
status is this owner's. That status makes core's merges depend on one deployment's stores. This
is right while core is this owner's project, and the note says so where the ruleset is set.

### 8.9 Time

Queue overhead q ≈ 2 min. No build and no publish, because the merge is the publication. Green or
red, n is at most 5 groups.

| pull requests | all green | one red |
|---:|---:|---:|
| 1 | q + G ≈ 42 | 42, ejected |
| 3 | 42 | q + G + G(bisect) + G(tail rebuilt) ≈ 122 |
| 5 | 42 | ≈ 122 to 162 |

Against today's 53 (green) and 173 to 213 (one red), C saves the build and the land: about 20 %
of a green train and more of a red one. The larger gain comes from making L shorter. With one
tree, most of `live-guards` moves to the tree half (section 1), and `live` stops compiling a test
target. What stays in the live half is the pins verb, `live-all`'s four suites, `web-live`,
`push-dry` and the term-list guards. The box's timing lines will say how much that is.

### 8.10 "Nobody merges a train by hand"

The rule becomes "nobody bypasses the queue", and a mechanism holds it: master's ruleset requires
the queue, the owner's review and `live`, with an **empty bypass list**. A live guard reads the
ruleset through the API every night and is red when the bypass list is not empty. A temporary
private fork's merge is the one exception. It is the owner's act at an advisory, and the next poll
judges it.

## 9. Recommendation, stages, and the experiment

**Recommendation: C.** It computes the same function as today's train and deletes about ten times
what it adds. It turns stacks and speculation into GitHub's work. Its cost is honest: the door
moves from "nothing leaves the box unchecked" to "nothing the box or the owner writes leaves
unchecked, and a session holds nothing private". An encoded file and an admission are public at
the push. B is dominated. A is an interim stage only if C's cut-over must wait.

**Stages**, each one pull request, each reversible until the last:

1. **The experiment** (no code here, section below; run, section 10).
2. **`suzatary verify --pins`**: the pins of `live.rs` as a verb. It lands and deploys
   (`deployedverbs`). Revert: the test target stays until stage 3.
3. **The live half calls the verb**. `live.rs`, its `[[test]]` and the `[ -f ]` branches go.
   the CLAUDE history file in `docs/` moves to the data repository. Revert: restore the files.
4. **One tree in the gate**: the `live-guards` that read beyond the public tree only because of
   the projection become tree steps, and the changelog is checked whole once (8.1).
5. **`Outbound`** replaces `publishable`, and every box post goes through it. Today's publication
   uses it unchanged, so this stage moves nothing.
6. **`train live`, the poller, in shadow**: core's queue is on, with `live` *not yet required*.
   Pull requests still land by the private train. Mirror pull requests are not needed, because
   the shadow judges core's own test pull requests. Revert: turn the queue off.
7. **The cut-over**: the private train stops. `live` becomes required, the ruleset's bypass list
   is emptied, CODEOWNERS covers the admission files, open pull requests move (8.7) and sessions
   are launched against core. Revert: the private repository fetches core's master (the trees
   differ by three files, so the merge is clean) and the train resumes publishing.
8. **The deletion** (8.6): `train build`, `land`, `publish`, the projection, the gate branches and
   their guards. The release cut becomes the release pull request.
9. **Archive** the private code repository, read-only.

**Where the stages stand** (read from the tree on 2026-12-05):

| Stage | Landed | Evidence |
|---|---|---|
| 1. The experiment | yes | section 10 |
| 2. `verify --pins` | yes | `suzatary verify --pins`, `app/cli/src/commands/verify.rs` |
| 3. The live half calls the verb | yes | `merge-gate.sh` step `live` runs `verify --pins`; `app/tooling/src/live.rs` is now the poller |
| 4. One tree in the gate | no | the `public-tree` step and `public-tree.sh`'s projection still stand |
| 5. `Outbound` | yes | `app/tooling/src/outbound.rs`; every box post passes `publishable` |
| 6. `train live`, in shadow | code yes, settings not on | `poll.rs`, `queue.rs`, `scripts/core-settings.sh --queue shadow`; core has no queue ruleset |
| 7. The cut-over | no | `live` is not required, the bypass list is not empty, there is no CODEOWNERS |
| 8. The deletion | the train's half | `train build`, `land`, `record`, `publish`, `check`, `gate`, `bisect`, `set-aside`, the gate branches and the publication modules are gone; see below for what stays |
| 9. Archive | no | |

Stage 8 is split in two. Its first half deleted the train's code and its guards. What stays,
because the settings of stage 7 are not changed yet: `scripts/public-source.sh` and its tripwire
step in `publication.yml`, the projection (`public-tree.sh`, `public-changelog.md`), the
`gate/**` trigger, the `gate/nightly-*` case of `gate.yml` and `gate-passes.yml`, the
`Source:` and `Skipped:` lookup of `deploy.sh`, the set-aside rows of the verdict table, and
`report_nightly` in `train.sh`. The second half deletes them with the cut-over.

**Stages 6 and 7 are withdrawn** (2026-12-23). Pull requests have landed in core since the
beginning of December without a queue: GitHub's checks run the tree half, the maintainer runs
`scripts/pr-scan.sh` and merges, and the live half runs before a deploy and every night. No
ruleset of core has a merge queue, no unit runs `train live`, and `gate.yml` has no `merge_group`
trigger, so a queue turned on today would get no check of the tree half. The poller, the held
admissions and the queue's settings go. Core at `e2cb5ac` holds them if a queue is wanted again.

**The one experiment.** On a scratch public repository in the same organisation, the owner turns
on a merge queue (concurrency 5, group size 1, "Only merge non-failing pull requests" = No) with a
required status `live` whose expected source is a test GitHub App. A script on the box, running as
that app, polls `gh-readonly-queue/main/*` every minute and posts `success` on the deepest head and
`failure` on a head whose tree holds a file named `red`. The owner queues three pull requests, the
middle one red, then a native stack of two, then pushes to `main` directly. It proves or kills
four things for about an hour of work, with nothing of core changed:

- whether a polled REST status from an app satisfies the queue;
- whether a green deepest head merges the entries ahead of it, so the box judges one head per
  train;
- that a red middle entry is ejected and the tail is rebuilt;
- that a stack enters and leaves as a unit, and that a direct push is refused with an empty bypass
  list.

If the first one fails, C needs a check run, which an app can post just as well (the app already
exists). If the second one fails, the box must judge every group, and C's red-train time becomes
n·L. Then C is still the better design for what it deletes, and it is no faster.

The experiment was run on 2026-11-28, and section 10 gives what it measured. A polled REST
status satisfied the queue (10, fact 1). A green deepest head merged the entries ahead of it only
with groups of three or more (fact 3). A red entry was removed, and the tail rebuilt, only after
the machine posted on every head (fact 4). A stack moved as a unit (fact 6), and a direct push
was refused (fact 5).

## 10. The experiment, run on 2026-11-28

On a scratch public repository of the same organisation:

1. A commit status `live`, posted with the REST API by a machine that only polls, satisfies the
   queue. The same status is also required on a pull request's head before the pull request may
   enter the queue.
2. The ruleset that worked, all of it set through the API: `merge_queue` with
   `grouping_strategy: HEADGREEN`, `min_entries_to_merge: 3`, `max_entries_to_merge: 5`,
   `min_entries_to_merge_wait_minutes: 2`, `max_entries_to_build: 5` and
   `check_response_timeout_minutes: 10`; `required_status_checks` with the context `live`; and an
   empty bypass list.
3. With groups of that size, ONE `success` on the deepest queue head merged the whole group of
   three, 32 seconds later. So the box judges one head per green train. With a group size of 1 it
   did not: each head needed its own status. These sizes replace section 8.3's "group size to 1".
4. A `failure` on the deepest head stalled the group for over three minutes, with no ejection.
   When the machine then posted a status on every head, the queue merged the green entry ahead,
   removed the red entry at the moment the entry ahead merged, and rebuilt and merged the entry
   behind. So a red train still needs the box's bisect, posted as one status per entry.
5. A direct push to the branch was refused with "Changes must be made through the merge queue".
6. A native stack of two (`gh stack`) entered and left the queue as a unit, as two merge commits
   in the same second.
7. A pull request is enqueued with the GraphQL mutation `enqueuePullRequest`. `gh pr merge
   --auto` is refused unless auto-merge is enabled.
