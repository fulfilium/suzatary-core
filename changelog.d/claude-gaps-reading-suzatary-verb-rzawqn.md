### Added
- `suzatary todos gaps [--chain NAME]` lists the situations of each store's objective that may need actions nobody wrote down. Each line is `chain situation pull cover`. The largest pull stands first and, at one pull, the lowest cover. The pull is how much the plan's value rises when the situation rises by 0.2. The cover is the share of that rise that the open actions already claim. A gap has no price and never stands among the actions of `todos open`: it is a prompt to write two or three actions that move the situation.
### Changed
- The Prodrome pin moves to 89723a2 (release 0.13.0). Since the old pin the library changes only the gaps reading and its own release notes. No price and no stored byte changes.
