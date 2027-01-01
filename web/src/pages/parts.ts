// The parts a Rust page names (`part::Part`) and this tab draws; one that keeps listening says how to stop.

import { el } from "../view/dom"
import { checkIcon, chevronIcon, clipIcon, crossIcon, docIcon, lockIcon, plusIcon, searchIcon, sendIcon } from "../view/icons"
import marks from "../view/marks"
import heldvalue from "../view/heldvalue"
import { revealHeld } from "../wire/api"
import type { Mark, Part, PieKind, TypstState, Worded } from "../wire/generated/pages"
import app from "../app/app"
import time from "../app/time"
import { percent } from "../view/format"
import pie from "../view/pie"
import qr from "../view/qr"
import away from "../prosopon/away"
import settled from "../prosopon/settled"
import { checked, richAround, richOrText } from "../rich"
import { referenceRun, urlRun } from "../chat/refs"
import loaded from "./loaded"
import sourcefield from "../prosopon/sourcefield"
import sourcework from "../prosopon/sourcework"
import remote from "../stores/remote"
import curve from "../todo/curve"
import typstpage from "../typst/page"
import viewtree from "../typst/tree"

export namespace parts {
  const stops = new WeakMap<Node, () => void>()

  // The one worker every source field asks; it is made when the first field asks.
  const typesetter = away({ spawn: () => new Worker(new URL("./typstwork.js", import.meta.url), { type: "module" }), ...sourcework.waits })

  // A step that changes nothing: the answer to an event the circuit is not to hear.
  const NOTHING = '{"reading":null,"effects":[]}'
  const PLACE = '"type":"Place"'

  // The field puts a taken completion in its text without an `input` event, so the page's own `@input` would not hear it.
  // This raises one after the field has placed the text, and keeps the circuit from hearing its own placement.
  const hearing = (node: HTMLElement, circuit: sourcefield.Circuit): sourcefield.Circuit => {
    let raising = false
    return {
      reading: () => circuit.reading(),
      free: () => circuit.free(),
      step: event => {
        if (raising) return NOTHING
        const out = circuit.step(event)
        if (out.includes(PLACE))
          queueMicrotask(() => {
            raising = true
            node.querySelector("textarea")?.dispatchEvent(new Event("input", { bubbles: true }))
            raising = false
          })
        return out
      },
    }
  }

  // The preview is typst's HTML, parsed only after the tripwire has passed it; a tripwire that answers late draws nothing over a newer page.
  const preview = (): ((html: string, into: HTMLElement) => void) => {
    let latest = ""
    return (html, into) => {
      latest = html
      void remote.core().then(core => {
        if (latest !== html) return
        const out = checked(html, core.suspicious)
        into.replaceChildren(...(out.type === "Elements" ? out.elements : [el("p", { class: "problem" }, out.reason)]))
      })
    }
  }

  const elapsed = (lead: string, since: number): Node => {
    const node = el("span", { class: "elapsed" })
    const tell = (): void => void (node.textContent = `${lead}${Math.max(0, Math.floor((time.now() - since) / 1000))} s`)
    tell()
    const every = setInterval(tell, 1000)
    stops.set(node, () => clearInterval(every))
    return node
  }

  const mark = (m: Mark): Node => {
    switch (m) {
      case "outline":
        return marks.outline()
      case "chevron":
        return chevronIcon()
      case "search":
        return searchIcon()
      case "diamond":
        return marks.diamond()
      case "send":
        return sendIcon()
      case "clip":
        return clipIcon()
      case "check":
        return checkIcon()
      case "cross":
        return crossIcon()
      case "plus":
        return plusIcon()
      case "doc":
        return docIcon()
      case "lock":
        return lockIcon()
    }
  }

  // Brought to new props in place, so its keyed DOM, focus and scroll survive a redraw.
  const list = typstpage.view<TypstState, viewtree.Part>({
    page: "typst",
    module: "list.typ",
    tree: (s, t) => viewtree.of(s, t.named),
    part: viewtree.part,
  })
  const islands = new WeakMap<Node, (s: TypstState) => void>()
  // The first state with rows is the measure's detail, which the e2e scenes compile again; the app never reads it.
  const typstview = (s: TypstState): Node => {
    const mounted = performance.now()
    // The library's `waiting`, in its own markup: the views module that would draw it may not have loaded yet.
    const loading = el(
      "div",
      { class: "prosopon-pile-without" },
      el("p", { class: "prosopon-status", role: "status" }, el("span", { class: "prosopon-unseen" }, "Loading…")),
      el("div", { class: "prosopon-awaiting", "aria-busy": "true" }),
    )
    const drawn = typstpage.island(list, "typstframe", loading)
    const update = (s: TypstState): void => {
      drawn.update(s)
      if (s.rows.length > 0 && performance.getEntriesByName("typst:first-view").length === 0) performance.measure("typst:first-view", { start: mounted, end: performance.now(), detail: { state: s } })
    }
    update(s)
    islands.set(drawn.node, update)
    stops.set(drawn.node, () => drawn.destroy())
    return drawn.node
  }

