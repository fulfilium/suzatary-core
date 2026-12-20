
/** Every row of every store of the database `name` but those `but` names, as one string: what the device holds of it. */
export const held = (name: string, but: readonly string[] = []): string => `new Promise((ok, no) => {
  const r = indexedDB.open(${JSON.stringify(name)})
  r.onerror = () => no(String(r.error))
  r.onsuccess = () => {
    const db = r.result
    const stores = [...db.objectStoreNames].filter((s) => !${JSON.stringify(but)}.includes(s))
    if (stores.length === 0) return (db.close(), ok("{}"))
    const tx = db.transaction(stores, "readonly")
    const out = {}
    let left = stores.length
    for (const s of stores) {
      const keys = tx.objectStore(s).getAllKeys()
      const values = tx.objectStore(s).getAll()
      values.onsuccess = () => {
        out[s] = keys.result.map((k, i) => [k, values.result[i]])
        if (--left === 0) (db.close(), ok(JSON.stringify(out)))
      }
    }
  }
})`

/** The rows of the store `store` of the database `name`, `[key, value]` each. */
export const rowsOf = (name: string, store: string): string =>
  `${held(name)}.then((all) => JSON.parse(all)[${JSON.stringify(store)}] ?? [])`

/** The names of the lines the box holds for the conversations `ids`. */
export const linesOf = (ids: readonly string[]): string =>
  `fetch("/api/stores/lines/skeleton").then((r) => r.json()).then((a) => a.nodes.filter((n) => n.header.node === "line" && ${JSON.stringify(ids)}.includes(n.header.conversation)).map((n) => n.hash))`

/** Whether the device holds every line the box names for the conversations `ids`, and at least one: the worker keeps them after the page is drawn. */
export const linesHeld = (ids: readonly string[]): string =>
  `Promise.all([${linesOf(ids)}, ${rowsOf("suzatary", "content")}.then((rows) => rows.map(([k]) => k))]).then(([lines, held]) => lines.length > 0 && lines.every((h) => held.includes(h)))`
