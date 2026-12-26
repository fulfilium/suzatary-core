// A composer's box over its draft register: the question in the box, and the draft as the box last saw it. Every
// change is a write resting on that, so a question written elsewhere meanwhile stands beside this one as a conflict; a
// reading of one value is the draft now, so the box takes it and has seen it, whether or not its question moved.

import data from "../algebra/data"
import register from "../algebra/register"
import type drafts from "./drafts"
import question from "./question"

export namespace draftbox {
  export type T = { readonly draft: question.T; readonly basis: register.T<question.T> }

  export const open = (d: drafts.Draft): T => ({ draft: register.one(d.read(), question.empty), basis: d.seen() })

  export const typed = (d: drafts.Draft, b: T, q: question.T): T => ({ draft: q, basis: d.write(b.basis, q) })

  // Heard the register move: one value (none written reads as the empty question) is the box's, in full; a conflict
  // leaves the box as it was.
  export const heard = (d: drafts.Draft, b: T): T => {
    const g = d.read()
    if (g.type === "Conflict") return b
    const v = register.one(g, question.empty)
    // Words of spaces are written as none, so a box of spaces reading back as the empty words keeps its spaces.
    return { draft: data.same(v, question.kept(b.draft)) ? b.draft : v, basis: d.seen() }
  }

  // Keeping the box or taking another question is a write that saw every side.
  export const settled = (d: drafts.Draft, q: question.T): T => ({ draft: q, basis: d.write(d.seen(), q) })
}
export default draftbox