  // Printed by the module from the generated `Part`, as the effects are (`run.ts`).
  const parsed = (props: string): Part => JSON.parse(props)

  const said = (p: { readonly share: number; readonly kind: PieKind }): string => (p.kind.type === "Judgement" ? `${percent(p.share)} fulfilled` : percent(p.share))

  const answers = new WeakMap<Node, { readonly words: Worded; readonly links: readonly HTMLElement[] }>()
  // All of an answer but its names.
  const unnamed = (w: Worded): string => JSON.stringify([w.type, w.start, ...w.links.map((l) => [l.reference.class, l.reference.href, l.then])])

  const answer = (words: Worded): Node => {
    const linked = words.links.map((l) => ({ link: referenceRun(l.reference), then: l.then }))
    const links = linked.map((l) => l.link)
    const node = words.type === "Drawn"
      ? richAround([words.start, ...linked.map((l) => l.then)], links, { class: "answerblock" })
      : el("div", { class: "answerblock assource" }, words.start, ...linked.flatMap((l) => [l.link, l.then]))
    answers.set(node, { words, links })
    return node
  }

  // A name that arrives changes the words inside its link alone, so the text around it and the focus stay.
  const renamed = (node: Node, words: Worded): boolean => {
    const held = answers.get(node)
    if (held === undefined || unnamed(held.words) !== unnamed(words)) return false
    words.links.forEach((l, i) => {
      const fresh = referenceRun(l.reference)
      const link = held.links[i]
      if (link?.isEqualNode(fresh) === false) link.replaceChildren(...fresh.childNodes)
    })
    answers.set(node, { words, links: held.links })
    return true
  }

  // The Typst view keeps what it drew, a pie settles to its new share, and an answer takes its new names.
  export const refresh = (node: Node, _kind: string, _key: string, props: string): boolean => {
    const p = parsed(props)
    if (p.type === "Pie") return pie.retarget(node, p.share, p.kind, p.motion, said(p))
    if (p.type === "Answer") return renamed(node, p.words)
    const update = p.type === "TypstView" ? islands.get(node) : undefined
    if (update === undefined || p.type !== "TypstView") return false
    update(p.state)
    return true
  }

  export const draw = (_kind: string, _key: string, props: string): Node => {
    const p = parsed(props)
    switch (p.type) {
      case "Mark":
        return mark(p.mark)
      case "Pie": {
        const el = pie.view(p.share, p.kind, said(p))
        pie.watch(el, p.share, p.kind)
        stops.set(el, () => settled.release(el))
        return el
      }
      case "Qr":
        return qr.view(p.dark)
      case "Rich":
        return richOrText(p.html, p.text, { class: p.class })
      case "Answer":
        return answer(p.words)
      // A stranger's or a model's words, in the runs the Rust read: text nodes, built links and held values' chips only.
      case "Prose": {
        const reveal = revealHeld(p.conversation)
        return el(p.tag, { class: p.class }, ...p.runs.map((r): Node => {
          switch (r.type) {
            case "Text":
              return document.createTextNode(r.text)
            case "Reference":
              return referenceRun(r)
            case "Url":
              return urlRun(r)
            case "HeldNumber":
            case "HeldFile":
              return heldvalue.chip(r, reveal)
          }
        }))
      }
      case "Elapsed":
        return elapsed(p.lead, p.since)
      case "Editor": {
        const node = el("div")
        const circuit = new (loaded.views().Editor)()
        // The field puts a taken completion in the text without an `input` event; the page hears it, as it hears a key.
        const stop = sourcefield.mount(node, { circuit: hearing(node, circuit), worker: typesetter, source: p.text, preview: preview() })
        node.querySelector("textarea")?.setAttribute("data-field", p.field)
        stops.set(node, stop)
        return node
      }
      case "TypstView":
        return typstview(p.state)
      case "Curve":
        return curve.line(p.drawn, app.now().zone)
      case "Fork":
        return curve.fork(p.fork, app.now().zone)
    }
  }

  export const gone = (n: Node): void => {
    stops.get(n)?.()
    stops.delete(n)
  }
}
export default parts
