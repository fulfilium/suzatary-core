// What a build before the shared Inbox kept of it on this device, moved into the store that keeps it now: the log of its
// objects first, then each answer of the journal that no object was made of (`app/wasm/src/inbox_moves.rs`).

import type { Core, InboxThread } from "./core"
import idb from "../app/idb"
import type device from "../prosopon/device"
import replicalog from "../prodrome/replicalog"
import type { Root } from "../wire/generated/prosopon"
import decisions from "./decisions"
import { CONTENT, REPLICA } from "./objects"

export namespace inboxmoves {
  const JOURNAL: idb.Db = { ...decisions.DATABASE, store: decisions.ANSWERS }

  // A trusted key's word for the key `key`, which asks to write as `writes_as`.
  export type Vouch = (writes_as: string, key: string) => Promise<Vouched>
  type Vouched = { readonly key: string; readonly signature: string }

  type Keeps = Pick<device.T, "keep">
  type Row = { readonly id: string; readonly row: unknown }
  type Moved = { readonly roots: readonly Root[]; readonly done: readonly string[] }
  type Sealed = Moved & {
    readonly unread: readonly string[]
    readonly vouches: readonly { readonly id: string; readonly writes_as: string; readonly key: string }[]
  }

  const UNREAD = "this phone kept an answer that it cannot read"
  const GONE = "this phone kept an answer to a card that is gone"
  const NO_VOUCH = "Your answers move to the new version when the box is in reach."

  const journal = (): Promise<readonly Row[]> =>
    idb.within(JOURNAL, "readonly", async s => {
      const [keys, rows] = await Promise.all([idb.done(s.getAllKeys()), idb.done(s.getAll())])
      return keys.map((key, i) => ({ id: String(key), row: rows[i] }))
    })

  const struck = (ids: readonly string[]): Promise<void> =>
    ids.length === 0 ? Promise.resolve() : idb.within(JOURNAL, "readwrite", async s => ids.forEach(id => void s.delete(id)))

  const under = (prefix: string): IDBKeyRange => IDBKeyRange.bound(prefix, `${prefix}\uffff`)
  // Every row of the old log: its snapshot and frames, and what it set aside.
  const parts = (): readonly IDBKeyRange[] => ["inbox/", "aside/inbox/"].map(under)
  const MARKS = ["floor/inbox", "open/inbox"]

  // Whether `value`, a frame or a snapshot of the old log, was read into `old`.
  const taken = (core: Core, old: InstanceType<Core["InboxBefore"]>, value: unknown): boolean => {
    const frame = value instanceof Uint8Array
    const bytes = frame ? value : typeof value === "object" && value !== null && "bytes" in value ? value.bytes : null
    if (!(bytes instanceof Uint8Array)) return false
    // The box tells again what a build earlier than that one kept.
    if (replicalog.formOf(core.inbox_form(bytes)) === "Other") return true
    try {
      if (frame) old.apply(bytes)
      else old.load(bytes)
      return true
    } catch {
      return false
    }
  }

  // Moves the old log into `kept`, and says whether there was one: what `kept` holds is then read again.
  export const log = async (core: Core, kept: Keeps, say: (why: string) => void): Promise<boolean> => {
    const rows = await idb.within(REPLICA, "readonly", async s => (await Promise.all(parts().map(range => idb.done(s.getAll(range))))).flat())
    if (rows.length === 0) return false
    const old = new core.InboxBefore()
    try {
      const unread = rows.filter(part => !taken(core, old, part)).length
      const names: readonly string[] = JSON.parse(old.named())
      const texts = await idb.within(CONTENT, "readonly", s => Promise.all(names.map(name => idb.done(s.get(name)))))
      old.hold(JSON.stringify(names.flatMap((hash, n) => (texts[n] === undefined ? [] : [{ hash, text: texts[n] }]))))
      const { roots, done }: Moved = JSON.parse(old.moves(JSON.stringify(await journal())))
      if ((await kept.keep(roots)) !== "Kept") return false
      await struck(done)
      await idb.withBeside(REPLICA, [CONTENT], "readwrite", async (s, [content]) => {
        for (const key of [...parts(), ...MARKS]) s.delete(key)
        for (const name of names) content!.delete(name)
      })
      if (unread > 0) say(UNREAD)
      return true
    } finally {
      old.free()
    }
  }

  export type T = {
    // The store moved, so a card that an answer waits for may have come.
    readonly moved: () => void
    // The box told all it has.
    readonly level: () => void
    // Until no answer waits, or the box told all it has.
    readonly over: Promise<void>
  }

  // Of a browser that writes nothing: an answer waits in the journal for one that does.
  export const NONE: T = { moved: () => {}, level: () => {}, over: Promise.resolve() }

  // Seals each answer that the journal still keeps over its card, once `program` holds that card.
  export const answers = async (program: InboxThread, kept: Keeps, vouch: Vouch, say: (why: string) => void): Promise<T> => {
    const vouched = new Map<string, Vouched | null>()
    let speaking = Promise.resolve()
    let rows = await journal()
    const step = async (told: boolean): Promise<void> => {
      if (rows.length === 0) return
      const asked = rows.map(row => ({ ...row, vouched: vouched.get(row.id) ?? null }))
      const { roots, done, unread, vouches }: Sealed = JSON.parse(program.moves(JSON.stringify(asked), Date.now()))
      const keeps = (await kept.keep(roots)) === "Kept"
      const waits = new Set([...vouches.map(v => v.id), ...(keeps ? [] : done)])
      const gone = told ? rows.map(row => row.id).filter(id => ![...done, ...unread].includes(id) && !waits.has(id)) : []
      const ends = new Set([...(keeps ? done : []), ...unread, ...gone])
      await struck([...ends])
      rows = rows.filter(row => !ends.has(row.id))
      if (unread.length > 0) say(UNREAD)
      if (gone.length > 0) say(GONE)
      const asks = vouches.filter(v => !vouched.has(v.id))
      if (asks.length > 0) {
        for (const { id } of asks) vouched.set(id, null)
        speaking = Promise.all(asks.map(async v => void vouched.set(v.id, await vouch(v.writes_as, v.key).catch(() => null)))).then(() => {
          if (asks.some(v => vouched.get(v.id) === null)) say(NO_VOUCH)
        })
        void speaking.then(() => next(false))
      }
      // A vouch reads a chain that the box may still have to tell, so only a box in reach is waited for.
      if (told && vouches.length > 0) {
        await speaking
        if (vouches.some(v => vouched.get(v.id) !== null)) await step(told)
      }
    }
    let last = Promise.resolve()
    let end = (): void => {}
    const over = new Promise<void>(go => (end = go))
    const next = (told: boolean): Promise<void> =>
      (last = last
        .then(() => step(told))
        .catch((e: unknown) => say(String(e)))
        .then(() => (told || rows.length === 0 ? end() : undefined)))
    await next(false)
    return { moved: () => void next(false), level: () => void next(true), over }
  }
}
export default inboxmoves
