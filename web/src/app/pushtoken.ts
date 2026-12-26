// The Android portal's push token: its native code holds no key, so it hands the token to this page, which asks the box to keep it, signed.

import clock from "../algebra/clock"
import kv from "./kv"
import portal from "./portal"

export namespace pushtoken {
  export type Kept = { type: "None" } | { type: "Reported"; token: string; at: number }

  export const FRESH_MS = 7 * 24 * 60 * 60 * 1000
  // Named for the box's device log that keeps each token beside the key that registered it, so a page that reported
  // under the old name reports again.
  export const KEY = "suzatary.pushtoken.keyed"
  export const HELD = "suzatary.pushtoken.held"
  export const MOST = 4096

  export const none: Kept = { type: "None" }

  // The token a message from the app carries, or null.
  export const heard = (data: unknown, app: boolean): string | null => {
    const v = portal.said(data, app)
    const token = v !== null && "pushToken" in v ? v.pushToken : null
    return typeof token === "string" && token.length > 0 && token.length <= MOST ? token : null
  }

  export const due = (kept: Kept, token: string, now: number): boolean =>
    kept.type === "None" || kept.token !== token || clock.due(kept.at, now, FRESH_MS)

  export const read = (raw: string | null): Kept => {
    const v = portal.json(raw)
    return typeof v === "object" && v !== null && "token" in v && "at" in v && typeof v.token === "string" && typeof v.at === "number"
      ? { type: "Reported", token: v.token, at: v.at }
      : none
  }

  export const print = (token: string, at: number): string => JSON.stringify({ token, at })

  export const session: kv.Kv = kv.over(() => window.sessionStorage)

  // In the boot script: the app hands the token when the page loads, which can be before the app's module is imported.
  export const hold = (held: kv.Kv = session): void =>
    window.addEventListener("message", (e: MessageEvent) => {
      // The app posts other answers too, and only the token waits for the module.
      if (typeof e.data === "string" && heard(e.data, portal.fromApp(e.source, e.origin)) !== null) held.set(HELD, e.data)
    })

  export const install = (report: (token: string) => Promise<unknown>, store: kv.Kv = kv.local, held: kv.Kv = session, now: () => number = Date.now): void => {
    const take = (token: string | null): void => {
      if (token === null || !due(read(store.get(KEY)), token, now())) return
      void report(token).then(
        () => store.set(KEY, print(token, now())),
        () => undefined,
      )
    }
    const waiting = held.get(HELD)
    take(heard(waiting, true))
    window.addEventListener("message", (e: MessageEvent) => take(heard(e.data, portal.fromApp(e.source, e.origin))))
  }
}
export default pushtoken
