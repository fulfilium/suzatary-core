### Fixed

- Editing the words of a todo or a goal no longer changes its number. A level set by itself used to
  go back to an older one, and a goal could lose its links, when a paragraph was added after it.
- Confirming a todo keeps the number it has, and judges it again only where the agent wrote that
  number.
- A todo's history shows a changed priority only where the priority changed.
- A new subtodo joins its group as one more member. The group used to be replaced by a mean of its
  old self and the new todo, so its members lost their offsets and the groups under it their parent.
- A goal keeps the level judged for it when a todo is added to it or removed from it.
