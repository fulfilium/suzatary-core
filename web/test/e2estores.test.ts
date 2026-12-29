// The scenes name IndexedDB stores in strings the type checker never reads, and a scene that names a store the database
// does not create throws inside an IndexedDB callback, so its promise never settles and the scene hangs until its budget
// runs out. A scene that builds an older database on purpose (`indexedDB.open` of the app's database at a version) may
// name older stores.

import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync, readdirSync } from "node:fs"

import { REPLICA } from "../src/stores/objects"
import decisions from "../src/stores/decisions"
import signer from "../src/stores/signer"
import inboxstore from "../src/stores/inboxstore"
import device from "../src/prosopon/device"

// The stores the app's database creates from nothing, as its own upgrade creates them.
const created = (): Set<string> => {
  const stores = new Set<string>()
  const db = {
    objectStoreNames: [] as string[],
    createObjectStore: (n: string) => (stores.add(n), { createIndex: () => {} }),
    deleteObjectStore: (n: string) => void stores.delete(n),
  }
  REPLICA.upgrade(db as unknown as IDBDatabase, undefined as unknown as IDBTransaction, 0)
  return stores
}

// The stores that the library creates in the database of what this device keeps.
const kept = (): Set<string> => {
  const stores = new Set<string>()
  const result = { createObjectStore: (n: string) => (stores.add(n), { put: () => {}, transaction: {} }) }
  const request = { result, onupgradeneeded: () => {} }
  Object.assign(globalThis, { isSecureContext: true, indexedDB: { open: () => request } })
  void device.open(inboxstore.KEPT)
  request.onupgradeneeded()
  return stores
}

const DIR = "web/e2e"
const OLDER = /indexedDB\.open\("suzatary",/
// `transaction("a"`, `transaction(["a", "b"]` and `objectStore("a")`: each quoted name inside.
const NAMING = /(?:transaction\(\s*\[?|objectStore\()((?:\s*"[^"]+"\s*,?)+)/g
const namesIn = (source: string): string[] => [...source.matchAll(NAMING)].flatMap(m => [...(m[1] ?? "").matchAll(/"([^"]+)"/g)].map(n => n[1] ?? ""))
const MODES = new Set(["readonly", "readwrite"])

test("law: every IndexedDB store a browser scene names is one the app's databases hold", () => {
  const held = new Set([...created(), ...kept(), signer.STORE, decisions.STORE])
  const scenes = readdirSync(DIR).filter(f => f.endsWith(".ts"))
  const read = scenes.map(f => [f, readFileSync(`${DIR}/${f}`, "utf8")] as const).filter(([, s]) => !OLDER.test(s))
  const named = read.flatMap(([f, s]) => namesIn(s).filter(n => !MODES.has(n)).map(n => `${f}: ${n}`))
  assert.ok(named.length > 0, "no scene names a store: the pattern reads nothing")
  assert.deepEqual(
    named.filter(n => !held.has(n.slice(n.indexOf(": ") + 2))),
    [],
    `stores the app's databases hold: ${[...held].join(", ")}`,
  )
})
