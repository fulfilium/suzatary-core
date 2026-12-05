### Changed
- **The live smoke no longer waits 60 s on a store with no open todo.** The pages
  scene opens a todo page if there is one, and otherwise says so and goes on. The
  tree half runs it over fixtures of each state a store can be in
  (`suzatary-dev fixture-chain --stock`).
