// The one door to the box: a GET or an act, and its answer decoded or refused.

import type d from "./decoder"
import lo from "../algebra/lo"
import source from "../algebra/source"
import payload from "./generated/payload"
import lease from "../app/lease"
import inflight from "../app/inflight"
import wait from "./wait"
import text from "./text"
import effects from "../prosopon/effects"
import { measure } from "../prosopon/measure"
import writes from "../prosopon/writes"

export namespace http {
  // Why there is no answer to read, with the status that it came in.
  export class ApiError extends Error {
    readonly status: number
    constructor(message: string, status: number) {
      super(message)
      this.status = status
    }
  }

  // Whether the box may not have decided: no answer came, or a 5xx.
  export const unanswered = (e: unknown): boolean => !(e instanceof ApiError) || !effects.reached(e.status)

  // What a status means to the application that reads it: the box has moved past this build's contract (it performed
  // nothing, and the page offers the new build), a revoked key's request was refused, or an answer like any other.
  type Meaning = "Outdated" | "Revoked" | "Ordinary"

  // What a device shows of itself to sign a request, and the signature the application makes of it.
  type Signer = { readonly key: string; readonly sign: (name: string) => Promise<string> }
  // What a request carries: a JSON act as text, a put's file as its bytes. The box digests the bytes either way.
  export type Body = string | Uint8Array<ArrayBuffer>
  // A write: what it sends, and the body it signs.
  type Write = RequestInit & { readonly body: Body }
  type Signing = { readonly method: string; readonly path: string; readonly body: Body }
  type Signature = { readonly headers: Readonly<Record<string, string>>; readonly name: string; readonly at: string }

  // What the application says of the box it talks to.
  export type Dialect = {
    // The headers an act carries.
    readonly act: Readonly<Record<string, string>>
    // The header a read names this tab's writes in, and the one its answer names those its state holds in.
    readonly wrote: string
    readonly holds: string
    readonly meaning: (status: number) => Meaning
    // The words of an act the box refused as outdated.
    readonly outdated: string
    readonly signature: (by: Signer, request: Signing) => Promise<Signature>
    // Whether a resource's name is a call to the application's own API.
    readonly own: (resource: string) => boolean
    // Whether a request's timing is logged.
    readonly tracing: () => boolean
  }

  const PLAIN: Dialect = { act: {}, wrote: "X-Wrote", holds: "X-Holds", meaning: () => "Ordinary", outdated: "", signature: () => Promise.resolve({ headers: {}, name: "", at: "" }), own: () => false, tracing: () => false }
  let dialect: Dialect = PLAIN
  export const speak = (d: Dialect): void => {
    dialect = d
  }

  // A box this build may no longer read; one heard before anyone listens is kept.
  let unheard = false
  let stale = (): void => void (unheard = true)
  export const whenStale = (f: () => void): void => {
    stale = f
    if (unheard) f()
    unheard = false
  }

  export const actRequest = (body: unknown): Write => ({
    method: "POST",
    headers: { "content-type": "application/json", accept: "application/json", ...dialect.act },
    body: JSON.stringify(body),
  })

  // A file's bytes put under the name they hash to.
  const putRequest = (bytes: Uint8Array<ArrayBuffer>): Write => ({
    method: "PUT",
    headers: { "content-type": "application/octet-stream", accept: "application/json", ...dialect.act },
    body: bytes,
  })

  // The box's own sentence for a refusal, shown verbatim: it names the field that was wrong.
  const errorOf = (u: unknown): string | null => lo.withDefault(lo.map(payload.ErrorPayload(u), p => p.error), null)

  const OK = 200
  // An answer of a shape this build cannot read is the box's newer build: said, and an error to throw or keep.
  export const misread = (path: string, why: string): ApiError => {
    stale()
    return new ApiError(`${path} → unexpected shape (${why})`, OK)
  }

  const decoded = <A>(path: string, decoder: d.Decoder<A>, u: unknown): A => {
    const r = decoder(u)
    if (r.type === "Val") return r.v
    throw misread(path, r.e)
  }

  // Each read's last answer by path, with its tag (`serve::validated`): a 304 is that answer again, kept as text.
  export const KEPT = 24
  type Kept = { readonly tag: string; readonly text: string }
  const kept = new Map<string, Kept>()
  const keep = (path: string, k: Kept): void => {
    kept.delete(path)
    kept.set(path, k)
    for (const old of kept.keys()) if (kept.size > KEPT) kept.delete(old)
  }
  // Every answer kept, as text: what a read of this module's memory finds.
  export const keptTexts = (): readonly string[] => [...kept.values()].map(k => k.text)

