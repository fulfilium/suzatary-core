// A price as `todos open` spells it: `∅` for no function, `∅ on a loop` for a todo on a loop, `—`
// for one that does not link.
#import "/schema/Priority.typ" as priority

#let price(p) = if priority.is-Percent(p) { priority.percent(p) } else if priority.is-Absent(p) { "∅" } else if priority.is-OnLoop(p) { "∅ on a loop" } else if priority.is-Unlinked(p) { "—" } else if priority.is-TooDeep(p) { "— nests too deep" }
