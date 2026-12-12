// A conversation's window as the replicas read it, dressed with what only the box says: block renderings, the memory's
// words, and proposals drawn against their chains.

import type { MemoryPayload, ProposalRow } from "../wire/generated/wire"
import type { Dressed, Streamed, Windowed } from "../wire/generated/pages"
import { blockBySource, drawnProposals, getMemory } from "../wire/api"
import box from "../app/asked"
import rendered from "../app/rendered"
import storesync from "../stores/storesync"
import { watchOthers, watchReplica } from "../stores/sync"
import pageBlocks from "../app/blocks"
import type questions from "../stores/questions"
import type { AnsweredBlock, AskedWindow, Drawing } from "../stores/core"
import type { Offset } from "../wire/generated/pages"
import type lanes from "../prodrome/lanes"
import { measure } from "../prosopon/measure"
import text from "../wire/text"
import address from "../shell/address"

export namespace dressed {
  // How long a block the box did not decide on (no answer, or a 5xx) waits before the page asks for it again.
  const RETRY_AFTER_MS = 30_000
  // When each such block, by key, may be asked for again.
  const undecided = new Map<string, number>()
  const due = (b: AnsweredBlock): boolean => (undecided.get(b.key) ?? 0) <= Date.now()

  // Each block the device lacks, from the box, kept on the device, so the next reading holds it. A block the box
  // refused is told to the worker, which draws its source and says it could not be drawn; the page does not ask again.
  const fetched = async (missing: readonly AnsweredBlock[]): Promise<void> => {
    if (missing.length === 0) return
    const asked = await rendered.throughAll(
      pageBlocks.store,
      missing.map(b => ({ k: b.key, ask: () => blockBySource(b.conversation, b.source) })),
    )
    const refused = missing.flatMap((b, i) => (asked[i]?.type === "Refused" ? [b.key] : []))
    missing.forEach((b, i) => (asked[i]?.type === "Unanswered" ? undecided.set(b.key, Date.now() + RETRY_AFTER_MS) : undecided.delete(b.key)))
    if (refused.length > 0) await pageBlocks.refuse(refused)
  }

  // Each proposal as the box drew it, kept until anything a row is drawn from moves: the box's chains, the tab's chains,
  // or the stores the tab pulls.
  const kept = new Map<string, { readonly id: string; readonly drawn: questions.Drawn }>()
  const moved = (): void => kept.clear()
  box.hearMoves(moved)
  storesync.watch(moved)
  watchReplica(moved)
  watchOthers(moved)
  // A proposal by its index and the row the replicas read: drawn again once that row moves.
  const rowKey = (d: Drawing): string => `${d.row.index}|${d.from}`
  const keyOf = (id: string, d: Drawing): string => `${id}/${rowKey(d)}`

  const drawnOf = (id: string): questions.Drawn[] => [...kept.values()].flatMap(k => (k.id === id ? [k.drawn] : []))

  // Each of `ps` as the box drew it, kept; a failed read draws none, and the reading draws the replica's row.
  const draw = async (id: string, ds: readonly Drawing[]): Promise<questions.Drawn[]> => {
    if (ds.length === 0) return []
    const rows = await drawnProposals(id, ds.map(d => d.row.index)).then(
      d => new Map(d.proposals.map(r => [r.index, r])),
      () => new Map<number, ProposalRow>(),
    )
    return ds.flatMap(d => {
      const row = rows.get(d.row.index)
      if (row === undefined) return []
      const drawn = { from: d.from, row }
      kept.set(keyOf(id, d), { id, drawn })
      return [drawn]
    })
  }

  type Needs = { readonly missing: readonly AnsweredBlock[]; readonly drawing: readonly Drawing[] }
  const NOTHING: Needs = { missing: [], drawing: [] }

