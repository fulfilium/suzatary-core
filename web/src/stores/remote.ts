// The tab's side of the core's worker: a question by message, with its answer as a promise. Nothing here reads a store.

import { CoreError, instantiate } from "./core"
import type { Core } from "./core"
import lo from "../algebra/lo"
import once from "../algebra/once"
import type questions from "./questions"
import lanes from "../prodrome/lanes"

export namespace remote {
  export type Remote = {
    readonly ask: <K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane) => Promise<questions.Answer<K>>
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
  export const over = (port: questions.Port<questions.Out, questions.Asked>, broken: (fail: (why: string) => void) => void = () => {}): Remote => {
    const waiting = new Map<number, { ok: (v: questions.Answer<questions.Kind>) => void; no: (e: Error) => void }>()
    let gone: string | null = null
    let hand: (m: lo.Settled<WebAssembly.Module>) => void = () => {}
    const handed = new Promise<lo.Settled<WebAssembly.Module>>(done => (hand = done))
    broken(why => {
      gone = why
      for (const w of waiting.values()) w.no(new CoreError(why))
      waiting.clear()
      hand(lo.error(why))
    })
    let n = 0
    port.addEventListener("message", e => {
      if ("said" in e.data) return hearer(e.data.said)
      if ("module" in e.data) return hand(e.data.module)
      const { id, answer } = e.data
      const w = waiting.get(id)
      waiting.delete(id)
      if (answer.type === "Val") w?.ok(answer.v)
      else w?.no(new CoreError(answer.e))
    })
    const ask = <K extends questions.Kind>(question: questions.Of<K>, lane: lanes.Lane): Promise<questions.Answer<K>> =>
      new Promise((ok, no) => {
        if (gone !== null) return no(new CoreError(gone))
        const id = (n += 1)
        // The worker answers question `id` with what that question's kind answers.
        waiting.set(id, { ok: v => ok(v as questions.Answer<K>), no })
        port.postMessage({ id, lane, question })
      })
    const module = async (): Promise<WebAssembly.Module> => {
      const m = await handed
      if (m.type === "Val") return m.v
      throw new CoreError(m.e)
    }
    return { ask, module }
  }

  // The tab's one worker, started by the first question.
  let started: Remote | null = null
  const worker = (): Remote => {
    if (started !== null) return started
    const w = new Worker(new URL("./prodromework.js", import.meta.url), { type: "module" })
    started = over(w, fail => w.addEventListener("error", e => fail(`the core's worker stopped: ${e.message}`)))
    return started
  }

  // The tab's own core, instantiated from the module the worker compiled: the module is compiled once. Lazy, and the load
  // starts the worker; a failed load is not kept, so a retry retries.
  export const core: () => Promise<Core> = once.of(() => instantiate(worker().module())).get

  export const ask = <K extends questions.Kind>(q: questions.Of<K>, lane: lanes.Lane): Promise<questions.Answer<K>> => worker().ask(q, lane)
}
export default remote
