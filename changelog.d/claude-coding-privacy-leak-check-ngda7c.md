### Security
- **A coding session for a public repository receives no private term.** Before a tapped coding
  session fires, the box reads the visibility of the `[coding]` repository. When it is public, the
  task is read with the leak guard's matcher, over the box-local term lists and this deployment's
  own words, as door 1 reads a write to a public store. A task that names one is not sent, and the
  tap's outcome says how many lines of the task do, never which words. When the visibility cannot
  be read, nothing is sent. The routine now takes only a task that passed this check.