  // `read`, asked again until it lacks nothing the box was not already asked for: the box is asked once for each block
  // and each proposal, and one it does not answer stays as the replicas read it; each ask is
  // handed every proposal `drawBy` drew so far.
  const dressedBy = async <R>(
    read: R,
    ask: (drawn: readonly questions.Drawn[]) => Promise<R>,
    needs: (r: R) => Needs,
    drawBy: (ds: readonly Drawing[]) => Promise<questions.Drawn[]>,
    tried: ReadonlySet<string> = new Set(),
    drawn: readonly questions.Drawn[] = [],
  ): Promise<R> => {
    const n = needs(read)
    const missing = n.missing.filter(b => !tried.has(b.key) && due(b))
    const drawing = n.drawing.filter(p => !tried.has(rowKey(p)))
    if (missing.length === 0 && drawing.length === 0) return read
    const [, more] = await Promise.all([fetched(missing), drawBy(drawing)])
    const all = [...drawn, ...more]
    return dressedBy(await ask(all), ask, needs, drawBy, new Set([...tried, ...missing.map(b => b.key), ...drawing.map(rowKey)]), all)
  }

  // The memory as the box holds it, asked once for a page and once for each move of the box: the replicas move many times
  // as a page loads and each move reads the page's proposals again, but not what the box said of the memory. A forget,
  // a remember or a tap is the box's act and moves one of its stores, which is heard here.
  let memory: Promise<MemoryPayload | null> | null = null
  const forget = (): void => void (memory = null)
  box.hearMoves(forget)
  storesync.watchBox(forget)
  address.read.subscribe(forget)

  // null where the box did not answer: a receipt then reads unread, and the next ask is made afresh.
  export const asked = (): Promise<MemoryPayload | null> => (memory ??= getMemory().catch(() => (forget(), null)))

  // Nothing waits on the network before the pricing, so `held` is what was priced.
  export const inbox = (at: string, memory: MemoryPayload | null, lane: lanes.Lane): Promise<text.Text<storesync.Proposals>> => storesync.proposals(at, memory, lane)

  // How many blocks one round asks of the box. A round's drawings are patched into the page in one painter's step, which
  // may apply 32 KiB (`web/e2e/bigstore.test.ts`), and a block's drawing is about 4 KiB, so a round is about 24 KiB.
  const ROUND = 6
  // The stream readings whose blocks are being fetched, by reading.
  const filling = new Map<string, Promise<void>>()

  // Fetches the blocks the box was not yet asked for, a round at a time, and says after each round that the reading
  // holds more. One loop runs per reading: a reading asked again meanwhile meets it and starts none.
  const fill = (key: string, missing: readonly AnsweredBlock[], filled: () => void): void => {
    const owed = missing.filter(due)
    if (owed.length === 0 || filling.has(key)) return
    const run = async (): Promise<void> => {
      for (let i = 0; i < owed.length; i += ROUND) {
        await fetched(owed.slice(i, i + ROUND))
        if (i + ROUND < owed.length) filled()
      }
      filling.delete(key)
      filled()
    }
    filling.set(key, run())
  }

  // The worker's text as it printed it, at once: a block the device lacks is drawn as its source until its round
  // of the box's answers lands, and `filled` then asks the reading again.
  export const stream = async (chosen: readonly string[], pages: number, lane: lanes.Lane, filled: () => void): Promise<text.Text<Dressed<Streamed>>> => {
    const start = performance.now()
    const read = await storesync.streamed(chosen, pages, lane)
    fill(JSON.stringify([chosen, pages]), read.missing, filled)
    measure("read:Stream", start)
    return read.text
  }

  export const window = async (id: string, w: AskedWindow, offsets: readonly Offset[], lane: lanes.Lane): Promise<text.Text<Windowed>> => {
    type At = Exclude<questions.Grouped, { readonly type: "Absent" }>
    const at = (m: MemoryPayload | null, drawn: readonly questions.Drawn[] = drawnOf(id)): Promise<At> =>
      storesync.window(id, w, m, drawn, offsets, lane).then((one): At => (one.type === "Absent" ? storesync.absent(id) : one))
    const bare = await at(null)
    if (bare.type !== "Held") return text.printed(bare)
    const m = bare.receipts === 0 ? null : await asked()
    // Each ask is handed the rows this reading drew: a move between clears what the tab keeps, not those.
    const ask = (drawn: readonly questions.Drawn[]): Promise<At> => at(m, [...drawnOf(id), ...drawn])
    const read = await dressedBy(m === null ? bare : await ask([]), ask, r => (r.type === "Held" ? r : NOTHING), ds => draw(id, ds))
    return read.type === "Held" ? read.text : text.printed(read)
  }
}
export default dressed