  // A read's answer that carries the keys of locked words is never kept: they would outlive their erasure.
  type Keeping = "Kept" | "Never"

  // "h2", "http/1.1", or "".
  const protocol = (): string => {
    const entries = typeof performance === "undefined" ? [] : performance.getEntriesByType("resource")
    for (let i = entries.length - 1; i >= 0; i -= 1) {
      const e = entries[i]
      if (e !== undefined && dialect.own(e.name) && "nextHopProtocol" in e && typeof e.nextHopProtocol === "string" && e.nextHopProtocol !== "") return e.nextHopProtocol
    }
    return ""
  }
  // How many answers a caller keeps out at once: over HTTP/1.1 a browser opens at most six connections to a host and a
  // page holds some open for streams; over HTTP/2 and 3 one connection carries every request. A protocol the browser
  // has not said is read as HTTP/1.1.
  export type AtOnce = { readonly h1: number; readonly multiplexed: number }
  export const atOnce = (bound: AtOnce, said: string = protocol()): number => (said === "h2" || said === "h3" ? bound.multiplexed : bound.h1)
  // A store's content answers. Over HTTP/1.1 a page holds three connections open for streams (its chain's, the stores', a
  // conversation's) and a pull piece may hold one more, so one answer is out at a time and a connection stays free for
  // every other request.
  export const CONTENT: AtOnce = { h1: 1, multiplexed: 4 }
  const NOT_MODIFIED = 304

  const names = (header: string | null): readonly string[] => (header ?? "").split(",").filter(n => n !== "")

  // An answer's body, and which of this tab's writes the state it was read at holds.
  type Answer = { readonly text: string; readonly holds: readonly string[] }
  type Read = { readonly text: text.Text<unknown>; readonly holds: readonly string[] }

  export type Bound = { readonly type: "Wall" } | { readonly type: "Silence"; readonly ms: number }
  export const WALL: Bound = { type: "Wall" }

  // A signal that aborts after `ms` with nothing heard, failing the read in those words; each `heard` starts the count again.
  const silence = (path: string, ms: number): { readonly signal: AbortSignal; readonly heard: () => void; readonly done: () => void } => {
    const c = new AbortController()
    let t: ReturnType<typeof setTimeout> | undefined
    const heard = (): void => {
      clearTimeout(t)
      t = setTimeout(() => c.abort(new wait.Unreached(`${path}: nothing arrived from the box for ${ms / 1000} s`)), ms)
    }
    heard()
    return { signal: c.signal, heard, done: () => clearTimeout(t) }
  }

  // Each piece counts as heard.
  const textOf = async (response: Response, signal: AbortSignal, heard: () => void): Promise<string> => {
    const body = response.body
    if (body === null) return response.text()
    const reader = body.getReader()
    const stop = (): void => void reader.cancel(signal.reason).catch(() => undefined)
    if (signal.aborted) stop()
    signal.addEventListener("abort", stop, { once: true })
    const decoder = new TextDecoder()
    let text = ""
    try {
      for (;;) {
        const piece = await reader.read()
        if (signal.aborted) throw signal.reason
        if (piece.done) return text + decoder.decode()
        heard()
        text += decoder.decode(piece.value, { stream: true })
      }
    } finally {
      signal.removeEventListener("abort", stop)
    }
  }

  const answer = async (path: string, signal: AbortSignal): Promise<[Response, Kept | undefined]> => {
    const had = kept.get(path)
    const [init] = await signed(path, {
      method: "GET",
      headers: { accept: "application/json", ...(had === undefined ? {} : { "if-none-match": had.tag }), ...(writes.recent().length === 0 ? {} : { [dialect.wrote]: writes.recent().join(",") }) },
      signal,
    }, "")
    const sent = Date.now()
    const response = await fetch(path, init).catch(wait.waited(path))
    timed(response, sent)
    return [response, had]
  }

