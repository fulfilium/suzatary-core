### Changed
- Every price is now the price of the situations a todo moves. A todo is priced against the plan as it is: the value of the store's objective now, over its expected value with the todo done now (the todo's own priority no longer prices it). A todo that moves no situation has no price, and `todos open` says "moves no situation". `todos open` and the prices route read the Prodrome's plan directly, and the todo page names the situations a todo moves. Completing a todo (`todo done`, a tapped complete card, a tab) now writes, with the completion, the level of each situation its moves change; ending a todo past its deadline, by completing or cancelling it, writes the missed level where it is lower than the level in force.

### Removed
- `suzatary migrate-objectives` and `suzatary migrate-plan-value`, whose only reader of a store's objectives is gone.
