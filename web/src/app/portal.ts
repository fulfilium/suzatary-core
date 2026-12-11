// The Android shell and this page. A wipe asks the shell to forget what it holds, through the method the shell binds
// (`MainActivity.Bridge`). A browser, and a shell built before the method, bind nothing.

export namespace portal {
  // The name the shell binds in the page.
  export const BRIDGE = "SuzataryShell"

  // A wipe tells the shell to forget what it holds natively: the widget's rows, the push token, the kept box and the
  // WebView's storage. The tailnet identity stays, so a node the box refuses stays refused.
  export const forget = (page: object = window): void => {
    const bridge: unknown = Reflect.get(page, BRIDGE)
    if (typeof bridge !== "object" || bridge === null) return
    const f: unknown = Reflect.get(bridge, "forget")
    if (typeof f === "function") Reflect.apply(f, bridge, [])
  }
}
export default portal
