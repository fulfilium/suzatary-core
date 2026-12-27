// What the Android app says of this phone: whether it allows notifications, and what Google answered the app that asked
// for a push token. The app holds no device key, so the page hands the token to the box, signed.

import source from "../algebra/source"
import { sha256Hex } from "../prodrome/hash"
import d from "../wire/decoder"
import type { PhoneApp, Said } from "../wire/generated/wire"
import kv from "./kv"
import portal from "./portal"

export namespace pushtoken {
  const KEY = "suzatary.pushtoken.keyed"
  const HELD = "suzatary.pushtoken.held"

  // `Push.told` in the app. `e` is why Google gave none, in its own word or the app's.
  export type Token =
    | { readonly type: "Awaited" }
    | { readonly type: "Denied"; readonly e: string }
    | { readonly type: "Held"; readonly token: string }
  type Phone = { readonly allowed: boolean; readonly token: Token; readonly version: string | null }
  // An app that says it in another shape is `Outdated`.
  type Told = { readonly type: "Outdated" } | ({ readonly type: "Phone" } & Phone)

  const Phone: d.Decoder<Phone> = d.obj<Phone>({
    allowed: d.bool,
    version: d.optional(d.str),
    token: d.sum<Token, "type">("type", { Awaited: {}, Denied: { e: d.str }, Held: { token: d.str } }),
  })

  // The app posts its answers to a save too, which say nothing of the phone.
  export const heard = (data: unknown, app: boolean): Told | null => {
    const v = portal.said(data, app)
    if (v === null || "save" in v) return null
    const phone = Phone(v)
    return phone.type === "Val" ? { type: "Phone", ...phone.v } : { type: "Outdated" }
  }

  const held = (told: Told | null): string | null =>
    told?.type === "Phone" && told.token.type === "Held" ? told.token.token : null

  // As much of the app's own words as the box takes.
  const most = (text: string, n: number): string => [...text].slice(0, n).join("")

  // What the page's reading takes and the device's report says: the token only as its digest.
  export const app = async (told: Told | null, shell: portal.Shell): Promise<PhoneApp> => {
    if (shell !== "App") return { type: shell }
    if (told === null) return { type: "Unheard" }
    if (told.type === "Outdated") return told
    const { token } = told
    const said: Said = !told.allowed
      ? { type: "Refused" }
      : token.type === "Held"
        ? { type: "Holding", digest: await sha256Hex(token.token.trim()) }
        : token.type === "Denied"
          ? { type: "Denied", e: most(token.e, 300) }
          : token
    return { type: "Spoke", version: told.version === null ? null : most(told.version, 40), said }
  }

  // What the app last said; a message that says nothing of the phone leaves it.
  export const told = source.create<Told | null, Told | null>(null, (last, next) => next ?? last)

  const session: kv.Kv = kv.over(() => window.sessionStorage)

  // In the boot script: the app speaks when the page loads, which can be before the app's module is imported.
  export const hold = (kept: kv.Kv = session): void =>
    window.addEventListener("message", (e: MessageEvent) => {
      if (typeof e.data === "string" && heard(e.data, portal.fromApp(e.source, e.origin)) !== null) kept.set(HELD, e.data)
    })

  let send: (token: string) => Promise<void> = () => Promise.resolve()

  // The person's tap: the token the app last told is reported again.
  export const again = (): Promise<void> => {
    const token = held(told.state())
    return token === null ? Promise.resolve() : send(token)
  }

  // By itself the page reports only a token other than the one it last reported, since each report stays in the asks
  // store for ever. It remembers a token once the report is kept. A report asks as the tab's writer, which the tab may
  // learn after the app has told the token, so it looks again when the actor moves.
  export const install = (
    report: (token: string) => Promise<unknown>,
    actorMoves: (heard: () => void) => unknown,
    store: kv.Kv = kv.local,
    kept: kv.Kv = session,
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
      const token = held(next)
      if (token !== null && token !== reported) void send(token).catch(() => {})
    }
    take(heard(kept.get(HELD), true))
    actorMoves(() => take(told.state()))
    window.addEventListener("message", (e: MessageEvent) => take(heard(e.data, portal.fromApp(e.source, e.origin))))
  }
}
export default pushtoken
