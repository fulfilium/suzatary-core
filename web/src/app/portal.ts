// The Android shell and this page. The shell keeps this device's screenshot setting and says it in the message it posts
// to the page (`MainActivity.tell`); the page asks for a change through the one method the shell binds. A browser, and a
// shell built before the setting, say nothing, so the page holds `Browser` and shows no switch.

import pushtoken from "./pushtoken"
import type { Portal, Screenshots } from "../wire/generated/pages"
import kv from "./kv"

export namespace portal {
  // The name the shell binds in the page; its one method takes a boolean (`MainActivity.Bridge`).
  export const BRIDGE = "SuzataryShell"

  export const browser: Portal = { type: "Browser" }

  export const heard = (data: unknown, app: boolean): Portal => {
    const said = pushtoken.said(data, app)
    const screenshots = said !== null && "screenshots" in said ? said.screenshots : null
    return typeof screenshots === "boolean" ? { type: "Shell", screenshots: screenshots ? "allowed" : "blocked" } : browser
  }

  let current: Portal = browser
  const hearers = new Set<() => void>()

  export const now = (): Portal => current
  export const hear = (heard: () => void): (() => void) => {
    hearers.add(heard)
    return () => void hearers.delete(heard)
  }

  // The shell may have spoken before this module ran (`pushtoken.hold`), so the first reading is what it last held.
  export const install = (held: kv.Kv = pushtoken.session): void => {
    current = heard(held.get(pushtoken.HELD), true)
    window.addEventListener("message", (e: MessageEvent) => {
      const said = heard(e.data, pushtoken.fromApp(e.source, e.origin))
      if (said.type === "Browser") return
      current = said
      hearers.forEach(f => f())
    })
  }

  // Asks the shell to apply the setting, which then says the setting it holds; nothing here keeps a copy.
  export const ask = (to: Screenshots, page: object = window): void => {
    const bridge: unknown = Reflect.get(page, BRIDGE)
    if (typeof bridge === "object" && bridge !== null && "allowScreenshots" in bridge && typeof bridge.allowScreenshots === "function")
      Reflect.apply(bridge.allowScreenshots, bridge, [to === "allowed"])
  }
}
export default portal
