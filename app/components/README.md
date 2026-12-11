# components

Parts of a page that name no application: each draws one `viewtree` node from what the page lends
it, and says what a tap on it means. The page keeps every state, so a part holds none.

## Use

- `Component` is the shape of every part: `view` of a state and a lent reading, `step` of one event
  into what the part tells its page (`Out`), never an effect.
- `Choice<T>` picks one of a few options, each a button. `Chosen::Required` always has its value
  among the options, and a pick of it emits nothing; `Chosen::Optional` may hold none, and a pick of
  the chosen one clears it. `PlacedChoice<T>` is the same with each option a link that keeps its address.
- `Toggle` switches one thing on or off. `PlacedToggle` is the link form.
- A `Label` is words, and perhaps a count a screen reader names.
- `laws` holds the checks every part must pass: the draw is idempotent, each handler's event is
  taken by `step`, and everything a tap lands on carries the class `tap`.
- The stylesheet gives `.tap` its thumb height, `.choice` its look and `.toggle` its look.

## Depends on

`viewtree`.
