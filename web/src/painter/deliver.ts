// An input handed to a page's class. An answer's text crosses beside its input (`Hosted::reply`), so the page parses it
// once into the type it reads, and nothing prints it again.

import type { Answer, Reading } from "../wire/generated/viewtree"

export type Page = { readonly input: (json: string) => Uint8Array; readonly reply: (json: string, text: Uint8Array) => Uint8Array }

// The inputs that carry an answer: a held question's reading and a one-time question's answer.
type Carrying = {
  readonly type: string
  readonly ask?: unknown
  readonly behind?: unknown
  readonly reading?: Reading<Answer>
  readonly answer?: Answer
}

export const deliver = (page: Page, input: Carrying): Uint8Array =>
  input.type === "Held" && input.reading?.type === "Val" && input.reading.v.type === "Done"
    ? page.reply(JSON.stringify({ type: "Held", ask: input.ask, behind: input.behind }), input.reading.v.body)
    : input.type === "Answered" && input.answer?.type === "Done"
      ? page.reply(JSON.stringify({ type: "Answered", ask: input.ask }), input.answer.body)
      : page.input(JSON.stringify(input))
export default deliver
