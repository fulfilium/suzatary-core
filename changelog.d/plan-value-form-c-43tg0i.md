### Changed
- A new priority or deadline is written in the plan value's form C, the leaf of the todo's own state under an offset (`Offset(p, Flat(0))`, `Offset(e, Decay(…, 0, …))`), and every reader of a priority or a deadline reads the old form and the new one the same. A deadline written now reads 0.98 + 0.02·e in place of 0.98 before its lead-up.
