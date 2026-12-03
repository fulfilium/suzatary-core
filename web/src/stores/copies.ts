// The names of the copies the device keeps, as a reading's rows name them: a store's log, and a chain's beside it under
// a name no store has.

import excluded from "./excluded"
import type replicasync from "../prodrome/replicasync"
import http from "../wire/http"

export namespace copies {
  export const chain = (chain: string): string => `chain/${chain}`

  // A store's copy on the device, under a key no chain can be named.
  export const kept = (name: string): string => `store/${name}`

  // A copy that does not read is said, with its own reset, never passed over.
  export const unread = (name: string, why: string | null): excluded.Told =>
    excluded.told(excluded.NONE, [], why === null ? [] : [{ type: "Unread", chain: kept(name), why }])

  // A part of a copy that did not read and was set aside (`what`), said with the reset that removes it: the store works
  // without it.
  export const aside = (name: string, what: string | null): excluded.Told =>
    excluded.told(excluded.NONE, [], what === null ? [] : [{ type: "Aside", chain: kept(name), what }])

  // The box's own copy of a store that is not closed under its parents, held unchanged and not taken again for that.
  export const open = (name: string, why: string | null): excluded.Told =>
    excluded.told(excluded.NONE, [], why === null ? [] : [{ type: "Word", chain: kept(name), why }])

  // How the replica of the store `name` is heard in this application's words: what it says of its copy, as what a
  // reading of it leaves out by reader, and an answer this build cannot read, which offers a newer build.
  export const words = (name: string, tell: (reader: string, left: excluded.Told) => void): Pick<replicasync.Effects, "told" | "unread"> => ({
    told: t => told(name, tell, t),
    unread: why => void http.misread(`the box's answer to a pull of ${name}`, why),
  })

  const told = (name: string, tell: (reader: string, left: excluded.Told) => void, t: replicasync.Told): void => {
    const k = kept(name)
    switch (t.type) {
      case "Unread":
        return tell(`row/${k}`, unread(name, t.why))
      case "Aside":
        return tell(`aside/${k}`, aside(name, t.what))
      case "Row":
        return tell(`${t.row}/${k}`, excluded.told(excluded.NONE, [], t.why === null ? [] : [{ type: "Word", chain: k, why: t.why }]))
      case "Epoch":
        return tell(`epoch/${k}`, excluded.behind(k, t.wentBack))
      case "Open":
        return tell(`open/${k}`, open(name, "the box's copy of it is not closed under its parents, so this device holds it unchanged and does not take it again for that"))
    }
  }
}
export default copies