  // How many seconds this device's clock reads ahead of the box's (behind where negative), from the `Date` of the last
  // answer no cache can have served (`no-store`, the API's default) against the middle of its round trip; null before any.
  // An `immutable` answer may come from the browser's cache with the `Date` of its first fetch, so it tells no clock.
  let skew: number | null = null
  // Told when the reading moves by a minute or more: the bounds it is read against are minutes apart, and a corrected
  // clock moves it by far more, so a listener is not told of every answer.
  const SKEW_STEP_S = 60
  let told: number | null = null
  const clock = source.ears()
  export const heardClock = clock.hear
  const timed = (response: Response, sent: number): void => {
    const date = response.headers.get("date")
    const box = date === null ? NaN : Date.parse(date)
    if (Number.isNaN(box) || !(response.headers.get("cache-control") ?? "").includes("no-store")) return
    skew = Math.round(((sent + Date.now()) / 2 - box) / 1000)
    if (told !== null && Math.abs(skew - told) < SKEW_STEP_S) return
    told = skew
    clock.tell()
  }
  export const ahead = (): number | null => skew

  // A read is signed too, so a device whose key was revoked is told to wipe itself however it next asks.
  const parsed = <A>(path: string, decoder: d.Decoder<A>, t: string): A => {
    const start = performance.now()
    const a = decoded(path, decoder, JSON.parse(t))
    measure("http:decode", start, { path: path.split("?")[0], bytes: t.length })
    return a
  }

  export const get = <A>(path: string, decoder: d.Decoder<A>, bound: Bound = WALL, keeping: Keeping = "Kept"): Promise<A> =>
    body(path, bound, keeping).then(a => parsed(path, decoder, a.text))

  export type Early = { readonly bytes: Uint8Array; readonly tag: string | null }

  // A read the decoder has accepted, handed on as the bytes the box sent. An `early` body stands for the first read, and
  // its tag is sent with the next.
  export const checked = async <A>(path: string, decoder: d.Decoder<A>, early: Early | null): Promise<text.Text<A>> => {
    if (early === null) {
      const { text: t } = await body(path, WALL, "Kept")
      parsed(path, decoder, t)
      return text.said(t)
    }
    const t = new TextDecoder().decode(early.bytes)
    parsed(path, decoder, t)
    if (early.tag !== null) keep(path, { tag: early.tag, text: t })
    return text.of(early.bytes)
  }

  // The box's body as it came, for a reader that parses it itself.
  export const read = (path: string, bound: Bound = WALL, keeping: Keeping = "Kept"): Promise<Read> =>
    body(path, bound, keeping).then(a => ({ text: text.said(a.text), holds: a.holds }))

  // The box's body as text, for the core to read.
  export const raw = (path: string, bound: Bound = WALL, keeping: Keeping = "Kept"): Promise<string> => body(path, bound, keeping).then(a => a.text)

  const body = async (path: string, bound: Bound, keeping: Keeping): Promise<Answer> => {
    const timer = bound.type === "Wall" ? { signal: AbortSignal.timeout(wait.MS), heard: () => undefined, done: () => undefined } : silence(path, bound.ms)
    try {
      const [response, had] = await answer(path, timer.signal)
      meant(response.status)
      if (response.ok || response.status === NOT_MODIFIED) lease.heard()
      const holds = names(response.headers.get(dialect.holds))
      if (response.status === NOT_MODIFIED && had !== undefined) {
        keep(path, had)
        return { text: had.text, holds }
      }
      if (!response.ok) {
        const answer: unknown = await response.json().catch(() => null)
        throw new ApiError(errorOf(answer) ?? `${path} → HTTP ${response.status}`, response.status)
      }
      const got = await textOf(response, timer.signal, timer.heard).catch(wait.waited(path))
      const tag = response.headers.get("etag")
      if (tag === null || keeping === "Never") kept.delete(path)
      else keep(path, { tag, text: got })
      return { text: got, holds }
    } finally {
      timer.done()
    }
  }

  // What a write shows of this device (SPEC law 42): its key, and how it signs a request's name; nothing where it cannot.
  type Signs = () => Promise<Signer | null>

  let signs: Signs = () => Promise.resolve(null)
  export const signWith = (s: Signs): void => {
    signs = s
  }

  // A revoked key's request was refused; one heard before anyone listens is kept.
  let early = false
  let gone: () => void = () => {
    early = true
  }
  export const whenGone = (f: () => void): void => {
    gone = f
    if (early) f()
  }

  // The meaning of an answer's status, acted on: the box has moved past this build, or this device is revoked.
  const meant = (status: number): Meaning => {
    const m = dialect.meaning(status)
    switch (m) {
      case "Revoked":
        gone()
        break
      case "Outdated":
        stale()
        break
      case "Ordinary":
        break
    }
    return m
  }

