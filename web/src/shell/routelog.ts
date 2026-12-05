// Going somewhere writes past the pointer (what lay ahead is dropped); back and forward move the pointer and write
// nothing, so the place read after a back is the place before the going. An address is the desk's print, `#` first:
// the desk puts its print in place of any other spelling, so two prints are one place.

export namespace routelog {
  // `at` indexes `entries`, which is never empty.
  export type Log = { readonly entries: readonly string[]; readonly at: number }

  export const of = (address: string): Log => ({ entries: [address], at: 0 })

  export const address = (l: Log): string => l.entries[l.at] ?? "#/"

  export const go = (l: Log, a: string): Log =>
    a === address(l) ? l : { entries: [...l.entries.slice(0, l.at + 1), a], at: l.at + 1 }

  // Where the reader is stays where it is, read as another place: a share consumed, a page that forwards, a move
  // that brings nothing new into view (`tiles::entry`).
  export const replace = (l: Log, a: string): Log =>
    a === address(l) ? l : { entries: l.entries.map((x, i) => (i === l.at ? a : x)), at: l.at }

  export const back = (l: Log): Log => (l.at === 0 ? l : { ...l, at: l.at - 1 })
  export const forward = (l: Log): Log => (l.at === l.entries.length - 1 ? l : { ...l, at: l.at + 1 })

  // The browser moved to its entry `at`, showing `a`. Where this log wrote that entry, the pointer moves there; an
  // entry it never wrote (one from before this document) starts the log again at `a`.
  export const to = (l: Log, at: number, a: string): Log => {
    const e = l.entries[at]
    return e !== undefined && e === a ? (at === l.at ? l : { ...l, at }) : a === address(l) ? l : of(a)
  }

  export const canBack = (l: Log): boolean => l.at > 0
}
export default routelog
