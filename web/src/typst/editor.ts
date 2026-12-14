// A field that edits Typst: a native textarea over its own shaded twin, completion and hover from typst-ide, the
// diagnostics under it with their spans marked, and a live preview compiled by the worker and checked by the box's
// tripwire before it is parsed. The machine is Rust (`app/pages/src/editor.rs`): this holds the textarea, hands it
// what the textarea and the worker say, performs what it asks and draws what it reads.

import edit from "./edit"
import type { EditAnswer, EditAsk, EditEffect, EditEvent, EditKey, EditReading, EditStep } from "../wire/generated/pages"
import loaded from "../pages/loaded"
import type { Tripwire } from "../rich"
import { checked } from "../rich"
import remote from "../stores/remote"
import { el } from "../view/dom"

export namespace editor {
  export type Effects = { readonly ask: (a: EditAsk) => Promise<EditAnswer>; readonly tripwire: () => Promise<Tripwire> }

  // A compile past this, once the worker is ready, is a loop: the worker is terminated and the text refused.
  const LIMIT_MS = 2000

  type Waiting = { readonly ask: EditAsk; readonly resolve: (a: EditAnswer) => void; timer: number | null }

  let worker: Worker | null = null
  let ready = false
  let next = 0
  const waiting = new Map<number, Waiting>()

  const clock = (w: Waiting): void => {
    if (ready && w.ask.type === "Compile" && w.timer === null) w.timer = window.setTimeout(() => stop(`the text did not finish compiling within ${LIMIT_MS / 1000} s`), LIMIT_MS)
  }

  const stop = (why: string): void => {
    worker?.terminate()
    worker = null
    ready = false
    const all = [...waiting.values()]
    waiting.clear()
    all.forEach(w => (w.timer === null ? undefined : window.clearTimeout(w.timer), w.resolve(edit.unanswered(w.ask, why))))
  }

  const spawn = (): Worker => {
    const w = new Worker(new URL("./typstwork.js", import.meta.url), { type: "module" })
    w.addEventListener("message", (e: MessageEvent<edit.Answered>) => {
      ready = true
      const found = waiting.get(e.data.id)
      waiting.forEach(clock)
      if (found === undefined) return
      waiting.delete(e.data.id)
      if (found.timer !== null) window.clearTimeout(found.timer)
      found.resolve(e.data.answer)
    })
    w.addEventListener("error", e => stop(`the editor's Typst failed: ${e.message}`))
    return w
  }

  const ask = (a: EditAsk): Promise<EditAnswer> =>
    new Promise(resolve => {
      const id = next++
      const w: Waiting = { ask: a, resolve, timer: null }
      waiting.set(id, w)
      clock(w)
      worker ??= spawn()
      worker.postMessage({ id, ask: a } satisfies edit.Asked)
    })

  export const effects: Effects = { ask, tripwire: () => remote.core().then(c => c.suspicious) }

  type Control = { readonly node: HTMLElement; paint(v: string): void; free(): void }

  export type Look = { readonly cls: string; readonly label: string; readonly hint?: string }

  // The keys the machine may take; any other key is the textarea's.
  const keyOf = (e: KeyboardEvent): EditKey | null =>
    e.key === " " && e.ctrlKey ? "Complete"
    : e.key === "ArrowDown" ? "Down"
    : e.key === "ArrowUp" ? "Up"
    : e.key === "Enter" ? "Enter"
    : e.key === "Tab" ? "Tab"
    : e.key === "Escape" ? "Escape"
    : null

