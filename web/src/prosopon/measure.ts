// A User Timing measure, read by the benches and never by the program.

/** The measures a tab keeps of one name: a tab open for days holds the latest of each, not all of them. */
export const KEPT = 256

/** A measure from `start` to now. */
export function measure(name: string, start: number, detail?: unknown): void {
  if (performance.getEntriesByName(name, "measure").length >= KEPT) performance.clearMeasures(name)
  performance.measure(name, { start, end: performance.now(), detail })
}
