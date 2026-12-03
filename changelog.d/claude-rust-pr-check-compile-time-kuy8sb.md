### Changed

- The merge gate's test steps run up to as many test executables at once as the machine has cores (`scripts/test-units.sh`), instead of one after another: on GitHub's runners the `test` step's runs take about 145 s instead of 226 s.
- The test build carries no debug information (`app/Cargo.toml`'s dev profile): each test executable is a quarter of its size and the workspace compiles in about four fifths of the time. A panic still names its file and line.
- The cargo cache of the gate's lanes keeps master's whole build, with the tree it was built from; a lane marks the files that tree holds unchanged as old, so cargo compiles only what a pull request changed and what depends on it.

### Fixed

- The cargo cache no longer drops the crate `signature` and the crates above it, which a test of the same name had made it remove, so the lanes stop compiling them again.
- A test of a Microsoft calendar consent waited for the consent's card to leave `running` and read `started`, the sign-in still waiting for its grant, as its end; on a loaded machine it failed.
