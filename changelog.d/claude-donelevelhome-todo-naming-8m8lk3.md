### Fixed
- Closing a todo that moves a situation no longer fails on a store of legacy objects: the reason of each level names the todo by the chain's home genesis, the one `todo show` names it by, and not by a genesis found among the nodes, where a legacy store has none.
