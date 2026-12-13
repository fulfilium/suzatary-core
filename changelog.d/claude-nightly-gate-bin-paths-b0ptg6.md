### Fixed
- The tooling tests stub the leak guard and the matcher by program name (`true`, `false`) and no longer need `/bin/true` or `/bin/false`, so they pass on the NixOS host of the nightly gate.
