// A conversation's window as the replicas read it, dressed with what only the box says: block renderings, the memory's
// words, and proposals drawn against their chains.

import type { MemoryPayload, ProposalRow } from "../wire/generated/wire"
import type { Dressed, Streamed, Windowed } from "../wire/generated/pages"
import { blockBySource, drawnProposals, getMemory } from "../wire/api"
import box from "../app/asked"
import remote from "../stores/remote"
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

  // Each block the device lacks, from the box, kept on the device. A block the box refused is told to the worker, which
  // draws its source; the page does not ask again.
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

  // The memory as the box holds it, asked again after each move of the box (a forget, a remember or a tap), not of the replicas.
  let memory: Promise<MemoryPayload | null> | null = null
  const forget = (): void => void (memory = null)
  box.hearMoves(forget)
  storesync.watchBox(forget)
  address.read.subscribe(forget)

  // null where the box did not answer: a receipt then reads unread, and the next ask is made afresh.
  export const asked = (): Promise<MemoryPayload | null> => (memory ??= getMemory().catch(() => (forget(), null)))

  // Nothing waits on the network before the pricing, so `held` is what was priced.
  export const inbox = (at: string, memory: MemoryPayload | null, lane: lanes.Lane): Promise<remote.Stood<text.Text<storesync.Proposals>>> => storesync.proposals(at, memory, lane)

  // The worker's text as it printed it, read again while it lacks a block the box was not yet asked for.
  export const stream = async (chosen: readonly string[], pages: number, lane: lanes.Lane): Promise<remote.Stood<text.Text<Dressed<Streamed>>> | null> => {
    const start = performance.now()
    const ask = (): Promise<remote.Stood<questions.Worded<Dressed<Streamed>> | null>> => storesync.streamed(chosen, pages, lane)
    const { v, at } = await dressedBy(await ask(), ask, s => ({ missing: s.v?.missing ?? [], drawing: [] }), () => Promise.resolve([]))
    measure("read:Stream", start)
    return v === null ? null : { v: v.text, at }
  }

  export const window = async (id: string, w: AskedWindow, offsets: readonly Offset[], lane: lanes.Lane): Promise<remote.Stood<text.Text<Windowed>>> => {
    const start = performance.now()
    const answer = await dressedWindow(id, w, offsets, lane)
    measure("read:Window", start, { bytes: answer.v.bytes.length })
    return answer
  }

  const dressedWindow = async (id: string, w: AskedWindow, offsets: readonly Offset[], lane: lanes.Lane): Promise<remote.Stood<text.Text<Windowed>>> => {
    type Found = remote.Stood<Exclude<questions.Grouped, { readonly type: "Absent" }>>
    const at = (m: MemoryPayload | null, drawn: readonly questions.Drawn[] = drawnOf(id)): Promise<Found> =>
      storesync.window(id, w, m, drawn, offsets, lane).then(s => remote.restood(s, one => (one.type === "Absent" ? storesync.absent(id) : one)))
    const bare = await at(null)
    if (bare.v.type !== "Held") return { v: text.printed<Windowed>(bare.v), at: bare.at }
    const m = bare.v.receipts === 0 ? null : await asked()
    // Each ask is handed the rows this reading drew: a move between clears what the tab keeps, not those.
    const ask = (drawn: readonly questions.Drawn[]): Promise<Found> => at(m, [...drawnOf(id), ...drawn])
    const read = await dressedBy(m === null ? bare : await ask([]), ask, r => (r.v.type === "Held" ? r.v : NOTHING), ds => draw(id, ds))
    return { v: read.v.type === "Held" ? read.v.text : text.printed<Windowed>(read.v), at: read.at }
  }
}
export default dressed