  export const control = (look: Look, rows: number, fx: Effects = effects): Control => {
    const machine = new (loaded.views().Editor)()
    // The page the preview shows, so a tripwire that answers late draws nothing over a newer one.
    let previewed: string | null = null
    // The input events this control raises itself, so the page hears a taken completion and the machine does not.
    const placed = new WeakSet<Event>()

    const input = el("textarea", {
      class: `typedinput ${look.cls}`,
      rows,
      placeholder: look.hint ?? null,
      spellcheck: "false",
      autocapitalize: "off",
      autocomplete: "off",
      "aria-label": look.label,
    })
    const shade = el("pre", { class: "typedshade", "aria-hidden": "true" })
    const menu = el("ul", { class: "typedoffer", role: "listbox", hidden: true })
    const hint = el("p", { class: "typedhover", "aria-live": "polite" })
    const problems = el("ul", { class: "typedproblems", role: "status" })
    const preview = el("div", { class: "typedpreview rich", "aria-label": "preview" })
    const dropped = el("ul", { class: "typeddropped", role: "status" })

    // Whether the machine took the event: it drew or asked something.
    const stepped = (e: EditEvent): boolean => {
      const s: EditStep = JSON.parse(machine.step(JSON.stringify(e)))
      if (s.reading !== null) draw(s.reading)
      s.effects.forEach(perform)
      return s.reading !== null || s.effects.length > 0
    }
    // Every way into the machine, `free` swaps it for a no-op: a blur after the node left, a frame or an answer that
    // arrives late reach nothing.
    let send = stepped

    const perform = (f: EditEffect): void => {
      switch (f.type) {
        case "Frame":
          return void window.requestAnimationFrame(() => send({ type: "Framed" }))
        case "Ask":
          return void fx.ask(f.ask).then(answer => send({ type: "Answered", answer }))
        case "Place": {
          input.value = f.source
          input.setSelectionRange(f.caret, f.caret)
          fit()
          const e = new Event("input", { bubbles: true })
          placed.add(e)
          return void input.dispatchEvent(e)
        }
        case "Preview":
          return void showPreview(f.html)
      }
    }

    const fit = (): void => {
      input.style.height = "auto"
      input.style.height = `${input.scrollHeight}px`
    }

    const draw = (now: EditReading): void => {
      shade.replaceChildren(
        ...now.runs.map(x => el("span", { class: [x.tag ?? "", x.marked ? "typedmark" : ""].join(" ").trim() || null }, x.text)),
        // A <pre> swallows a final newline; one more keeps the last line's height.
        "\n",
      )
      problems.replaceChildren(...now.problems.map(p => el("li", null, p)))
      dropped.replaceChildren(...now.dropped.map(p => el("li", null, p)))
      menu.hidden = now.menu === null
      menu.replaceChildren(
        ...(now.menu?.items ?? []).map((i, n) =>
          el(
            "li",
            {
              role: "option",
              "aria-selected": n === now.menu?.chosen ? "true" : "false",
              onpointerdown: (e: Event) => (e.preventDefault(), send({ type: "Picked", item: n, caret: input.selectionStart })),
            },
            el("code", null, i.label),
            i.detail === null ? null : el("span", { class: "meta" }, ` ${i.detail}`),
          ),
        ),
      )
      hint.textContent = now.hover
      preview.classList.toggle("stale", now.stale)
    }

    const showPreview = async (html: string): Promise<void> => {
      previewed = html
      const out = checked(html, await fx.tripwire())
      if (previewed !== html) return
      preview.replaceChildren(...(out.type === "Elements" ? out.elements : [el("p", { class: "problem" }, out.reason)]))
    }

    input.addEventListener("input", e => {
      if (placed.has(e)) return
      send({ type: "Input", source: input.value, caret: input.selectionStart })
      fit()
    })
    input.addEventListener("keydown", (e: KeyboardEvent) => {
      const key = keyOf(e)
      if (key !== null && send({ type: "Key", key, caret: input.selectionStart })) e.preventDefault()
    })
    input.addEventListener("click", () => send({ type: "Clicked", caret: input.selectionStart }))
    input.addEventListener("keyup", (e: KeyboardEvent) => void (e.key.startsWith("Arrow") ? send({ type: "Arrowed", caret: input.selectionStart }) : undefined))
    input.addEventListener("blur", () => send({ type: "Blurred" }))

    draw(JSON.parse(machine.reading()))
    const node = el("div", { class: "typed" }, el("div", { class: "typedfield" }, shade, input), menu, hint, problems, preview, dropped)
    return {
      node,
      paint: v => {
        if (input.value !== v) input.value = v
        if (send({ type: "Opened", source: v })) window.requestAnimationFrame(fit)
      },
      free: () => {
        send = () => false
        machine.free()
      },
    }
  }
}
export default editor
