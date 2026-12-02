// This tab's registers: a writer of its own, over this browser's storage, kept under this application's name.

import ui from "./ui"
import kv from "./kv"
import site from "./site"

export namespace tab {
  const replica = (): string =>
    typeof crypto !== "undefined" && "randomUUID" in crypto ? crypto.randomUUID() : `${Date.now().toString(36)}${Math.random().toString(36).slice(2)}`

  // A name holds no "/", so a stored key is the slot after the prefix `suzatary.ui.` and reads back as one.
  export const registers: ui.Ui = ui.over(`${site.manifest.name}.ui.`, kv.local, replica())
  export const cell = <A>(kind: ui.Kind<A>, key = ""): ui.Cell<A> => registers.cell(kind, key)

  // Another tab's write lands as a storage event; this tab reads the joined set when asked.
  export const install = (): void => window.addEventListener("storage", e => registers.heard(e.key))
}
export default tab
