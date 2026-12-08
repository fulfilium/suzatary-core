// The files this device holds for the box until the box has them. A pick is kept here by the hash of its bytes, and a
// line that names it is handed over only after its put (`written`): content goes before the name that points at it.
// A row is the bytes and where they stand; the box holding them deletes the row, so no row is a file the box has.

import idb from "../app/idb"
import d from "../wire/decoder"
import http from "../wire/http"
import type text from "../wire/text"
import { UPLOADS } from "./objects"

export namespace uploads {
  // `Owed`: not put yet. `Withheld`: the box said it names an identity number and keeps it only in the owner's Drive, on
  // the owner's say.
  export type Standing = { readonly type: "Owed" } | { readonly type: "Withheld"; readonly why: string; readonly folder: string }

  type Row = { readonly bytes: Uint8Array; readonly standing: Standing }

  // What the box answers a put with (`Uploaded`).
  type Answer = { readonly kind: "kept" } | { readonly kind: "sensitive"; readonly why: string; readonly folder: string }
  const Answered = d.sum<Answer, "kind">("kind", { kept: {}, sensitive: { why: d.str, folder: d.str } })

  const STANDING = d.sum<Standing, "type">("type", { Owed: {}, Withheld: { why: d.str, folder: d.str } })
  const RowOf = d.obj<Row>({ bytes: d.bytes, standing: STANDING })

  // Every other context of the device is told a row moved, never which: it reads the rows itself.
  let made: BroadcastChannel | null | undefined
  const channel = (): BroadcastChannel | null => {
    if (made !== undefined) return made
    made = typeof BroadcastChannel === "undefined" || !idb.available() ? null : new BroadcastChannel("rows/uploads")
    if (made !== null && "unref" in made && typeof made.unref === "function") made.unref()
    return made
  }
  const heard = new Set<() => void>()
  const moved = (): void => {
    channel()?.postMessage(null)
    for (const f of heard) f()
  }

  // `f` run each time a row of the device moves, in this context or another.
  export const watch = (f: () => void): (() => void) => {
    heard.add(f)
    const c = channel()
    if (c !== null) c.onmessage = () => [...heard].forEach(g => g())
    return () => void heard.delete(f)
  }

  // A pick kept until the box has it. A row already held stands as it is: a withheld file stays withheld.
  export const hold = async (id: string, bytes: Uint8Array): Promise<void> => {
    await idb.within(UPLOADS, "readwrite", async s => {
      if ((await idb.done(s.get(id))) === undefined) await idb.done(s.put({ bytes, standing: { type: "Owed" } } satisfies Row, id))
    })
    moved()
  }

  export const release = async (id: string): Promise<void> => {
    await idb.within(UPLOADS, "readwrite", s => idb.done(s.delete(id)))
    moved()
  }

  // The row the box's answer to a put of `id` leaves: none where the box holds the file.
  const settled = async (id: string, said: text.Text<unknown>): Promise<void> => {
    const answer = Answered(JSON.parse(new TextDecoder().decode(said.bytes)))
    if (answer.type === "Error") throw new Error(`the box's answer to a put does not read (${answer.e})`)
    if (answer.v.kind === "kept") return release(id)
    const withheld: Standing = { type: "Withheld", why: answer.v.why, folder: answer.v.folder }
    await idb.within(UPLOADS, "readwrite", async s => {
      const row = await idb.done(s.get(id))
      const held = row === undefined ? null : RowOf(row)
      if (held !== null && held.type === "Val") await idb.done(s.put({ bytes: held.v.bytes, standing: withheld } satisfies Row, id))
    })
    moved()
  }

  const putting = new Map<string, Promise<void>>()

  // The put of the row `id` holds, once at a time here: the box takes the same bytes twice as once.
  const send = (id: string, bytes: Uint8Array<ArrayBuffer>): Promise<void> => {
    const going = putting.get(id)
    if (going !== undefined) return going
    const sent = http
      .put(`/api/uploads/${id}`, bytes)
      .then(said => settled(id, said))
      .finally(() => void putting.delete(id))
    putting.set(id, sent)
    return sent
  }

  // What the box needs before a line naming `ids` may reach it.
  export type Ready = { readonly type: "Ready" } | { readonly type: "Withheld"; readonly why: string }

  // Each of `ids` the device holds a row for is put, and the answer says whether any is withheld. A name with no row is a
  // file the box holds. A put that does not reach the box throws, and nothing after it is put.
  export const ready = async (ids: readonly string[]): Promise<Ready> => {
    for (const id of ids) {
      const row = await rowOf(id)
      if (row === null) continue
      if (row.standing.type === "Owed") await send(id, row.bytes.slice())
      const after = await rowOf(id)
      if (after !== null && after.standing.type === "Withheld") return { type: "Withheld", why: after.standing.why }
    }
    return { type: "Ready" }
  }

  // The bytes the device holds under `id`, put to be kept private in the owner's Drive under `name`: the box's answer.
  export const keepPrivate = async (id: string, name: string): Promise<text.Text<unknown>> => {
    const row = await rowOf(id)
    if (row === null) throw new Error("this device no longer holds the file")
    const said = await http.put(`/api/uploads/${id}?private=${encodeURIComponent(name)}`, row.bytes.slice())
    await settled(id, said)
    return said
  }

  const rowOf = async (id: string): Promise<Row | null> => {
    const row = await idb.read(UPLOADS, id, RowOf)
    return row.type === "Held" ? row.v : null
  }

  const previews = new Map<string, string>()

  // Each file the device holds, with an address the browser draws its bytes from and where it stands with the box.
  export const files = async (): Promise<{ readonly files: readonly { readonly id: string; readonly preview: string; readonly standing: Standing }[] }> => {
    const rows = idb.available()
      ? await idb.within(UPLOADS, "readonly", async s => {
          const [keys, held] = await Promise.all([idb.done(s.getAllKeys()), idb.done(s.getAll())])
          return keys.flatMap((k, i) => {
            const row = RowOf(held[i])
            return row.type === "Val" ? [{ id: String(k), row: row.v }] : []
          })
        })
      : []
    for (const [id, url] of previews) {
      if (rows.some(r => r.id === id)) continue
      URL.revokeObjectURL(url)
      previews.delete(id)
    }
    return {
      files: rows.map(({ id, row }) => {
        const preview = previews.get(id) ?? URL.createObjectURL(new Blob([row.bytes.slice()]))
        previews.set(id, preview)
        return { id, preview, standing: row.standing }
      }),
    }
  }
}
export default uploads
