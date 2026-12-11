/** A draft per conversation: an `Owner` register of the question, so it follows the owner, and two writers' meet as a conflict. */

import type register from "../algebra/register"
import registers from "../app/registers"
import type ui from "../app/ui"
import question from "./question"

export namespace drafts {
  // `write` rests on what its writer saw (`seen`) and answers what it sees after; words of spaces are nothing typed.
  export type Draft = {
    readonly read: () => register.Reading<question.T>
    readonly seen: () => register.T<question.T>
    readonly write: (seen: register.T<question.T>, q: question.T) => register.T<question.T>
    readonly hear: (f: () => void) => () => void
  }

  export const of = (u: ui.Ui, id: string): Draft => {
    const c = u.cell(registers.draft, id)
    return { read: c.read, seen: c.seen, write: (seen, q) => c.write(seen, question.kept(q)), hear: c.hear }
  }
}
export default drafts
