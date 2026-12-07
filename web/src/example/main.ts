// The example application's page: the framework's host (`prosopon/host.ts`) over the example's program
// (`app/prosopon-example`) and the ports this page gives it. It reaches the framework alone (`test/framework.test.ts`).
//
// The program asks `/typeset/<count>` for its count as a block. No Typst compiler runs in this page, so the port answers
// with the count and its square as plain words in the answer's `html` field, which holds no markup, and the door places
// them as text. An application that typesets answers there with the compiler's HTML.

import host from "../prosopon/host"
import effects from "../prosopon/effects"
import painter from "../prosopon/painter"
import awaited from "../prosopon/awaited"
import { VERDICTS } from "../wire/generated/prosopon"
import type { Effect, Input } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import init, { ExamplePage } from "./example.js"

// The program's context holds nothing (`prosopon::Nothing`); `object` stands for it, as the generated `Nothing` admits no `type` tag.
type In = Input<object, Handle, Handle, Handle>
type Out = Effect<Handle, never>
type Around = { readonly box: () => Element }

const TYPESET = /^\/typeset\/(-?\d+)$/

// The words the host answers a block's ask with.
const typeset = (path: string): Answer => {
  const count = TYPESET.exec(path)?.[1]
  if (count === undefined) return { type: "Refused", status: 404, words: `no such path: ${path}` }
  const n = BigInt(count)
  return effects.done({ html: `${n} squared is ${n * n}` })
}

const toast = (words: string, action: effects.Action | undefined, within: HTMLElement): void => {
  const notice = document.createElement("div")
  notice.className = "toast"
  notice.setAttribute("role", "status")
  notice.append(words)
  if (action !== undefined) {
    const button = document.createElement("button")
    button.textContent = action.label
    button.onclick = () => (action.onClick(), notice.remove())
    notice.append(button)
  }
  within.append(notice)
  setTimeout(() => notice.remove(), 5000)
}

const ports: effects.Ports = {
  read: path => Promise.resolve(typeset(path)),
  post: path => Promise.resolve<Answer>({ type: "Refused", status: 404, words: `no such path: ${path}` }),
  toast,
  offered: 5000,
}

const blocks = awaited.kept()

// A block shows its words as text, never as markup.
const door: painter.Door = {
  plain: text => Object.assign(document.createElement("div"), { className: "block", textContent: text }),
  held: blocks.held,
  placed: (content, fallback) => Object.assign(document.createElement("div"), { className: "block", textContent: content === "" ? fallback : content }),
  owns: () => false,
}

// This page holds no question to ask again, no address and no tile, so an effect that names one is told to the reader.
const nowhere = (e: Out, at: host.At<In, Around>): void => ports.toast(`This page has no ${e.type}.`, undefined, at.root)

const handlers: host.Handlers<In, Out, Around> = {
  ...effects.performs<Around>(ports),
  Rendered: e => blocks.join(e.pairs),
  Again: nowhere,
  Go: nowhere,
  Leave: nowhere,
  Replace: nowhere,
  Back: nowhere,
  Release: nowhere,
}

await init({ module_or_path: new URL("./example_bg.wasm", import.meta.url) })

const root = document.getElementById("root")
if (root === null) throw new Error("the page has no #root")
const box = (): Element => document.scrollingElement ?? document.documentElement

host.mount<In, Out, Handle, never, Around>(
  {
    page: "example",
    flags: () => "{}",
    make: flags => new ExamplePage(flags),
    parts: { draw: () => document.createTextNode(""), gone: () => {}, refresh: () => false },
    door,
    layer: null,
    box,
    around: { box },
    standing: { shown: () => "Drawn", hear: () => () => {} },
    verdicts: VERDICTS,
    handlers,
    keeps: () => false,
    listen: () => () => {},
    surroundings: { input: () => ({ type: "Context" }), hear: [] },
    hid: () => {},
    showed: () => {},
    painted: () => {},
  },
  root,
)
