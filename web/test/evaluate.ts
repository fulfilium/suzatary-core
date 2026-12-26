// The core's fold and evaluator driven by hand, as the conformance and the worker's tests ask them: the tab asks the
// core for readings whole (`Readings`, `Todos.thirty`), so these calls are the tests' alone.

import type { Chains, Core, Linker, Named, Todos } from "../src/stores/core"
import { objectsOf } from "../src/stores/core"
import lo from "../src/algebra/lo"
import d from "../src/wire/decoder"
import payload from "../src/wire/generated/payload"
import type { SpecNode } from "../src/wire/generated/wire"

const { str, num, bool, arr, rec, nullable, obj, orThrow } = d
const strs = arr(str)

/** The environment is one shape with `fold`'s `env`, so a fold's answer goes to `fulfillment` unrewritten. */
export interface Binding {
  kind: string;
  at: string;
}


/** One binding, or a conflict's candidates with `null` for an open one. */
export type Bound = Binding | (Binding | null)[];

export type CoreTended = Record<string, string[]>;

export interface CoreEnv {
  outcomes: Record<string, Bound>;
  tended: CoreTended;
}


/** `[iso, value]`, `null` where the term reads `∅` at that instant. */
export type Knot = [string, number | null];


export interface Marker {
  at: string;
  kind: string;
  actor: string;
  hash: string;
}


/** A state register at each instant it changed (`null` is open). */
export interface HistoryStep {
  at: string;
  binding: Bound | null;
}


/** A grow-only set is its own history, so `tended` is the env's half unchanged. */
export interface CoreHistory {
  bindings: Record<string, HistoryStep[]>;
  tended: CoreTended;
}


export interface CoreFold {
  at: string;
  env: CoreEnv;
  specs: Record<string, readonly SpecNode[]>;
  flatten: Record<string, SpecNode>;
  /** Every mentioned todo's function, `absent` where it has none. */
  functions: Record<string, SpecNode>;
  history: CoreHistory;
  stream: Record<string, Marker[]>;
}

export interface CoreSeries {
  knots: Knot[];
  exact: boolean;
}



const Binding = obj<Binding>({ kind: str, at: str });
const Bound: d.Decoder<Bound> = d.alt(Binding, arr(nullable(Binding)));
const CoreEnv = obj<CoreEnv>({ outcomes: rec(Bound), tended: rec(strs) });
// The core prints a register's frontier of one as the value alone; read once, it is always the frontier.
const frontier = <A>(a: d.Decoder<A>): d.Decoder<readonly A[]> => d.alt(d.map(a, (x) => [x]), arr(a));
const pair =
  <A, B>(a: d.Decoder<A>, b: d.Decoder<B>): d.Decoder<[A, B]> =>
  (u) =>
    Array.isArray(u) && u.length === 2 ? lo.bind(a(u[0]), (x) => lo.map(b(u[1]), (y) => [x, y])) : lo.error("expected a pair");
const Knot = pair(str, nullable(num));
const Marker = obj<Marker>({ at: str, kind: str, actor: str, hash: str });
const HistoryStep = obj<HistoryStep>({ at: str, binding: nullable(Bound) });
const CoreHistory = obj<CoreHistory>({ bindings: rec(arr(HistoryStep)), tended: rec(strs) });
const CoreFold = obj<CoreFold>({
  at: str,
  env: CoreEnv,
  specs: rec(frontier(payload.SpecNode)),
  flatten: rec(payload.SpecNode),
  functions: rec(payload.SpecNode),
  history: CoreHistory,
  stream: rec(arr(Marker)),
});
const CoreSeries = obj<CoreSeries>({ knots: arr(Knot), exact: bool });
/** `untrusted` comes from `/api/chain`: guessing it would fold a different chain while claiming the same one. */
export function foldOf(todos: Todos, at: string | null, untrusted: readonly string[]): CoreFold {
  return orThrow("fold", todos.fold(at, JSON.stringify(untrusted)), CoreFold);
}

export function foldObjects(
  core: Core,
  links: readonly Named[],
  at: string | null,
  untrusted: readonly string[],
): CoreFold {
  return ((t: Todos) => { try { return foldOf(t, at, untrusted) } finally { t.free() } })(core.Todos.fromKeeper(objectsOf(links)));
}

/** A non-finite answer is the core misbehaving, and says so. */
function valued(value: number | undefined): number | null {
  if (value === undefined) return null;
  if (!Number.isFinite(value)) throw new Error(`fulfillment: the core answered ${String(value)}`);
  return value;
}

/** Memoised by term; a refusal throws in the core's words. */
export function linker(bind: (term: string) => string): (term: SpecNode) => string {
  const kept = new Map<string, string>();
  return (term) => {
    const key = JSON.stringify(term);
    const known = kept.get(key);
    if (known !== undefined) return known;
    const made = bind(key);
    kept.set(key, made);
    return made;
  };
}

export function within(core: Core, functions: Readonly<Record<string, SpecNode>>): (term: string) => string {
  const specs = JSON.stringify(functions);
  return (term) => core.link(term, specs);
}

/** The caller frees it. */
export function linkerOf(chains: Chains, functions: Readonly<Record<string, SpecNode>>, at: string): Linker {
  return chains.linker(JSON.stringify(functions), at);
}

export function linked(core: Core, link: (term: SpecNode) => string, env: CoreEnv, now: string): (term: SpecNode) => number | null {
  const bound = JSON.stringify(env);
  return (term) => valued(core.fulfillment(link(term), now, bound));
}

export function linkedKnots(
  core: Core,
  link: (term: SpecNode) => string,
  history: CoreHistory,
  from: string,
  to: string,
): (term: SpecNode) => CoreSeries {
  const steps = JSON.stringify(history);
  return (term) => orThrow("series_knots", core.series_knots(link(term), from, to, steps), CoreSeries);
}


