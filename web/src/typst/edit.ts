// Editing Typst source in the tab: what the editor's worker is asked and answers. The editor's machine is Rust
// (`app/pages/src/editor.rs`).

import d from "../wire/decoder"
import lo from "../algebra/lo"
import type { EditAnswer, EditAsk, EditChecked, EditDiagnostic, EditItem, EditOffer, EditSpan } from "../wire/generated/pages"

export namespace edit {
  // Every offset is UTF-16, the unit a textarea's selection counts in.
  export type Asked = { readonly id: number; readonly ask: EditAsk }
  export type Answered = { readonly id: number; readonly answer: EditAnswer }

  // The key the text is compiled under, in the worker and on the box alike.
  export const MAIN = "/main.typ"

  export const failed = (message: string): EditChecked => ({ type: "Failed", diagnostics: [{ message, hints: [], from: null, to: null }] })

  type Said = { severity: "error" | "warning"; message: string; hints: string[]; file: string | null; from: number | null; to: number | null }
  const said = d.obj<Said>({
    severity: d.oneOf({ error: null, warning: null }),
    message: d.str,
    hints: d.arr(d.str),
    file: d.nullable(d.str),
    from: d.nullable(d.num),
    to: d.nullable(d.num),
  })
  const compiled = d.json(d.obj<{ html: string | null; diagnostics: Said[] }>({ html: d.nullable(d.str), diagnostics: d.arr(said) }))

  // Typst prints this with every HTML compile; it is about the export, not about the text.
  const EXPERIMENTAL = "html export is under active development and incomplete"

  const SHAPES: readonly string[] = ["rect", "square", "circle", "ellipse", "line", "polygon", "curve", "path"]

  // The reason the HTML export drops an element, in the owner's words.
  const because = (element: string): string =>
    SHAPES.includes(element) ? "shapes have no HTML form" : element === "place" ? "placed content has no HTML form" : element === "h" || element === "v" ? "fixed spacing has no HTML form" : "it has no HTML form"

  const IGNORED = /^(\S+) was ignored during HTML export$/

  // Typst's "ignored" warning in the owner's terms; any other warning keeps Typst's words.
  const plain = (x: EditDiagnostic): EditDiagnostic => {
    const element = IGNORED.exec(x.message)?.[1]
    return element === undefined ? x : { ...x, message: `${element} is not shown: ${because(element)}`, hints: [] }
  }

  // A warning is not a failure; a diagnostic about another file than the text marks nothing in it.
  export const checked = (text: string): EditChecked => {
    const r = compiled(text)
    if (r.type === "Error") return failed(`typst-wasm answered an unexpected shape: ${r.e}`)
    const located = (x: Said): EditDiagnostic => (x.file === MAIN ? { message: x.message, hints: x.hints, from: x.from, to: x.to } : { message: x.message, hints: x.hints, from: null, to: null })
    const errors = r.v.diagnostics.filter(x => x.severity === "error").map(located)
    const warnings = r.v.diagnostics.filter(x => x.severity === "warning" && x.message !== EXPERIMENTAL).map(x => plain(located(x)))
    return r.v.html !== null && errors.length === 0 ? { type: "Html", html: r.v.html, warnings } : errors.length === 0 ? failed("typst produced no document") : { type: "Failed", diagnostics: errors }
  }

  export const spans = (text: string): EditSpan[] =>
    lo.withDefault(d.json(d.arr(d.obj<EditSpan>({ from: d.num, to: d.num, tag: d.str })))(text), [])

  export const offer = (text: string): EditOffer | null =>
    lo.withDefault(
      d.json(d.nullable(d.obj<EditOffer>({ from: d.num, items: d.arr(d.obj<EditItem>({ label: d.str, insert: d.str, cursor: d.num, detail: d.nullable(d.str) })) })))(text),
      null,
    )

  export const hover = (text: string): string =>
    lo.withDefault(d.json(d.nullable(d.obj<{ text: string }>({ text: d.str })))(text), null)?.text ?? ""

  // What an ask the worker could not answer is answered with: nothing to say, and a compile as a refused text.
  export const unanswered = (a: EditAsk, why: string): EditAnswer =>
    a.type === "Compile" ? { type: "Compiled", source: a.source, spans: [], checked: failed(why) }
    : a.type === "Complete" ? { type: "Offered", source: a.source, offer: null }
    : { type: "Hovered", source: a.source, text: "" }

  // A title stored in escaped prose opens in that prose, so editing it never shows the escape's backslashes; markup
  // a writer wrote opens unchanged.
  export type Opened = { readonly text: string; readonly wasProse: boolean }
  export const opened = (stored: string, prose: (markup: string) => string | undefined): Opened => {
    const p = prose(stored)
    return p === undefined || p === stored ? { text: stored, wasProse: false } : { text: p, wasProse: true }
  }
}
export default edit
