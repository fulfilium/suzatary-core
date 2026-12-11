### Changed

- A list row shows its pie with its whole percent beside it, in ink, and a row with no number shows a word in the same width, so every title starts at one column. The opened row no longer draws its pie twice.
- The loading mark is the pie, in the accent, filling and fading; every wait shows it and one placeholder. While the Typst list loads it shows the pie without grey rows.
- A pie that changes while you watch (the sync bar, a row that is priced again) settles to its new share in 0.2 s, and does not move with reduced motion.
- Every movement in the stylesheet takes its time from one of five `--motion-*` tokens, which are 0 s with reduced motion. The fold chevron that took 0.15 s takes 0.18 s, and the placeholder's fade 0.12 s.

### Fixed

- The Secretary's progress pie wears the accent, so a progress of 10% no longer looks urgent.
