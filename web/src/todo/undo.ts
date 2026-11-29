// How long a toast offers an undo: the chain never rewrites, so an undo is an appended inverse, and which event to build is the box's.

export const UNDO_WINDOW_MS = 8000;

/** Whether an undo offered at `shownAt` is still live: a click that raced the toast's timer fires nothing. */
export function undoStillLive(shownAt: number, now: number): boolean {
  return now - shownAt < UNDO_WINDOW_MS;
}
