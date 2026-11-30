### Changed
- A pull request to master runs the tree half of the merge gate on GitHub's runners, with the steps a train ran on the box.
- `scripts/deploy.sh <rev>` runs the live half at that revision, in a worktree of its own, before it builds or moves anything, and refuses a red live half or one with no verdict.
- `scripts/pr-scan.sh <pr>` reads a pull request's commits, messages and description against the deployment's private terms and prints only where each hit is; a hit in the description reads `pull-request: description:<line>`.
- `scripts/release.sh` cuts the release of what master holds, tags it, and records on the roadmap the `Completes:` and `Advances:` lines of the pull requests merged since the last release.
