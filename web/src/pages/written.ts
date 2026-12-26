// An input as a rehearsal file or a page's law writes it: an answer's body is its JSON value, and `written` prints it
// into the text a real answer crosses as.

import type { Input } from "../wire/generated/pages"
import type { Answer, Handle, Reading } from "../wire/generated/viewtree"

type In = Input<Handle, Handle, Handle>
type WrittenAnswer = Exclude<Answer, { readonly type: "Done" }> | { readonly type: "Done"; readonly body: unknown }
export type Written =
  | Exclude<In, { readonly type: "Held" | "Answered" }>
  | (Omit<Extract<In, { readonly type: "Held" }>, "reading"> & { readonly reading: Reading<WrittenAnswer> })
  | (Omit<Extract<In, { readonly type: "Answered" }>, "answer"> & { readonly answer: WrittenAnswer })

const utf8 = new TextEncoder()

const answer = (a: WrittenAnswer): Answer => (a.type === "Done" ? { type: "Done", body: utf8.encode(JSON.stringify(a.body)) } : a)

export const written = (i: Written): In => {
  switch (i.type) {
    case "Held":
      return { ...i, reading: i.reading.type === "Val" ? { type: "Val", v: answer(i.reading.v) } : i.reading }
    case "Answered":
      return { ...i, answer: answer(i.answer) }
    case "Context":
    case "Moved":
    case "Kept":
    case "Changed":
    case "Heard":
    case "Opened":
    case "Lost":
      return i
  }
}
