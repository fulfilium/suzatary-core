# The one identity of a commit or tag this repository's scripts write to a public repository,
# sourced by them: `public_identity` is its four `GIT_*` assignments, for `env` or `export`.
# app/tooling/src/publication.rs names the same one for the commits it publishes. A machine's own
# `user.name` and `user.email` never reach a public repository, whatever `~/.gitconfig` holds.
public_identity=(
  GIT_AUTHOR_NAME=Suzatary GIT_AUTHOR_EMAIL=publish@suzatary.invalid
  GIT_COMMITTER_NAME=Suzatary GIT_COMMITTER_EMAIL=publish@suzatary.invalid
)
