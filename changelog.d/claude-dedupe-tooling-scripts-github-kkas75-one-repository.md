### Changed

- `scripts/deploy.sh <rev>` takes a commit of this repository alone. It no longer looks for a
  commit that names the rev in a `Source:` trailer, so a rollback to a commit from before core was
  its own source names core's commit id.

### Removed

- The workflows `quick.yml` and `gate-passes.yml`, and the gate's start on a push to a `gate/`
  branch. Nothing makes such a branch now: `gate-passes.yml` last kept a pass on 1 December, and
  `quick.yml` never ran here.
- `scripts/public-source.sh` and `scripts/public-changelog.md`, from the time when core was made
  from a private repository.

### Fixed

- The gate's leak check reads the changelog that core publishes. It read a template in its place.
