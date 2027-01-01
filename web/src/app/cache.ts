// The last fold, slimmed, dated and priced, so the app opens instantly offline with the list as it was left;
// the service worker never serves a chain silently, since an undated number has no provenance.

import type { Authored, Entry, FieldDrawing } from "../wire/generated/wire";
import type { CachedFold, Pricing } from "../wire/generated/pages";
import d from "../wire/decoder";
import lo from "../algebra/lo";
import payload from "../wire/generated/payload";
import app from "./app";

// One key per chain, so a cached fold is never shown as another chain's.
export function cacheKey(): string {
  return `suzatary.fold.${app.now().chain}`;
}

// `localStorage` throws when full; a fold that would not fit is not kept rather than evicting the reader's settings.
export const MAX_CHARS = 700_000;

// `suzatary_plan::measured::ACTOR`: a shut row shows this writer's rationale, on its "measured" chip.
const MEASURED = "measure"

// The row finds the box's HTML on this device by the block's name, so the copy holds the name alone.
const named = (body: FieldDrawing): FieldDrawing => (body.kind === "drawn" ? { kind: "awaited", name: body.name } : body)

// An unconfirmed todo keeps its reason and source: its page asks for a confirm and reads them off this row.
function slimAuthored(authored: Authored, unconfirmed: boolean): Authored {
  const unread: FieldDrawing = { kind: "source" }
  return {
    ...authored,
    detail: "",
    source: unconfirmed ? authored.source : null,
    rationale: unconfirmed || authored.actor === MEASURED ? authored.rationale : [],
    rich: { body: named(authored.rich.body), detail: unread, rationale: unread, waiting_on: unread },
  }
}

/** One entry without what the first list has no use for. */
export function slim(entry: Entry): Entry {
  return {
    ...entry,
    stream: [],
    authored: entry.authored === null ? null : slimAuthored(entry.authored, entry.unconfirmed),
    candidates: entry.candidates.map((candidate) => slimAuthored(candidate, entry.unconfirmed)),
  }
}

// The list draws the open todos and those closed on the owner's day (search reads older ones, once a reading
// arrives). Two days hold that day in every zone.
const CLOSED_KEPT_MS = 2 * 86_400_000
const listed = (at: string) => (entry: Entry): boolean => entry.state === "open" || Date.parse(at) - Date.parse(entry.at) < CLOSED_KEPT_MS

export const UNPRICED: Pricing = { prices: [], works: {} }

export function printFold(fold: CachedFold): string {
  const entries = fold.entries.filter(listed(fold.at))
  const kept = new Set(entries.map((entry) => entry.todo))
  return JSON.stringify({
    at: fold.at,
    fetchedAt: fold.fetchedAt,
    entries: entries.map(slim),
    pricing: {
      prices: fold.pricing.prices.filter((priced) => kept.has(priced.todo)),
      works: Object.fromEntries(Object.entries(fold.pricing.works).filter(([todo]) => kept.has(todo))),
    },
  })
}

/** When the box was last heard for a printed fold, read off its head so the rest is not parsed. */
export function keptAt(printed: string | null): number | undefined {
  const head = /^\{"at":"[^"]*","fetchedAt":(\d+),/.exec(printed ?? "")
  return head === null ? undefined : Number(head[1])
}

/** A cache of another shape is refused by the decoder, costing one fetch. */
export const parseFold = (raw: unknown): CachedFold | null =>
  lo.withDefault(
    d.json(
      d.obj<CachedFold>({
        at: d.str,
        fetchedAt: d.num,
        entries: d.arr(payload.Entry),
        pricing: d.obj<Pricing>({ prices: d.arr(payload.Priced), works: d.rec(d.arr(payload.Work)) }),
      }),
    )(raw),
    null,
  );

export function fits(printed: string): boolean {
  return printed.length <= MAX_CHARS;
}
