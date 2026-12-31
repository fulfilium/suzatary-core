// The reference the secretary beside a page is about (`app/pages/src/subject.rs`), `null` for the whole conversation.

import source from "../algebra/source"

export namespace subject {
  const said = source.create<string | null, string | null>(null, (_, about) => about)
  export const say = said.dispatch
  export const now = said.state
  export const hear = (heard: () => void): (() => void) => said.subscribe(() => heard())
}
export default subject
