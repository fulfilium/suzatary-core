// What the Android app says of this phone: whether it allows notifications, and its push token. The app holds no device
// key, so the page hands the token to the box, signed.

import source from "../algebra/source"
import { sha256Hex } from "../prodrome/hash"
import type { PhoneApp } from "../wire/generated/pages"
import kv from "./kv"
import portal from "./portal"

export namespace pushtoken {
  export const KEY = "suzatary.pushtoken.keyed"
  export const HELD = "suzatary.pushtoken.held"
  export const MOST = 4096

  // An app built before it said `allowed` is `Outdated`.
  export type Told = { readonly type: "Outdated" | "Refused" | "Allowed"; readonly token: string | null }

  // The app posts its answers to a save too, which say nothing of the phone.
  export const heard = (data: unknown, app: boolean): Told | null => {
    const v = portal.said(data, app)
    if (v === null || "save" in v) return null
    const held = "pushToken" in v ? v.pushToken : null
    const token = typeof held === "string" && held.length > 0 && held.length <= MOST ? held : null
    if (!("allowed" in v)) return { type: "Outdated", token }
    return typeof v.allowed === "boolean" ? { type: v.allowed ? "Allowed" : "Refused", token } : null
  }

  // What the page's reading takes: the token only as its digest, which is what the box's overview holds.
  export const app = async (told: Told | null, shell: portal.Shell): Promise<PhoneApp> => {
    if (shell !== "App") return { type: shell }
    if (told === null) return { type: "Unheard" }
    if (told.type !== "Allowed") return { type: told.type }
    return told.token === null ? { type: "Tokenless" } : { type: "Holding", digest: await sha256Hex(told.token.trim()) }
  }

  // What the app last said; a message that says nothing of the phone leaves it.
  export const told = source.create<Told | null, Told | null>(null, (last, next) => next ?? last)

  export const session: kv.Kv = kv.over(() => window.sessionStorage)

  // In the boot script: the app speaks when the page loads, which can be before the app's module is imported.
  export const hold = (held: kv.Kv = session): void =>
    window.addEventListener("message", (e: MessageEvent) => {
      if (typeof e.data === "string" && heard(e.data, portal.fromApp(e.source, e.origin)) !== null) held.set(HELD, e.data)
    })

  let send: (token: string) => Promise<void> = () => Promise.resolve()

  // The person's tap: the token the app last told is reported again.
  export const again = (): Promise<void> => {
    const token = told.state()?.token ?? null
    return token === null ? Promise.resolve() : send(token)
  }

  // By itself the page reports only a token other than the one it last reported, since each report stays in the asks
  // store for ever. It remembers a token once the report is kept. A report asks as the tab's writer, which the tab may
  // learn after the app has told the token, so it looks again when the actor moves.
  export const install = (
    report: (token: string) => Promise<unknown>,
    actorMoves: (heard: () => void) => unknown,
    store: kv.Kv = kv.local,
    held: kv.Kv = session,
  ): void => {
    let reported = store.get(KEY)
    send = async token => {
      reported = token
      try {
        await report(token)
      } catch (e) {
        reported = null
        throw e
      }
      store.set(KEY, token)
    }
    const take = (next: Told | null): void => {
      told.dispatch(next)
      const token = next?.token ?? null
      if (token !== null && token !== reported) void send(token).catch(() => {})
    }
    take(heard(held.get(HELD), true))
    actorMoves(() => take(told.state()))
    window.addEventListener("message", (e: MessageEvent) => take(heard(e.data, portal.fromApp(e.source, e.origin))))
  }
}
export default pushtoken
