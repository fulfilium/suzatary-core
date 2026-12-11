// The editor's Typst, in a worker the page can terminate: one closed typesetter (no `html`, no `plugin`, no file but
// the text), the same rule the box admits a text by, so a loop is a refused text and never a hung tab.

import edit from "./edit"
import type { EditAnswer, EditAsk } from "../wire/generated/pages"

type Glue = typeof import("./typeset.js")

const ready: Promise<{ glue: Glue; project: InstanceType<Glue["Typesetter"]> }> = (async () => {
  const file = __CONTENT__["typeset_bg.wasm"]
  const bytes = await fetch(new URL(`./${file}`, import.meta.url).href).then(r => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`${file}: HTTP ${r.status} ${r.statusText}`))))
  const glue = await import("./typeset.js")
  await glue.default({ module_or_path: bytes })
  // The value a text reads at `/state.json` is empty, as the box compiles a lone text (`Job::text`).
  const project = glue.Typesetter.closed()
  project.set_file("/state.json", "{}")
  return { glue, project }
})()

const answer = async (ask: EditAsk): Promise<EditAnswer> => {
  const { glue, project } = await ready
  const set = (source: string): string | undefined => edit.refusal(() => project.set_file(edit.MAIN, source))
  const { source } = ask
  switch (ask.type) {
    case "Compile": {
      const spans = edit.spans(glue.Typesetter.highlight(source))
      const refused = set(source)
      return { type: "Compiled", source, spans, checked: refused === undefined ? edit.checked(project.compile_html(edit.MAIN)) : edit.failed(refused) }
    }
    case "Complete": return { type: "Offered", source, offer: set(source) === undefined ? edit.offer(project.complete(edit.MAIN, ask.cursor, ask.explicit)) : null }
    case "Hover": return { type: "Hovered", source, text: set(source) === undefined ? edit.hover(project.hover(edit.MAIN, ask.cursor)) : "" }
  }
}

// The DOM's types name `self` a window; a dedicated worker's scope answers on the same port it listens on.
const scope: { postMessage: (m: edit.Answered) => void; addEventListener: (t: "message", f: (e: MessageEvent<edit.Asked>) => void) => void } = self
scope.addEventListener("message", e => {
  const { id, ask } = e.data
  void answer(ask).then(
    a => scope.postMessage({ id, answer: a }),
    (x: unknown) => scope.postMessage({ id, answer: edit.unanswered(ask, String(x)) }),
  )
})
