// A memoised fold as its laws read it: an algebra written a node at a time, its fold with no cache, and the nodes a
// report gives one outcome.

import memo from "../src/algebra/memo"

export namespace folds {
  export const pointwise = <A, R extends memo.Value>(name: memo.Name, f: (v: A, rs: readonly R[]) => R): memo.Algebra<A, R> => ({
    name,
    apply: ls => ls.map(l => f(l.v, l.rs)),
  })

  const one = <R extends memo.Value>(rs: readonly R[]): R => {
    const [r] = rs
    if (r === undefined || rs.length !== 1) throw new Error(`an algebra answered ${rs.length} results for one layer`)
    return r
  }

  // The meaning a cache may not change.
  export const plain = <A, R extends memo.Value>(alg: memo.Algebra<A, R>, t: memo.Tree<A>): R =>
    one(alg.apply([{ name: t.name, v: t.v, rs: t.kids.map(k => plain(alg, k)) }]))

  export const names = (r: memo.Report, outcome: memo.Outcome): memo.Name[] => r.visits.filter(x => x.outcome === outcome).map(x => x.name)
}
export default folds
