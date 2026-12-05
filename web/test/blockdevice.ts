// The worker's device of rendered blocks over the real core (a test makes the fake IndexedDB first), with the lines' admission as a test
// states it: an answer block is kept while a key it copies is in `held`, a block of any other template with no record.

import { createRequire } from "node:module"

import rendered from "../src/app/rendered"
import type { Core } from "../src/stores/core"
import idb from "../src/app/idb"
import { BLOCKS } from "../src/stores/objects"

export const core = ((): Core => {
  const built = process.env["SUZATARY_PRODROME_WASM"]
  if (built === undefined || built === "") throw new Error("SUZATARY_PRODROME_WASM is unset — run scripts/web-test.sh")
  return createRequire(import.meta.url)(`${built}/nodejs/prodrome.js`) as Core
})()

export const answerKey = (source: string): string => core.answer_key(source)
const ANSWERS = `${answerKey("").split(" ")[0]} `

export const device = (held: Set<string> = new Set(), behind: () => boolean = () => false) => {
  const seen = { behind: 0 }
  const store = rendered.device(core, {
    copies: cs =>
      Promise.resolve(
        behind()
          ? "Behind"
          : cs.flatMap(({ key, copied }) => {
              if (!key.startsWith(ANSWERS)) return [{ key, seals: [] }]
              const seals = copied.type === "Slots" ? copied.slots.filter(x => held.has(x)) : []
              return seals.length > 0 ? [{ key, seals }] : []
            }),
      ),
    kept: rows => rows.flatMap(r => (!r.key.startsWith(ANSWERS) || r.seals.some(x => held.has(x)) ? [r.key] : [])),
    behind: () => Promise.resolve(void (seen.behind += 1)),
  })
  return { store, seen }
}

// A compaction's sweep: the rows it names deleted in its transaction.
export const swept = (store: rendered.Device): Promise<string[]> =>
  idb.within(BLOCKS, "readwrite", async s => {
    const gone = await store.swept(s)
    await Promise.all(gone.map(k => idb.done(s.delete(k))))
    return gone
  })
