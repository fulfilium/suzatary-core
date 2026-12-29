// The tab's side of the core's worker: a question by message, with its answer as a promise. Nothing here reads a store.

import { instantiate } from "./core"
import type { Core } from "./core"
import lo from "../algebra/lo"
import once from "../algebra/once"
import type questions from "./questions"
import type inboxthread from "./inboxthread"
import type sources from "../prosopon/sources"
import thread from "../prosopon/thread"
import type { Given } from "../wire/generated/prosopon"
import lanes from "../prodrome/lanes"
import writes from "../prosopon/writes"
import type { UnsentRead } from "../wire/generated/pages"
import type { At } from "../wire/generated/viewtree"

export namespace remote {
  // `named` is this tab's writes known before the store was read: it only grows, so it held them, and those it lists as waiting.
  // The state a store was read at: a write that neither waits nor was refused is one the box took.
  export const writesAt = (named: readonly string[], waiting: readonly string[], refused: readonly string[]): At => ({ read: { tab: [...named, ...waiting] }, waiting: [...waiting], refused: [...refused] })

  // The state the unsent writes `u` were read at: what the worker held when it was asked, and what `u` itself says waits or was
  // refused since.
  export const readAt = ({ read, waiting, refused }: At, u: UnsentRead): At =>
    writesAt(read["tab"] ?? [], [...waiting, ...u.acts.map(a => a.name)], [...refused, ...u.refused.map(r => r.name)])

  // An answer beside the state it was read at.
  export type Stood<V> = { readonly v: V; readonly at: At }
  export const restood = <A, B>(s: Stood<A>, f: (a: A) => B): Stood<B> => ({ v: f(s.v), at: s.at })

  export type Remote = {
    readonly ask: <K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane) => Promise<questions.Answer<K>>
    readonly stood: <K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane) => Promise<Stood<questions.Answer<K>>>
    // The worker's compiled core module, or why there is none.
    readonly module: () => Promise<WebAssembly.Module>
  }

  // Who hears what the worker says unasked; one hearer, the page's shell, set before the worker starts.
  let hearer: (s: questions.Said) => void = () => {}
  export const hear = (f: (s: questions.Said) => void): void => {
    hearer = f
  }

  // `broken` is said once the worker is gone (its script did not load, or it threw outside a question): every question
  // waiting and every one after fails with why, rather than waiting on an answer that will not come.
  export const over = (port: questions.Port<questions.Out, questions.In>, broken: (fail: (why: string) => void) => void = () => {}): Remote => {
    const waiting = new Map<number, { ok: (v: questions.Answer<questions.Kind>, outstanding: questions.Outstanding) => void; no: (e: Error) => void }>()
    let gone: string | null = null
    let hand: (m: lo.Settled<WebAssembly.Module>) => void = () => {}
    const handed = new Promise<lo.Settled<WebAssembly.Module>>(done => (hand = done))
    broken(why => {
      gone = why
      for (const w of waiting.values()) w.no(new Error(why))
      waiting.clear()
      hand(lo.error(why))
    })
    let n = 0
    port.addEventListener("message", e => {
      if ("said" in e.data) return hearer(e.data.said)
      if ("module" in e.data) return hand(e.data.module)
      const { id, answer, outstanding } = e.data
      const w = waiting.get(id)
      waiting.delete(id)
      if (answer.type === "Val") w?.ok(answer.v, outstanding)
      else w?.no(new Error(answer.e))
    })
    const stood = <K extends questions.Kind>(question: questions.Of<K>, lane: lanes.Lane): Promise<Stood<questions.Answer<K>>> =>
      new Promise((ok, no) => {
        if (gone !== null) return no(new Error(gone))
        const id = (n += 1)
        const named = writes.recent()
        // The worker answers question `id` with what that question's kind answers.
        waiting.set(id, { ok: (v, s) => ok({ v: v as questions.Answer<K>, at: writesAt(named, s.waiting, s.refused) }), no })
        port.postMessage({ id, lane, question })
      })
    const module = async (): Promise<WebAssembly.Module> => {
      const m = await handed
      if (m.type === "Val") return m.v
      throw new Error(m.e)
    }
    const ask = <K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane): Promise<questions.Answer<K>> => stood(q, lane).then(s => s.v)
    return { ask, stood, module }
  }

  // The tab's one worker, started by the first question.
  type Worked = Remote & { readonly worker: Worker }
  let started: Worked | null = null
  const worker = (): Worked => {
    if (started !== null) return started
    const w = new Worker(new URL("./prodromework.js", import.meta.url), { type: "module" })
    started = { worker: w, ...over(w, fail => w.addEventListener("error", e => fail(`the core's worker stopped: ${e.message}`))) }
    return started
  }

  // The tab's own core, instantiated from the module the worker compiled: the module is compiled once. Lazy, and the load
  // starts the worker; a failed load is not kept, so a retry retries.
  export const core: () => Promise<Core> = once.of(() => instantiate(worker().module())).get

  // Starts the tab's thread of the Inbox, which lives as long as the worker: a port into the worker, with the worker's
  // faults.
  export const inbox = (signs: inboxthread.Signs): sources.Holds<readonly Given[]> => {
    const { port1, port2 } = new MessageChannel()
    const runs: thread.Runs = Object.assign(port1, { terminate: () => port1.close(), onerror: null })
    const { worker: w } = worker()
    w.addEventListener("error", e => runs.onerror?.(e))
    w.postMessage({ inbox: port2, signs } satisfies questions.In, [port2])
    const asks = thread.over<readonly Given[]>(() => runs)
    // Told in a turn of its own. `sources.over` sets its next asking only once the answer is told, so a page that ends the
    // source as it hears the answer would leave that asking running, and with it the page.
    return (syncing, ask, send) => asks(syncing, ask, input => queueMicrotask(() => send(input)))
  }
  // The box has said who it is and who the person is.
  export const met = (inbox: inboxthread.Met): void => worker().worker.postMessage({ inbox } satisfies questions.In)

  export const ask = <K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane): Promise<questions.Answer<K>> => worker().ask(q, lane)
  export const stood = <K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane): Promise<Stood<questions.Answer<K>>> => worker().stood(q, lane)
}
export default remote