  // Timed by stage, logged where the dialect says to.
  type Trace = { name: string; at: string; stages: [string, number][] }

  // Stamped now, so the box answers a resend of this very request from its record, and two asks made apart are two.
  const signed = async (path: string, init: RequestInit, body: Body): Promise<[RequestInit, Trace | null]> => {
    const started = performance.now()
    const by = await signs()
    if (by === null) return [init, null]
    const keyed = performance.now()
    const signature = await dialect.signature(by, { method: init.method ?? "GET", path, body })
    const stages: [string, number][] = [
      ["key", keyed - started],
      ["sign", performance.now() - keyed],
    ]
    return [{ ...init, headers: { ...init.headers, ...signature.headers } }, { name: signature.name.slice(0, 12), at: signature.at, stages }]
  }

  const said = (path: string, t: Trace | null, status: number, fetched: number): void => {
    if (t === null || !dialect.tracing()) return
    const stages = [...t.stages, ["fetch", fetched]].map(([s, ms]) => `${s}=${Math.round(Number(ms))}ms`).join(" ")
    console.debug(`request POST ${path} name=${t.name} at=${t.at} status=${status} ${stages}`)
  }

  // A post the browser still delivers once the page is gone (`keepalive`), within its 64 KiB for such requests: a larger
  // one goes as `acted` does, and what it carried is posted again at the next load.
  // Bounded like a read, so nothing waits on it for ever: an unanswered post goes with the next sync.
  export const handOver = <A>(path: string, body: unknown, decoder: d.Decoder<A>): Promise<A> =>
    inflight.held(acting(path, actRequest(body), wait.MS, "Outlives")).then(t => decoded(path, decoder, JSON.parse(t)))

  // The most bytes a post that outlives its page carries, under the browser's 64 KiB for every such post in flight.
  const OUTLIVES = 60_000

  // The box's answer as it came, for a reader that parses it itself.
  export const acted = (path: string, body: unknown, bound?: number): Promise<text.Text<unknown>> => inflight.held(acting(path, actRequest(body), bound, "Page")).then(text.said)

  // The box's answer to a file put at `path`, which names the file by its hash.
  export const put = (path: string, bytes: Uint8Array<ArrayBuffer>, bound?: number): Promise<text.Text<unknown>> => inflight.held(acting(path, putRequest(bytes), bound, "Page")).then(text.said)

  // A refusal's body, whose error the box words, or null where it is not JSON.
  const parsedOrNull = (body: string): unknown => {
    try {
      return JSON.parse(body)
    } catch {
      return null
    }
  }

  // An exchange of letters with the box, for a reader that tells a refusal and a box out of reach apart itself. A
  // refusal's body is its words alone.
  export const answered = async (path: string, request: { readonly type: "Reads" } | { readonly type: "Posts"; readonly body: string }, signal: AbortSignal): Promise<Response> => {
    const [init] = request.type === "Reads" ? await signed(path, { headers: { accept: "application/json" } }, "") : await signed(path, { ...actRequest(null), body: request.body }, request.body)
    const response = await fetch(path, { ...init, signal })
    if (response.ok) return response
    const words = meant(response.status) === "Outdated" ? dialect.outdated : errorOf(parsedOrNull(await response.text()))
    return new Response(words ?? `${path} → HTTP ${response.status}`, { status: response.status })
  }

  const acting = async (path: string, request: Write, bound: number | undefined, lives: "Page" | "Outlives"): Promise<string> => {
    const keepalive = lives === "Outlives" && typeof request.body === "string" && request.body.length <= OUTLIVES
    const [init, trace] = await signed(path, { ...request, keepalive }, request.body)
    const [sent, at] = [performance.now(), Date.now()]
    const response = await fetch(path, { ...init, signal: bound === undefined ? null : AbortSignal.timeout(bound) }).catch((e: unknown) => {
      said(path, trace, 0, performance.now() - sent)
      return wait.waited(path)(e)
    })
    timed(response, at)
    said(path, trace, response.status, performance.now() - sent)
    const answer = await response.text().catch(() => "null")
    // In the page's words, not the box's: the act can be sent again from the build the Reload loads.
    if (meant(response.status) === "Outdated") throw new ApiError(dialect.outdated, response.status)
    if (!response.ok) throw new ApiError(errorOf(parsedOrNull(answer)) ?? `${path} → HTTP ${response.status}`, response.status)
    return answer
  }
}
export default http
