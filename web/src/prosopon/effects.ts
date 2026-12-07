// The effects of `prosopon::Effect` that the browser performs the same way for any application, as the handlers
// `host.mount` takes: an application spreads `performs(ports)` into its table and adds the rest, which name its own
// registers, address and tiles, and the cases of its own effect sum.

import type { Effect, Input } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import type host from "./host"
import scroll from "./scroll"

export namespace effects {
  type Common = Effect<Handle, never>
  export type Performed = "Get" | "Post" | "Timer" | "Focus" | "Scroll" | "Copy" | "Toast" | "Offer" | "Mark"

  // The input a handler sends: the answer to its effect's ask.
  export type Answering = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Answered" }>

  export type Action = { readonly label: string; readonly onClick: () => void }

  // What the application gives the handlers: the box it asks, the notices it draws, and how long one that offers a button
  // stays (ms).
  export type Ports = {
    readonly read: (path: string) => Promise<Answer>
    readonly post: (path: string, body: unknown) => Promise<Answer>
    readonly toast: (words: string, action: Action | undefined, within: HTMLElement) => void
    readonly offered: number
  }

  const utf8 = new TextEncoder()

  // A value as the answer of an ask that was done.
  export const done = (value: unknown): Answer => ({ type: "Done", body: utf8.encode(JSON.stringify(value)) })

  // The answer to `ask`, sent to the program, and told to the host as sent.
  export const answered =
    <X>(at: host.At<Answering, X>, ask: Handle) =>
    (answer: Answer): void => {
      at.send({ type: "Answered", ask, answer })
      at.answered()
    }

  export const performs = <X extends { readonly box: () => Element }>(ports: Ports): Pick<host.Handlers<Answering, Common, X>, Performed> => ({
    Get: (e, at) => void ports.read(e.path).then(answered(at, e.ask)),
    Post: (e, at) => void ports.post(e.path, e.body).then(answered(at, e.ask)),
    Timer: (e, at) => at.later(e.after, () => answered(at, e.ask)(done(Date.now()))),
    Focus: (e, at) => {
      const target = at.field(e.field)
      const busy = document.activeElement
      if (!(target instanceof HTMLElement)) return
      if (busy !== target && (busy instanceof HTMLInputElement || busy instanceof HTMLTextAreaElement)) return
      target.focus()
      // A field takes the caret at the end of its words; anything else is brought into sight.
      if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return target.setSelectionRange(target.value.length, target.value.length)
      return target.scrollIntoView({ block: "nearest" })
    },
    Scroll: (e, at) => (e.to.type === "Keep" ? undefined : scroll.move(at.around.box(), at.root, e.to)),
    Copy: (e, at) =>
      void navigator.clipboard.writeText(e.text).then(
        () => ports.toast("Copied", undefined, at.root),
        (x: unknown) => ports.toast(x instanceof Error ? x.message : String(x), undefined, at.root),
      ),
    Toast: (e, at) => ports.toast(e.words, undefined, at.root),
    Offer: (e, at) => {
      at.lived("Offered")
      setTimeout(() => (at.unasked(e.ask), at.lived("Expired")), ports.offered)
      return ports.toast(e.words, { label: e.label, onClick: () => answered(at, e.ask)(done(null)) }, at.root)
    },
    Mark: e => void requestAnimationFrame(() => (performance.clearMarks(e.name), performance.mark(e.name))),
  })
}
export default effects
