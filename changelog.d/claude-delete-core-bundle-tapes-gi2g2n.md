### Removed
- **Core's six copies of the bundles' tapes and the test that parsed them.** Each bundle keeps its
  own tape in its repository, where `plugin check` runs it against the real component. A parse
  test of the tape format now also covers `window = N` and a step that replaces a folder and adds
  an arrival.
