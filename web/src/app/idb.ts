// The device's IndexedDB, one door: a database per use, opened once and kept open for every transaction after, and a
// kept row read as absent, held, a row that does not read, or a store that does not open, never one taken for another.

import lo from "../algebra/lo"

export namespace idb {
  export type Db = {
    readonly name: string
    readonly version: number
    readonly store: string
    // Run in the version change's own transaction, over whatever stores the device held.
    readonly upgrade: (db: IDBDatabase, tx: IDBTransaction, from: number) => void
  }

  export type Row<A> =
    | { readonly type: "Absent" }
    | { readonly type: "Held"; readonly v: A }
    | { readonly type: "Unreadable"; readonly why: string }
    | { readonly type: "Unavailable"; readonly why: string }

  export const available = (): boolean => typeof indexedDB !== "undefined"

  // The channel `name` between the device's tabs, opened at its first use: it says that rows moved and never what they
  // hold. null where the browser has none or the device keeps no row to tell of.
  export const tabs = (name: string): (() => BroadcastChannel | null) => {
    let made: BroadcastChannel | null | undefined
    return () => {
      if (made !== undefined) return made
      made = typeof BroadcastChannel === "undefined" || !available() ? null : new BroadcastChannel(name)
      // Node keeps a process alive while a channel is open; a page has no such thing to release.
      if (made !== null && "unref" in made && typeof made.unref === "function") made.unref()
      return made
    }
  }

  export const done = <T>(r: IDBRequest<T>): Promise<T> =>
    new Promise((ok, no) => {
      r.onsuccess = () => ok(r.result)
      r.onerror = () => no(new Error(String(r.error)))
    })

  // Each database opened once by this thread and kept open: opening one costs hundreds of milliseconds on a phone. A
  // connection is let go when another asks to change or delete the database, which waits on every open one, and when
  // the browser closes it.
  const opened = new Map<string, Promise<IDBDatabase>>()
  const forget = (name: string, db: Promise<IDBDatabase>): void => {
    if (opened.get(name) === db) opened.delete(name)
  }
  const open = (d: Db): Promise<IDBDatabase> => {
    const known = opened.get(d.name)
    if (known !== undefined) return known
    const r = indexedDB.open(d.name, d.version)
    r.onupgradeneeded = e => {
      if (r.transaction === null) throw new Error("a version change has no transaction")
      d.upgrade(r.result, r.transaction, e.oldVersion)
    }
    // Another context that holds an older version open and does not let it go (a frozen tab) blocks the upgrade: that is
    // said rather than waited on, and the connection the request opens once it is let go is closed, since nothing holds it.
    let refused = false
    const db = new Promise<IDBDatabase>((ok, no) => {
      r.onsuccess = () => (refused ? r.result.close() : ok(r.result))
      r.onerror = () => no(new Error(String(r.error)))
      r.onblocked = () => {
        refused = true
        no(new Error("another tab holds this device's data open under an older build: close it, and this one reads again"))
      }
    }).then(
      c => {
        c.onversionchange = () => {
          forget(d.name, db)
          c.close()
        }
        c.onclose = () => forget(d.name, db)
        return c
      },
      (e: unknown) => {
        forget(d.name, db)
        throw e
      },
    )
    opened.set(d.name, db)
    return db
  }

  // Every connection this thread holds closed and let go, so the next transaction opens its database again.
  export const reset = (): void => {
    for (const db of opened.values()) void db.then(c => c.close(), () => {})
    opened.clear()
  }

  // A connection the browser lost without saying so: one refuses every transaction as no longer valid, and WebKit's
  // answers that its connection to the database's server was lost.
  const lost = (e: unknown): boolean => e instanceof DOMException && (e.name === "InvalidStateError" || e.name === "UnknownError")

  // `work` in one transaction over `d`'s store and `beside`, answered once it committed; a lost connection is let go.
  const over = async <T>(d: Db, beside: readonly string[], mode: IDBTransactionMode, work: (s: IDBObjectStore, tx: IDBTransaction) => Promise<T>): Promise<T> => {
    const connection = open(d)
    const db = await connection
    const tx = (() => {
      try {
        return db.transaction(beside.length === 0 ? d.store : [d.store, ...beside], mode)
      } catch (e: unknown) {
        if (lost(e)) forget(d.name, connection)
        throw e
      }
    })()
    const committed = new Promise<void>((ok, no) => {
      tx.oncomplete = () => ok()
      tx.onerror = tx.onabort = () => {
        if (lost(tx.error)) forget(d.name, connection)
        no(new Error(String(tx.error)))
      }
    })
    const [answer] = await Promise.all([work(tx.objectStore(d.store), tx), committed])
    return answer
  }

  export const within = async <T>(d: Db, mode: IDBTransactionMode, work: (s: IDBObjectStore) => Promise<T>): Promise<T> => {
    if (!available()) throw new Error("this browser keeps nothing (no IndexedDB)")
    return over(d, [], mode, s => work(s))
  }

  // One transaction over `d`'s store and each of `beside`, so a write to one commits with the others or none does.
  export const withBeside = async <T>(d: Db, beside: readonly Db[], mode: IDBTransactionMode, work: (s: IDBObjectStore, beside: readonly IDBObjectStore[]) => Promise<T>): Promise<T> => {
    if (!available()) throw new Error("this browser keeps nothing (no IndexedDB)")
    const other = beside.find(b => b.name !== d.name)
    if (other !== undefined) throw new Error(`a transaction spans one database, not ${d.name} and ${other.name}`)
    return over(d, beside.map(b => b.store), mode, (s, tx) => work(s, beside.map(b => tx.objectStore(b.store))))
  }

  const held = <A>(l: lo.Settled<A>): Row<A> => (l.type === "Val" ? { type: "Held", v: l.v } : { type: "Unreadable", why: l.e })

  // Never throws: a row that cannot be read says why, and nothing is ever written over it here. Only a database that
  // does not open is `Unavailable`; a read or a transaction that fails is the row's.
  export const read = <A>(d: Db, key: string, parse: (u: unknown) => lo.Settled<A>): Promise<Row<A>> =>
    !available()
      ? Promise.resolve({ type: "Absent" })
      : open(d).then(
          () =>
            over(d, [], "readonly", (s): Promise<unknown> => done(s.get(key))).then(
              (u): Row<A> => (u === undefined ? { type: "Absent" } : held(parse(u))),
              (e: unknown): Row<A> => ({ type: "Unreadable", why: lo.reason(e) }),
            ),
          (e: unknown): Row<A> => ({ type: "Unavailable", why: lo.reason(e) }),
        )
}
export default idb
