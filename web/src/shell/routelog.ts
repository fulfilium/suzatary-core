// Going somewhere writes past the pointer (what lay ahead is dropped); back and forward move the pointer and write
// nothing, so the place read after a back is the place, and what was kept of it, before the going. An address is the
// desk's print, `#` first: the desk puts its print in place of any other spelling, so two prints are one place.

export namespace routelog {
  // What the view kept of a place while away from it: the window's scroll and the key of what had the keyboard.
  export type Kept = { readonly scroll: number; readonly focus: string }
  export type Entry = { readonly address: string; readonly kept: Kept }
  // `at` indexes `entries`, which is never empty.
  export type Log = { readonly entries: readonly Entry[]; readonly at: number }

  export const FRESH: Kept = { scroll: 0, focus: "" }

  export const of = (address: string): Log => ({ entries: [{ address, kept: FRESH }], at: 0 })

  export const here = (l: Log): Entry => l.entries[l.at] ?? { address: "#/", kept: FRESH }
  export const address = (l: Log): string => here(l).address

  const put = (l: Log, e: Entry): Log => ({ entries: l.entries.map((x, i) => (i === l.at ? e : x)), at: l.at })

  // What the view keeps of the place it is leaving.
  export const keep = (l: Log, kept: Kept): Log =>
    here(l).kept.scroll === kept.scroll && here(l).kept.focus === kept.focus ? l : put(l, { ...here(l), kept })

  export const go = (l: Log, a: string): Log =>
    a === address(l) ? l : { entries: [...l.entries.slice(0, l.at + 1), { address: a, kept: FRESH }], at: l.at + 1 }

  // Where the reader is stays where it is, read as another place: a share consumed, a page that forwards.
  export const replace = (l: Log, a: string): Log => (a === address(l) ? l : put(l, { address: a, kept: FRESH }))

  export const back = (l: Log): Log => (l.at === 0 ? l : { ...l, at: l.at - 1 })
  export const forward = (l: Log): Log => (l.at === l.entries.length - 1 ? l : { ...l, at: l.at + 1 })

  // The browser moved to its entry `at`, showing `a`. Where this log wrote that entry, the pointer moves there; an
  // entry it never wrote (one from before this document) starts the log again at `a`.
  export const to = (l: Log, at: number, a: string): Log => {
    const e = l.entries[at]
    return e !== undefined && e.address === a ? (at === l.at ? l : { ...l, at }) : a === address(l) ? l : of(a)
  }

  export const canBack = (l: Log): boolean => l.at > 0
}
export default routelog
