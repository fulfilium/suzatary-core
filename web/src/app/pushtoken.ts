// What the Android app says of this phone: whether it allows notifications, and its push token. The app holds no device
// key, so the page hands the token to the box, signed.

import type { PhoneApp } from "../wire/generated/pages"
import kv from "./kv"
import portal from "./portal"

export namespace pushtoken {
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

  const digest = async (token: string): Promise<string> => {
    const hashed = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(token.trim()))
    return Array.from(new Uint8Array(hashed), b => b.toString(16).padStart(2, "0")).join("")
  }

  // What the page's reading takes: the token only as its digest, which is what the box's overview holds.
  export const app = async (told: Told | null, shell: portal.Shell): Promise<PhoneApp> => {
    if (shell !== "App") return { type: shell }
    if (told === null) return { type: "Unheard" }
    if (told.type !== "Allowed") return { type: told.type }
    return told.token === null ? { type: "Tokenless" } : { type: "Holding", digest: await digest(told.token) }
  }

  let last: Told | null = null
  const watchers = new Set<() => void>()

  export const told = (): Told | null => last
  export const watch = (changed: () => void): (() => void) => {
    watchers.add(changed)
    return () => void watchers.delete(changed)
  }

  export const session: kv.Kv = kv.over(() => window.sessionStorage)

  // In the boot script: the app speaks when the page loads, which can be before the app's module is imported.
  export const hold = (held: kv.Kv = session): void =>
    window.addEventListener("message", (e: MessageEvent) => {
      if (typeof e.data === "string" && heard(e.data, portal.fromApp(e.source, e.origin)) !== null) held.set(HELD, e.data)
    })

  // The token is reported once in each load of the page, and again after a report that failed.
  export const install = (report: (token: string) => Promise<unknown>, held: kv.Kv = session): void => {
    let reported: string | null = null
    const take = (next: Told | null): void => {
      if (next === null) return
      last = next
      watchers.forEach(changed => changed())
      const token = next.token
      if (token === null || token === reported) return
      reported = token
      void report(token).catch(() => {
        reported = null
      })
    }
    take(heard(held.get(HELD), true))
    window.addEventListener("message", (e: MessageEvent) => take(heard(e.data, portal.fromApp(e.source, e.origin))))
  }
}
export default pushtoken
