// The Android app and this page: what the page asks of it, through the object the app binds (`MainActivity.Bridge`),
// and what the app says back.

export namespace portal {
  export const BRIDGE = "SuzataryShell"
  // What the app adds to its user agent (`MainActivity.AGENT`), which an app too old to bind anything sends too.
  export const AGENT = "SuzataryPortal"

  // What became of a save, in the app's words (`MainActivity.Answer`).
  export type Answer = "saved" | "dismissed" | "failed"
  export type Download = { readonly name: string; readonly media: string; readonly base64: string }

  // Who can save a file here. An app built before `save`, or before the whole object, can only be updated.
  export type Saver =
    | { readonly type: "Browser" }
    | { readonly type: "Outdated" }
    | { readonly type: "App"; readonly save: (file: Download) => Promise<Answer> }

  const bound = (page: object): object | null => {
    const bridge: unknown = Reflect.get(page, BRIDGE)
    return typeof bridge === "object" ? bridge : null
  }

  // A shell built before the method binds no such name.
  export const forget = (page: object = window): void => {
    const bridge = bound(page)
    if (bridge === null) return
    const f: unknown = Reflect.get(bridge, "forget")
    if (typeof f === "function") Reflect.apply(f, bridge, [])
  }

  export const json = (raw: string | null): unknown => {
    try {
      return raw === null ? null : JSON.parse(raw)
    } catch {
      return null
    }
  }

  // What the app's postWebMessage gives: no source window and an empty origin. A window or a frame of a page has an origin.
  export const fromApp = (source: unknown, origin: string): boolean => source === null && origin === ""

  // What a message from the app says, or null: it posts one object each time.
  export const said = (data: unknown, app: boolean): object | null => {
    const v = !app || typeof data !== "string" ? null : json(data)
    return typeof v === "object" ? v : null
  }

  const answerTo = (id: string, e: MessageEvent): Answer | null => {
    const v = said(e.data, fromApp(e.source, e.origin))
    if (v === null || !("save" in v) || !("answer" in v) || v.save !== id) return null
    return v.answer === "saved" || v.answer === "dismissed" || v.answer === "failed" ? v.answer : null
  }

  // What holds this page. An app too old to bind anything says so by its user agent alone.
  export type Shell = "Browser" | "Outdated" | "App"
  export const shell = (page: object = window, agent: string = navigator.userAgent): Shell =>
    bound(page) !== null ? "App" : agent.split(" ").includes(AGENT) ? "Outdated" : "Browser"

  // Only an app that says whether it may notify draws the button, and each such app binds this method.
  export const openNotificationSettings = (page: object = window): void => {
    const bridge = bound(page)
    if (bridge === null) return
    const f: unknown = Reflect.get(bridge, "notificationSettings")
    if (typeof f === "function") Reflect.apply(f, bridge, [])
  }

  export const saver = (page: EventTarget = window, agent: string = navigator.userAgent): Saver => {
    const bridge = bound(page)
    if (bridge === null) return { type: shell(page, agent) === "Browser" ? "Browser" : "Outdated" }
    const f: unknown = Reflect.get(bridge, "save")
    if (typeof f !== "function") return { type: "Outdated" }
    return {
      type: "App",
      save: ({ name, media, base64 }) =>
        new Promise((answered) => {
          const id = crypto.randomUUID()
          const hear = (e: Event): void => {
            const answer = e instanceof MessageEvent ? answerTo(id, e) : null
            if (answer === null) return
            page.removeEventListener("message", hear)
            answered(answer)
          }
          page.addEventListener("message", hear)
          Reflect.apply(f, bridge, [id, name, media, base64])
        }),
    }
  }
}
export default portal
