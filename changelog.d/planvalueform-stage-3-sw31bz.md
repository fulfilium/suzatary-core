### Changed
- A priority or a deadline now reads only in the plan value's form C. A bare `Flat` or `Decay` term reads as no stated priority or deadline, so a deployment must run `migrate-plan-value --write` on its stores first. A deadline that rises, or ends at 100%, has no form C and is now refused where it is written.
