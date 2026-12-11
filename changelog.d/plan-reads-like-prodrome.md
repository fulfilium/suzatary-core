### Changed
- The plan root is the one group that no group names, as the Prodrome reads it; a todo with the id `plan` is no longer special, and a store with no such group or with two prices nothing.
- Only a one-shot deadline makes a todo missed. A recurring or periodic todo past its deadline is late and keeps its price.
- A priced todo names every group it belongs to: the list's text line, `todo show`, `todos open --json` and the prices route say `groups`, in id order, where they said the first `objective`.
