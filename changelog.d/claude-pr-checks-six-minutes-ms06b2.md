### Changed

- A step of the merge gate may name the scripts it runs (`runs` in `scripts/merge-gate.sh`), and then reads no other script: a change to one script now skips the web, browser and Nix lanes that do not run it. A guard holds each list to what the step's command reaches.
- The two laws over a store of objects run 2,048 cases instead of 20,000, about 55 seconds less per run.
