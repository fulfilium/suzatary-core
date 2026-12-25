// The rendered blocks, read through the core's worker, the one reader and writer of the device's rows: the page writes
// no block to the device and hashes no source.

import asked from "./asked"
import rendered from "./rendered"
import awaited from "../prosopon/awaited"
import remote from "../stores/remote"
import type table from "../algebra/table"

export namespace blocks {
  const worker: rendered.Store = rendered.viaWorker({
    get: keys => remote.ask({ type: "Blocks", keys }, "Page"),
    join: copies => remote.ask({ type: "KeepBlocks", copies }, "Page"),
    usage: () => remote.ask({ type: "BlocksUsage" }, "Page"),
  })

  // The blocks a page placed before this device held their HTML wait here, and each join that keeps one answers it.
  const waiting = awaited.over(asked.together((keys: readonly string[]) => store.get(keys)))

  export const store: rendered.Store = {
    ...worker,
    join: copies =>
      worker.join(copies).then(findings => {
        const refused = new Set(findings)
        waiting.join(copies.filter(([k]) => !refused.has(k)).map(([k, html]): awaited.Copy => [k, html]))
        return findings
      }),
  }

  // Tells the worker the box refused these keys for good, so it draws them as source and no longer reports them missing.
  export const refuse = (keys: readonly table.Key[]): Promise<void> => remote.ask({ type: "RefuseBlocks", keys }, "Page").then(() => undefined).catch(() => undefined)

  // The HTML this device holds for `key`, now or once a join keeps it. The painter places a block from it.
  export const held = (key: table.Key): Promise<string | null> => waiting.held(key)
}
export default blocks
