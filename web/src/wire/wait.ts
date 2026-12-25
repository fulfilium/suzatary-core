// How long a read of the box may take, its body included: a request the box never answers is cancelled, so it frees its
// connection, and fails as the box not answering. The tab's own work after it is never bounded.

export namespace wait {
  export const MS = 30_000

  // No answer came: the box was not reached, or it did not answer in time.
  export class Unreached extends Error {}

  // A request's failure in the page's words, never the browser's: `fetch` and a body's read reject with a `TypeError`.
  export const waited = (path: string) => (e: unknown): never => {
    throw e instanceof DOMException && e.name === "TimeoutError" ? new Unreached(`${path}: the box did not answer in ${MS / 1000} s`)
      : e instanceof TypeError ? new Unreached("the box could not be reached")
      : e
  }
}
export default wait
