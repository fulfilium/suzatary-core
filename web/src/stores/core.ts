/** prodrome-core as WebAssembly in this tab, so the tab and the box have one evaluator; `compile` and `instantiate` are the only effects. */

import type {
  BlockCopied,
  ConversationPayload,
  ConversationsPayload,
  FoldPayload,
  InboxProposalsPayload,
  MemoryPayload,
  Order,
  Phase,
  ProposalRow,
  ProvenanceRow,
  SearchPayload,
  SkeletonNode,
  SkeletonScope,
  Spelled,
  StreamPayload,
  TopicsPayload,
  SpecNode,
  VerifiedPayload,
} from "../wire/generated/wire";
import register from "../algebra/register";
import d from "../wire/decoder";
import payload from "../wire/generated/payload";
import text from "../wire/text";
import content from "../prodrome/content";
import type { Fetches } from "../prodrome/content";
import type { Pulls, Stepped } from "../prodrome/replicasync";
import excluded from "./excluded";
import type stores from "./stores";
import type { Act, Days, GroupedWindow, Offset, Revision, Unsent, UnsentRead, WindowAbout } from "../wire/generated/pages";

/** The glue's own surface, named by the Rust names; `loadCore` casts the import to it. */
export interface Core {
  /** A chain's rows are its keeper's: each states its name, which its bytes must hash to. */
  Todos: { fromKeeper: (objects: string) => Todos };
  Proposals: new () => Proposals;
  Lines: new () => Lines;
  Memberships: new () => TopicStore;
  TopicAliases: new () => TopicStore;
  Asks: new () => AskStore;
  Chain: new () => ChainStore;
  TopicReading: new (memberships: ObjectStore, aliases: ObjectStore) => TopicReading;
  Chains: new () => Chains;
  Readings: new () => Readings;
  Fetches: new () => Fetches;
  LeftOut: new () => LeftOut;
  Bars: new () => Bars;
  Blocks: new () => Blocks;
  Session: new () => Session;
  Relist: new () => Relist;
  /** What a conversation asked for by name is where the device may not hold it (`app/wasm/src/seek.rs`). */
  seek_first: (holds: boolean, refused: string | undefined) => string;
  seek_pulled: (holds: boolean, refused: string | undefined, whole: boolean) => string;
  Telling: new () => Telling;
  /** `"This"`, `"Other"` or `"None"`: the form of a snapshot's or a frame's bytes, of a store of objects or of the lines. */
  objects_form: (bytes: Uint8Array) => string;
  /** The same of a chain, whose rows are a skeleton. */
  chain_form: (bytes: Uint8Array) => string;
  lines_form: (bytes: Uint8Array) => string;
  inbox_form: (bytes: Uint8Array) => string;
  /** `[<name>]`: each write of this device the box has still to answer at `at`: an ask, a tap, a question. */
  unanswered: (asks: AskStore, proposals: Proposals, lines: Lines, at: string) => string;
  /** The device's two rows of own lines, `{records: [{literal, keys, answer}]}`, joined: per print, the furthest answer. */
  own_lines_join: (a: string, b: string) => string;
  /** The own lines' row with the records of the prints `free` (`[<print>]`) let go. */
  own_lines_let_go: (lines: string, free: string) => string;
  /** The asks the own lines' row `lines` keeps beside the lines `names` (`[<name>]`): `[{name, line, at, actor}]`. */
  own_lines_asked: (lines: string, names: string) => string;
  /** Two rows of a set of texts, `{literals}`, joined: their union. */
  own_set_join: (a: string, b: string) => string;
  /** The told set's row, `{literals}`, kept to the keys of the records the own lines' row `lines` keeps. */
  own_seen_trim: (seen: string, lines: string) => string;
  /** The told set's key of a wait for `print`. */
  told_waits: (print: string) => string;
  /** `undefined` where the term reads `∅`. */
  fulfillment: (term: string, now: string, env: string) => number | undefined;
  link: (term: string, specs: string) => string;
  series_knots: (term: string, from: string, to: string, history: string) => string;
  term_json: (literal: string) => string;
  lifecycle: (kind: string, todo: string, at: string, actor: string, note: string) => string;
  /** `unescape_markup`: the prose behind escaped markup, or `undefined` for markup a person wrote. */
  prose: (markup: string) => string | undefined;
  /** `Local::Decisions`'s answer: the JSON of a box fold with the entries whose block is a decision alone. */
  local_decisions: (fold: string) => string;
  /** A fold of its own for `local_decisions`, which the worker calls to compile it where the page's thread will call it. */
  locals_rehearsal: () => string;
  /** The box's tripwire, `suzatary_base::tripwire`: the reason a compiled page is refused, or `undefined`. */
  suspicious: (html: string) => string | undefined;
  /** `prodrome::memo::name`: a node's content name. */
  memo_name: (own: string, children: string[]) => string;
  answer_key: (source: string) => string;
  /** `Erasure::for_good`'s sentence. */
  erase_warning: () => string;
  /** The decision of answering the card `proposal` with `tap` (a `storeset.Tap`, a typed value naming the key `to` it is sealed to
   * with the 32 bytes `entropy` drew), as its print. */
  decide_answer: (proposal: string, at: string, actor: string, tap: string, entropy: Uint8Array) => string;
  /** The decision of the ask `ask` (a page's `Act` of the box, as JSON), as its print. */
  decide_ask: (ask: string, at: string, actor: string) => string;
  /** The event, a canonical print, that a decision's print makes as an object of its store. */
  decision_event: (decision: string) => string;
  /** `{standing, settling}` of a journal row's `tried` and what its store says (`Seen`), as JSON. */
  decision_reading: (tried: string, seen: string, hold: string, now: number) => string;
  /** `{hash, text}`: the `Signed`, refused unless `signature` verifies. */
  signed: (object: string, key: string, signature: string) => string;
  /** Why a text is no topic (`Topic::new`'s refusal), or `undefined` for a topic. */
  topic_refusal: (text: string) => string | undefined;
}

export interface Todos {
  verify: () => string;
  /** `verify`, history beneath the epoch read as before signatures: the box's own reading. */
  verify_history: () => string;
  fold: (at: string | null, untrusted: string) => string;
  /** The box's fold answer, priced through `chain` and `others`. */
  list: (at: string | null, untrusted: string, chain: string, others: Chains) => string;
  /** `thirty::Days` of todo `id` of chain `chain` at `at`, priced through `chains`. */
  thirty: (id: string, at: string, untrusted: string, chain: string, chains: Chains) => string;
  /** The events that revise todo `id` from what the replica holds of it, as the box spells them. */
  confirm: (id: string, at: string, actor: string, untrusted: string, note: string) => string;
  undo: (id: string, at: string, actor: string, untrusted: string) => string;
  redo: (id: string, at: string, actor: string, untrusted: string) => string;
  /** A `Spelled` of a new todo (a `NewTodo`) or of a change (an `UpdateTodo`). */
  add: (add: string, setting: string, at: string, actor: string, untrusted: string) => string;
  update: (update: string, setting: string, at: string, actor: string, untrusted: string) => string;
  /** A `Spelled` of a `Membership`: the revision of its group. */
  regroup: (membership: string, setting: string, at: string, actor: string, untrusted: string) => string;
  /** A `Spelled` of a `Levelled`: the situation's new level and its reason. */
  level: (levelled: string, setting: string, at: string, actor: string, untrusted: string) => string;
  /** A `Spelled` of a `Moved`: one revision of the todo's effects. */
  moves: (moved: string, setting: string, at: string, actor: string, untrusted: string) => string;
  /** A `Spelled` of a completion: the completion, then the levels its moves write. */
  complete: (todo: string, note: string, setting: string, at: string, actor: string, untrusted: string) => string;
  /** A `Spelled` of a cancellation: it and the levels a missed deadline leaves. */
  cancel: (todo: string, note: string, setting: string, at: string, actor: string, untrusted: string) => string;
  append: (event: string, genesis: string | null) => string;
  key_added: (actor: string, key: string) => string;
  /** `trusted`, `untrusted` or `revoked` under `root`. */
  standing: (root: string | null, actor: string, key: string) => string;
  provenance: (root: string | null) => string;
  free: () => void;
}

/** What a hand-over says and does; each answer JSON. A `told` is the device's told set, `[<key>]`. */
export interface Telling {
  /** `{type: "Stop", said}` or `{type: "Refuse"}` after a post that failed with HTTP `status` (`undefined`: none). */
  failed: (noun: string, status: number | undefined, why: string) => string;
  /** `{said, seen}` after a move, given the store's `refusals()` before and after it and its `waiting()`; `told`
   * `undefined` where the device keeps none for the store. */
  settled: (noun: string, before: string, refusals: string, waiting: string, told: string | undefined) => string;
  /** `{said, seen}` after a load. */
  loaded: (noun: string, refusals: string, waiting: string, told: string) => string;
}

/** What a store of objects answers a hand-over (`written`), the box's alone as a tab's. */
export interface Posted {
  since: () => string;
  /** `[[{hash, literal, keys}]]`: what the tab wrote and may post, in posts the box takes whole; `keys` each slot's. */
  unsent: () => string;
  answered: (receipt: string) => Stepped;
  /** `names` refused for good in the box's words. */
  refuse: (names: string, reason: string) => Stepped;
  /** `[{hash, reason}]`: what the box refused for good. */
  refusals: () => string;
  /** `[<name>, …]`: the unsent changes no signature covers. */
  unsigned: () => string;
  /** The device's `Signed` of a change, kept unsent. */
  signed: (literal: string) => Stepped;
}

/** A store whose writes the asks may refuse. */
export interface Refusable {
  /** The asks' refusals of this store's writes, held as refused; none where nothing moved. */
  refused_in: (asks: ObjectStore) => Stepped | undefined;
}

/** A store this tab writes, as the stores' table says (`Written`): what the box has not taken yet too. */
export interface Written extends Posted {
  /** `[{hash, reason, literal, words}]`: what the box has not taken yet, in its rule's words. */
  waiting: () => string;
  /** `[{hash, standing}]`: each write the box has not taken or has refused (`Writes::held`), a signature counted with what it signs. */
  held_writes: () => string;
  /** `Seen` as JSON: what the store says of the object that spells the event `event`, a canonical print; it reads no register. */
  holds_event: (event: string) => string;
  /** When a write dated ahead may be posted again, in milliseconds on this device's clock, given the seconds it reads
   * ahead of the box's; `undefined` for never. */
  due: (ahead: number | undefined, now: number) => number | undefined;
  /** The frame of letting `names` and what rests on them go, taken once kept. */
  let_go: (names: string) => Uint8Array;
  /** `[<name>, …]`: the writes the box can never take as they are, since a later epoch holds nothing they rest on. */
  stranded: () => string;
}


/** A store of objects the core holds (`object_rows::Store`); each move answers its frame. */
export interface Replicated extends Posted, Pulls {
  heads: () => string;
  behind: (heads: string) => boolean;
  piece: (answer: string, fetchedAt: number) => Uint8Array;
  land: () => Stepped;
  start_over: () => Stepped;
  /** Whether the landed row holds all it says it holds. */
  closed: () => boolean;
  /** `[{hash, literal}]`: `events` (JSON prints) each sealed as a `Change` over the kept reading and the changes before
   * it, made and not taken; none for a twin. */
  append: (events: string) => string;
  /** The frame of `literals` (JSON) written as the tab's own, taken once kept (`apply`). */
  writing: (literals: string) => Uint8Array;
  version: () => number;
  tips: () => string;
  free: () => void;
}

export interface ObjectStore extends Replicated {
  readings: (at: string | null, untrusted: string) => string;
  since: () => string;
}

/** A todo chain the core holds (`chain::Chain`), under the policy the box serves it with. */
export interface ChainStore extends Replicated, Written, Literals {
  /** `{untrusted, root}`, or `null` before the box spoke. */
  policy: () => string;
  /** Whether the box holds all of it, and it all the box said it holds. */
  settled: () => boolean;
  /** The heads the box last said, JSON, or `null` before it spoke. */
  box_heads: () => string;
  /** The page's `Unsent` reading, printed. */
  unsent_reading: () => string;
  /** The reading of what stands; the caller frees it. */
  todos: () => Todos;
  /** How the heads `a` stand to `b` over what stands. */
  order: (a: string, b: string) => string;
  /** `{type: "Admitted"}`, or `{type: "Pending" | "Refused", why}`: whether an act written as `actor` and signed by `key`
   * (`undefined`: none kept) would be taken, read off what stands under the root the box names. Pending reads admitted
   * after an exchange if the box has since trusted the key. */
  admission: (actor: string, key: string | undefined) => string;
  /** `made` with the unsent signatures that sign one of it (JSON names). */
  made_through: (made: string) => string;
  /** Of the heads `now` after `was`, those not in `made` (JSON names). */
  elsewhere: (was: string, now: string, made: string) => string;
}

/** A store the core holds as a skeleton, whose literals it holds by name (`object_rows::Store::hold`). */
export interface Literals {
  /** `add` (`[{hash, text}]`, each admitted against its name) held and `drop` (`[<name>]`) let go: what it moved. */
  hold: (add: string, drop: string) => string;
  /** `[<name>]`: every literal held. */
  held: () => string;
  /** `[<name>]`: every object the skeleton names. */
  named: () => string;
  /** `{first, rest}`, each `[{hash, size}]`: the objects a reading reads that are not held, those it reads first first. */
  lacking: () => string;
}

/** The inbox the core holds (`inbox_rows::Proposals`): the box's skeleton of it, the literals fetched by name and the
 * taps this tab wrote. A reading is of every object a fold reads, or it throws for want of the content `lacking` names. */
export interface Proposals extends Replicated, Written, Literals {
  readings: (at: string | null, untrusted: string) => string;
  inbox: (at: string, chains: Chains, memory?: string) => Printed;
  /** `rows` (`[ProposalRow]`, as the box drew them) with each tap as this tab holds it. */
  taps: (rows: string, decisions: string) => string;
  /** Whether the card `decision` answers no longer asks for an answer, or is gone; throws where the inbox does not read. */
  card_ended: (decision: string) => boolean;
}

export interface Chains {
  hold_chain: (name: string, chain: ChainStore) => string;
  drop: (name: string) => void;
  /** The set at `at`, read once, to link every term of one reading. */
  linker: (specs: string, at: string) => Linker;
  free: () => void;
}

/** The set at one instant, read once: a term linked through it binds as the box binds a row. */
export interface Linker {
  link: (term: string) => string;
  free: () => void;
}

/** The readings a page prices its list through, kept while their name stands (`app/wasm/src/readings.rs`). */
export interface Readings {
  /** `{type: "Read", reading, at, specs, functions}` of `todos`, the chain `chain` at version `set` of `chains`. */
  read: (todos: Todos, chains: Chains, chain: string, set: string, at: string, untrusted: string) => string;
  /** The list's tree of `members` grouped `by`, each node priced through `basis`. */
  tree: (basis: string, members: string, by: string) => string;
  free: () => void;
}

// A chain the box has not yet said whom it believes, or one still waiting for objects, is not held, and leaves nothing
// out of a reading: its own reading answers that it is not held, and the sync mark says what it waits for.
const Held = (chain: string): d.Decoder<excluded.Told> =>
  d.alt(
    d.map(d.lit("Unheld"), () => excluded.NOTHING),
    d.alt(
      d.map(obj<{ why: string }>({ why: str }), (h) => excluded.told(excluded.NONE, [{ chain, why: h.why }])),
      d.map(Tipped, (t) => excluded.told(t.excluded)),
    ),
  );

export function holdIn(chains: Chains, name: string, chain: ChainStore): excluded.Told {
  return checked("hold", chains.hold_chain(name, chain), Held(name));
}

/** What the box said a chain is read under, none before it spoke. */
export type Policy = { readonly untrusted: readonly string[]; readonly root: string | null };
const PolicyOf = d.nullable(d.obj<Policy>({ untrusted: d.arr(d.str), root: d.nullable(d.str) }));
export const policyOf = (chain: ChainStore): Policy | null => checked("policy", chain.policy(), PolicyOf);

/** The heads the box last said of a chain, none before it spoke. */
export const boxHeadsIn = (chain: ChainStore): readonly string[] | null => checked("box_heads", chain.box_heads(), d.nullable(d.arr(d.str)));

/** What the tab wrote that the box has not taken, as the page draws it. */
const UnsentAct = d.oneOf<Unsent>({ Sending: null, AwaitingTrust: null });
const UnsentOf = d.obj<UnsentRead>({
  todos: d.rec(UnsentAct),
  acts: d.arr(d.obj<UnsentRead["acts"][number]>({ todo: d.str, name: d.str, at: d.str })),
  refused: d.arr(d.obj<UnsentRead["refused"][number]>({ name: d.str, words: d.str, todo: d.str, why: d.str })),
  stranded: d.num,
  losses: d.arr(d.str),
  waiting: d.num,
});
export const unsentIn = (chain: ChainStore): UnsentRead => checked("unsent", chain.unsent_reading(), UnsentOf);


export const orderIn = (chain: ChainStore, a: readonly string[], b: readonly string[]): Order =>
  checked("order", chain.order(JSON.stringify(a), JSON.stringify(b)), payload.Order);

/** One move of the lines' rows; freed once read. */

/** A line this tab sealed: the move of its own lines (as a `Stepped` reads), its name and its conversation. */
export interface Sealed extends Stepped {
  readonly type: "Sealed";
  readonly name: string;
  readonly conversation: string;
}

/** Nothing sealed, for a cause a pull may cure, in that cause's sentence. */
export interface Unheld {
  readonly type: "Unheld";
  readonly why: string;
  free: () => void;
}

/** The lines a tab holds; a slot without its key reads as missing. What this tab wrote is handed over as every
 * store a tab writes is (`written`), each step of it the device's record of the own lines. */
export interface Lines extends Written, Refusable, Pulls {
  /** `asked` sealed by `actor` at `at`, its keys drawn from `entropy`: kept unsent and read at once; or, where a pull
   * may cure what kept it from being sealed, that cause's sentence. */
  seal: (asked: string, at: string, actor: string, entropy: Uint8Array) => Sealed | Unheld;
  /** The device's record of own lines taken: `{moved, unread, fresh}`, `fresh` how many were new here or raised an answer. */
  take_own: (records: string) => string;
  /** `[{hash, literal, line}]`: each own write the box took, by its answer or by the rows. */
  own_taken: () => string;
  /** `[<name>, …]`: the own lines the box does not hold that rest on a line a later epoch removed and nobody acted on, each after those it rests on; none until the rows are whole. */
  stranded: () => string;
  /** The box's answer to an own line: `"Unsent"`, `{"Refused": {kind, reason}}` or `"Taken"`. */
  answer: (name: string) => string;
  /** The person acted on the refusals of the own lines `[<name>]`: what it moved. */
  acted: (names: string) => string;
  /** `{free: [<print>], refused: [<name>]}`: every own record the device may let go, and the names of those let go as
   * refused, which it keeps as acted on; the told refusals `[<print>]` given. */
  releasable: (told: string) => string;
  /** The box's sentence where the box refused a line of this device's in `id`; `pulled` once a pull ended whole. */
  refused_topic: (id: string, pulled: boolean) => string | undefined;
  hold: (add: string, drop: string) => void;
  /** `hold` of literals already checked against their names, so none is hashed again: the conversations they moved. */
  hold_admitted: (add: string, drop: string) => string;
  /** Of `[<id>]`, those held whole. */
  whole_of: (ids: string) => string;
  held: () => string;
  version: () => number;
  since: () => string;
  heads: () => string;
  behind: (heads: string) => boolean;
  /** A skeleton answer kept as a piece: its frame. */
  piece: (answer: string, keys: string, fetchedAt: number) => Uint8Array;
  land: () => Stepped;
  start_over: () => Stepped;
  /** Whether the landed row holds all it says it holds. */
  closed: () => boolean;
  /** The keys let go from every row, each line whose every key is gone kept as its husk. */
  forget: (gone: string) => Stepped;
  /** `[{hash, husk}]`: husks answered for prints, kept where no held key opens them. */
  take_husks: (given: string) => Stepped;
  husks: () => string;
  /** Of the blocks `[{key, copied}]`, each a device keeps, with its record: an answer block only while a held key seals each slot it copies. */
  copies: (asked: string) => string;
  /** Of the rows `[{key, seals}]`, the keys a device keeps: an answer block while every key its record names is held. */
  kept: (rows: string) => string;
  /** Whether a line the rows read is held with words each key of which is gone: one a purge husks. */
  husking: () => boolean;
  apply: (frame: Uint8Array) => string;
  rows: () => string;
  lacking: (scope: string) => string;
  lacks: (scope: string) => string;
  holds: (id: string) => boolean;
  owed: (told: string) => string;
  /** What the device keeps within the budget of the origin's quota, and what of it lacks its print. */
  plan: (quota: number | undefined) => string;
  list: (inbox: Proposals) => string;
  /** `{list, need, words}`: `list`, the title lines the rows `drawn` (JSON) last drew with words lack, and the rows read. */
  listing: (inbox: Proposals, drawn: string) => string;
  /** Whether a round of conversation `id` touches the reference `about`; false where it is not held whole. */
  talks: (id: string, about: string) => boolean;
  conversation: (
    id: string,
    inbox: Proposals,
    before: string | undefined,
    limit: string | undefined,
    about: string | undefined,
    memory: string | undefined,
  ) => string;
  /** `asked` is `{before?, limit?, about?, from?}` and `offsets` the zone's `[{from, minutes}]`, as JSON. */
  window: (id: string, inbox: Proposals, asked: string, memory: string | undefined, page: string, whole: boolean) => Printed;
  /** `whole`: the device's pull of the skeleton has ended whole, so it names every conversation. */
  search: (q: string, whole: boolean) => string;
  /** The node of every line the newest `pages` pages of the stream read, by the skeleton alone. */
  chosen: (topics: TopicReading, chosen: string, pages: number) => string;
  snapshot: () => Uint8Array;
  /** The replica replaced by a snapshot, then `frames`: the conversations moved. */
  load: (bytes: Uint8Array | undefined, frames: Uint8Array) => string;
  stream: (topics: TopicReading, chosen: string, pages: number) => Printed;
  excluded: () => string;
  free: () => void;
}

export type TopicStore = ObjectStore & Written & Refusable;

/** The asks store: what this tab asks of the box, and what the box answered. */
export type AskStore = ObjectStore & Written & Refusable & {
  /** Whether the latest asking of the ask that `decision` makes waits for the box's answer. */
  waits_for: (decision: string) => boolean;
  /** Each ask a page draws, as JSON `{asked: [{act, asking, standing}]}`: the latest asking of each, and where it stands. */
  asked: () => string;
};

/** A reading printed whole for a page, and beside it the little the worker reads of it (`said`, JSON). */
export interface Printed {
  readonly text: Uint8Array;
  readonly said: string;
  free: () => void;
}

export interface TopicReading {
  bar: () => string;
  /** `[<event>, …]`: what makes the reading hold `write`, a JSON `topics.Write`, none where it already does. */
  plan: (write: string, at: string, actor: string) => string;
  free: () => void;
}

/** Not an `ApiError`: an API failure means ask again, a core failure means fall back and say so. */
export class CoreError extends Error {}


interface Glue extends Core {
  default: (init: { module_or_path: WebAssembly.Module }) => Promise<unknown>;
}

/** The module, compiled while it downloads. The tab compiles it once, in the worker, which hands the module to the page. */
export const compile = (): Promise<WebAssembly.Module> => WebAssembly.compileStreaming(fetch(new URL("./prodrome_bg.wasm", import.meta.url).href));

/** A core of its own over a compiled module: the glue's import runs beside the wait for the module. */
export const instantiate = async (module: Promise<WebAssembly.Module>): Promise<Core> => {
  try {
    const [glue, compiled] = await Promise.all([import("./prodrome.js") as Promise<unknown> as Promise<Glue>, module]);
    await glue.default({ module_or_path: compiled });
    return glue;
  } catch (error: unknown) {
    // Loaded only on a failure, so the worker's bundle, which reads no page, evaluates none of the page's modules.
    void import("../app/beacon").then((b) => b.default.tell("core", error));
    throw new CoreError(`the core could not be loaded: ${String(error)}`);
  }
};

export const unansweredOf = (core: Core, asks: AskStore, proposals: Proposals, lines: Lines, at: string): readonly string[] =>
  checked("unanswered", core.unanswered(asks, proposals, lines, at), d.arr(d.str));

function checked<T>(what: string, text: string, decoder: d.Decoder<T>): T {
  const r = d.json(decoder)(text);
  if (r.type === "Val") return r.v;
  throw new CoreError(`${what}: unexpected shape (${r.e})`);
}



export type CoreVerdict = VerifiedPayload;


const { str, num, arr, nullable, obj } = d;
const Appended = d.map(
  obj<{ hash: string; objects: { hash: string; text: string }[] }>({
    hash: str,
    objects: arr(obj<{ hash: string; text: string }>({ hash: str, text: str })),
  }),
  (a): Appended => ({ hash: a.hash, objects: a.objects.map((o) => ({ hash: o.hash, literal: o.text })) }),
);


export interface Named {
  hash: string;
  literal: string;
}

export function objectsOf(links: readonly Named[]): string {
  return JSON.stringify(links.map((link) => ({ hash: link.hash, text: link.literal })));
}

/** The objects cross into the module once per question, and its memory is freed however the question ends. */
function asked<T>(core: Core, links: readonly Named[], ask: (todos: Todos) => T): T {
  const read = core.Todos.fromKeeper(objectsOf(links));
  try {
    return ask(read);
  } finally {
    read.free();
  }
}

/** A reading and what it left out (Prodrome SPEC law 44): a function of the objects, asked once per holding. */
export type Read<A> = A & { readonly excluded: excluded.T };

const Tipped = obj<{ excluded: excluded.T }>({ excluded: excluded.decoder });

export function verifyObjects(core: Core, links: readonly Named[]): CoreVerdict {
  return checked("verify", asked(core, links, (t) => t.verify_history()), payload.VerifiedPayload);
}

// The Wasm's `registers` is not wrapped: `entries` carries each row's conflicts.

/** A stored print read back as JSON by the core; a parser here would be a second grammar. */
export function termJson(core: Core, literal: string): SpecNode {
  return checked("term_json", core.term_json(literal), payload.SpecNode);
}

/** Todo `id`'s thirty days at `at`, to the millisecond, priced through `chains` as a row of `chain`. */
export const thirtyOf = (todos: Todos, chains: Chains, untrusted: readonly string[], chain: string, id: string, at: string): text.Text<Days> =>
  text.said(todos.thirty(id, at, JSON.stringify(untrusted), chain, chains));

/** The event `how` revises todo `id` by, spelled by the core from what the replica holds of it. */
export const revisionOf = (todos: Todos, how: Revision, id: string, at: string, actor: string, untrusted: readonly string[]): string => {
  const trusting = JSON.stringify(untrusted)
  switch (how.type) {
    case "Confirm":
      return todos.confirm(id, at, actor, trusting, how.note)
    case "Undo":
      return todos.undo(id, at, actor, trusting)
    case "Redo":
      return todos.redo(id, at, actor, trusting)
  }
}

export interface Setting {
  readonly chain: string
  readonly zone: string
}

/** The acts the core spells from the replica. */
export type Spellable =
  | Extract<Act, { readonly type: "Add" | "Update" | "Membership" | "Level" | "Moves" }>
  | { readonly type: "Complete" | "Cancel"; readonly todo: string; readonly note: string }

const spell = (todos: Todos, write: Spellable, where: string, at: string, actor: string, trusting: string): string => {
  switch (write.type) {
    case "Add":
      return todos.add(JSON.stringify(write.todo), where, at, actor, trusting)
    case "Update":
      return todos.update(JSON.stringify(write.update), where, at, actor, trusting)
    case "Membership":
      return todos.regroup(JSON.stringify(write.membership), where, at, actor, trusting)
    case "Level":
      return todos.level(JSON.stringify(write.level), where, at, actor, trusting)
    case "Moves":
      return todos.moves(JSON.stringify(write.moves), where, at, actor, trusting)
    case "Complete":
      return todos.complete(write.todo, write.note, where, at, actor, trusting)
    case "Cancel":
      return todos.cancel(write.todo, write.note, where, at, actor, trusting)
  }
}

export const spelledOf = (todos: Todos, write: Spellable, setting: Setting, at: string, actor: string, untrusted: readonly string[]): Spelled => {
  const [trusting, where] = [JSON.stringify(untrusted), JSON.stringify(setting)]
  return checked("spell", spell(todos, write, where, at, actor, trusting), payload.Spelled)
}

/** The box's own `GET …/fold`, from these objects. */
export function listOf(todos: Todos, at: string | null, untrusted: readonly string[], chain: string, others: Chains): FoldPayload {
  return checked("list", todos.list(at, JSON.stringify(untrusted), chain, others), payload.FoldPayload);
}


/** `Tended` is a pass at a recurring todo; a completion and a cancellation are spelled by `Spellable`. */
export type Lifecycle = "Completed" | "Cancelled" | "Reopened" | "Tended";

/** The core builds and prints the event; `at` is this browser's claim, which nothing clamps (`verify` reports it). */
export function lifecycleEvent(
  core: Core,
  kind: Lifecycle,
  todo: string,
  at: string,
  actor: string,
  note = "",
): string {
  return core.lifecycle(kind, todo, at, actor, note);
}

/** The act's name and new object, or nothing for a twin. */
export interface Appended {
  hash: string;
  objects: Named[];
}

/** `event` as a `Change` over its todo's heads in `todos`. */
export function appendTo(todos: Todos, event: string): Appended {
  return checked("append", todos.append(event, null), Appended);
}


export type Standing = "trusted" | "untrusted" | "revoked";
const Standing = d.oneOf<Standing>({ trusted: null, untrusted: null, revoked: null });

export type Provenance = ProvenanceRow;

/** The `Signed` the core printed for a signature this browser made, after checking it verifies. */
export function signedObject(core: Core, object: string, key: string, signature: string): Named {
  return checked("signed", core.signed(object, key, signature), d.map(payload.SignedObject, (o) => ({ hash: o.hash, literal: o.text })));
}

export function keyAdded(core: Core, links: readonly Named[], actor: string, key: string): string {
  return asked(core, links, (t) => t.key_added(actor, key));
}

export function standingIn(todos: Todos, root: string | null, actor: string, key: string): Standing {
  return checked("standing", JSON.stringify(todos.standing(root, actor, key)), Standing);
}

export function standingOf(core: Core, links: readonly Named[], root: string | null, actor: string, key: string): Standing {
  return asked(core, links, (t) => standingIn(t, root, actor, key));
}

export function provenanceOf(core: Core, links: readonly Named[], root: string | null): Provenance[] {
  return checked("provenance", asked(core, links, (t) => t.provenance(root)), d.arr(payload.ProvenanceRow));
}


/** What was asked; the rest of its literal is the box's to read. */
export interface Asked {
  kind: "Asked" | "Offered" | "Noticed";
  proposal: string;
  at: string;
  actor: string;
}

/** A register's maximal writes, each named by its object: one is a value, more a conflict, none unwritten. */
export interface Write<V> {
  hash: string;
  value: V;
}

export const readingOf = <V>(ws: readonly Write<V>[]): register.Reading<V> => register.of(ws.map((w) => w.value));

export interface ProposalReading {
  genesis: string | null;
  proposal: string;
  registers: { content: Write<Asked>[]; state: Write<Phase>[] };
}

const Asked = obj<Asked>({ kind: d.oneOf({ Asked: null, Offered: null, Noticed: null }), proposal: str, at: str, actor: str });
const written = <V>(value: d.Decoder<V>): d.Decoder<Write<V>[]> => arr(obj<Write<V>>({ hash: str, value }));
const ProposalReadings = obj<Read<{ readings: ProposalReading[] }>>({
  excluded: excluded.decoder,
  readings: arr(
    obj<ProposalReading>({
      genesis: nullable(str),
      proposal: str,
      registers: obj<ProposalReading["registers"]>({ content: written(Asked), state: written(payload.Phase) }),
    }),
  ),
});

export function proposalReadings(proposals: Proposals, at: string | null, untrusted: readonly string[]): Read<{ readings: ProposalReading[] }> {
  return checked("readings", proposals.readings(at, JSON.stringify(untrusted)), ProposalReadings);
}


export interface Window {
  before?: number;
  limit?: number;
  about?: string;
}

const shown = (n: number | undefined): string | undefined => (n === undefined ? undefined : String(n));

/** A rendered block a device keeps, beside the keys whose words it copies: the record a purge forgets it by. */
export type Recorded = { readonly key: string; readonly seals: readonly string[] };
const Recorded: d.Decoder<Recorded> = obj<Recorded>({ key: str, seals: arr(str) });

export const excludedOf = (s: { tips: () => string }): excluded.T => checked("tips", s.tips(), Tipped).excluded;
export const linesLeft = (lines: Lines): excluded.T => checked("excluded", lines.excluded(), Tipped).excluded;

/** What every reader left out once `reader` told `left`, or `null` when that did not move (`app/wasm/src/left_out.rs`). */
export interface LeftOut {
  told: (reader: string, left: string) => string | undefined;
  free: () => void;
}
export const toldIn = (l: LeftOut, reader: string, left: excluded.Told): excluded.Left | null => {
  const all = l.told(reader, JSON.stringify(left));
  return all === undefined ? null : checked("left out", all, excluded.leftDecoder);
};

/** The worker's table of rendered blocks, and the rules over the device's rows (`app/wasm/src/memo.rs`). */
export interface Blocks {
  ask: (keys: string) => string;
  loaded: (rows: string) => void;
  held: (answers: string) => string;
  answered: (asked: string) => string;
  swept: (held: string, kept: string) => string;
  free: () => void;
}

/** What the table answers a key: its words, none because the box answered it twice differently, or a key it does not hold,
 * which the device's row may. */
export type OnTable = { readonly type: "Held"; readonly html: string } | { readonly type: "Disputed" } | { readonly type: "Gap"; readonly key: string };
const OnTableAll: d.Decoder<OnTable[]> = arr(d.sum<OnTable, "type">("type", { Held: { html: str }, Disputed: {}, Gap: { key: str } }));
export const askedOf = (b: Blocks, keys: readonly string[]): readonly OnTable[] => checked("blocks asked", b.ask(JSON.stringify(keys)), OnTableAll);

export type Words = { readonly key: string; readonly html: string };
export const loadedInto = (b: Blocks, rows: readonly Words[]): void => b.loaded(JSON.stringify(rows));

/** A row the device keeps beside its words: what the sweep and the budget read. */
export type Meta = { readonly key: string; readonly bytes: number; readonly used: number; readonly seals: readonly string[] };

/** What the host does to a device's row: write the answer's words under `key` with these fields, or delete it. */
export type Do =
  | { readonly type: "Put"; readonly key: string; readonly html: string; readonly bytes: number; readonly used: number; readonly seals: readonly string[] }
  | { readonly type: "Delete"; readonly key: string };
export type Plan = { readonly found: string[]; readonly does: readonly Do[] };
const PlanOf: d.Decoder<Plan> = obj<Plan>({
  found: arr(str),
  does: arr(
    d.sum<Do, "type">("type", { Put: { key: str, html: str, bytes: num, used: num, seals: arr(str) }, Delete: { key: str } }),
  ),
});
export type Joined = {
  readonly answers: readonly Words[];
  readonly recorded: readonly Recorded[];
  readonly rows: readonly Meta[];
  readonly stored: readonly Words[];
  readonly now: number;
  readonly budget: number;
};
export const answeredBy = (b: Blocks, joined: Joined): Plan => checked("blocks answered", b.answered(JSON.stringify(joined)), PlanOf);
export const heldBy = (b: Blocks, answers: readonly Words[]): string[] => checked("blocks held", b.held(JSON.stringify(answers)), arr(str));
export const sweptBy = (b: Blocks, held: readonly string[], kept: readonly string[]): string[] =>
  checked("blocks swept", b.swept(JSON.stringify(held), JSON.stringify(kept)), arr(str));

/** A sync as the page draws it: bytes under way and their sentence, or what a chain still waits for. */
export type BarLine =
  | { readonly type: "Syncing"; readonly said: string; readonly done: number; readonly needed: number }
  | { readonly type: "Waiting"; readonly said: string };
const BarLines: d.Decoder<BarLine[]> = arr(d.sum<BarLine, "type">("type", { Syncing: { said: str, done: num, needed: num }, Waiting: { said: str } }));

/** What happened to a store's or a chain's sync, as `app/wasm/src/bars.rs` reads it. */
export type SyncTold =
  | { readonly of: "Store"; readonly name: stores.Name; readonly event: stores.Sync }
  | { readonly of: "Chain"; readonly name: string; readonly event: stores.Sync }
  | { readonly of: "Lacks"; readonly chain: string; readonly objects: number }
  | { readonly of: "Anew"; readonly chain: string };

/** `told`: the lines to draw once a sync's event moved them, `undefined` when they did not (`app/wasm/src/bars.rs`). */
export interface Bars {
  told: (told: string) => string | undefined;
  free: () => void;
}
export const barsToldIn = (b: Bars, told: SyncTold): readonly BarLine[] | null => {
  const all = b.told(JSON.stringify(told));
  return all === undefined ? null : checked("sync bars", all, BarLines);
};

/** The reading set's name and the chains whose version moved since it was last named (`app/wasm/src/session.rs`). */
export interface Session {
  moved: (held: string) => string;
  kept: (name: string, version: number) => void;
  drawn: () => string;
  drew: (words: string) => void;
  free: () => void;
}
export type Moved = { readonly set: string; readonly changed: readonly string[] };
export const movedIn = (s: Session, held: readonly (readonly [string, number])[]): Moved =>
  checked("moved", s.moved(JSON.stringify(held)), obj<Moved>({ set: str, changed: arr(str) }));
export const drawnIn = (s: Session): readonly string[] => checked("drawn", s.drawn(), arr(str));

/** A conversations list asked for: what to do after each read of it and each fetch (`app/wasm/src/relist.rs`). */
export interface Relist {
  listed: (need: string) => string;
  fetched: (came: boolean) => void;
  free: () => void;
}
export type Relisting = { readonly type: "Fetch"; readonly need: readonly string[] } | { readonly type: "Answer" };
const Relisting: d.Decoder<Relisting> = d.sum<Relisting, "type">("type", { Fetch: { need: arr(str) }, Answer: {} });
export const listedIn = (r: Relist, need: readonly string[]): Relisting => checked("relist", r.listed(JSON.stringify(need)), Relisting);

/** Why a conversation is not read: the box refused its topic, a whole pull found none of it, or none has ended yet. */
export type Withheld = { readonly type: "Absent" } | { readonly type: "Unheard" } | { readonly type: "Refused"; readonly why: string };
export type Seeking = { readonly type: "Read" } | { readonly type: "Pull" } | { readonly type: "Say"; readonly said: Withheld };
const Seeking: d.Decoder<Seeking> = d.sum<Seeking, "type">("type", {
  Read: {},
  Pull: {},
  Say: { said: d.sum<Withheld, "type">("type", { Absent: {}, Unheard: {}, Refused: { why: str } }) },
});
export const seekFirst = (core: Core, holds: boolean, refused: string | undefined): Seeking => checked("seek", core.seek_first(holds, refused), Seeking);
export const seekPulled = (core: Core, holds: boolean, refused: string | undefined, whole: boolean): Seeking =>
  checked("seek", core.seek_pulled(holds, refused, whole), Seeking);

const memoryOf = (memory: MemoryPayload | null): string | undefined => (memory === null ? undefined : JSON.stringify(memory));

/** A model's answer's block, by the conversation it is in, as the box renders it: `key` is the one it keeps its HTML under,
 * and `copied` the slot of the turn it was drawn for, where the device read that turn whole. */
export type AnsweredBlock = { readonly conversation: string; readonly source: string; readonly key: string; readonly copied: BlockCopied };
const AnsweredBlocks: d.Decoder<AnsweredBlock[]> = arr(obj<AnsweredBlock>({ conversation: str, source: str, key: str, copied: payload.BlockCopied }));

/** The text a page parses, and what the worker reads beside it. */
export type Beside<T, S> = { readonly text: text.Text<T>; readonly said: S };

function said<T, S>(what: string, read: Printed, decoder: d.Decoder<S>): Beside<T, S> {
  try {
    return { text: text.of(read.text), said: checked(what, read.said, decoder) };
  } finally {
    read.free();
  }
}

/** Said beside it: the chains it was priced without. */
export const inboxOf = (proposals: Proposals, at: string, memory: MemoryPayload | null, chains: Chains): Beside<InboxProposalsPayload, InboxProposalsPayload["failed"]> =>
  said("inbox", proposals.inbox(at, chains, memoryOf(memory)), arr(payload.FailedChain));

/** The list, the title lines the rows a list last drew with words (`drawn`) lack now, and the rows it draws with words. */
export type Listing = { readonly list: ConversationsPayload; readonly need: readonly SkeletonNode[]; readonly words: readonly string[] };
export const listingOf = (lines: Lines, inbox: Proposals, drawn: readonly string[]): Listing =>
  checked("listing", lines.listing(inbox, JSON.stringify(drawn)), obj<Listing>({ list: payload.ConversationsPayload, need: arr(payload.SkeletonNode), words: arr(str) }));

export const conversationOf = (lines: Lines, inbox: Proposals, id: string, window: Window, memory: MemoryPayload | null): ConversationPayload =>
  checked("conversation", lines.conversation(id, inbox, shown(window.before), shown(window.limit), window.about, memoryOf(memory)), payload.ConversationPayload);

/** A window as a page asks for it: the core's, and the first turn it must reach back to. */
export type AskedWindow = Window & { readonly from?: number };
/** A card the box draws, and the print of the row it draws it from. */
export type Drawing = { readonly from: string; readonly row: ProposalRow };
export type WindowSaid = {
  readonly about: WindowAbout;
  readonly blocks: readonly AnsweredBlock[];
  readonly drawn: readonly ProposalRow[];
  readonly drawing: readonly Drawing[];
  readonly receipts: number;
};
const WindowSaid: d.Decoder<WindowSaid> = obj<WindowSaid>({
  about: d.oneOf({ Asked: null, Quiet: null, Unheard: null }),
  blocks: AnsweredBlocks,
  drawn: arr(payload.ProposalRow),
  drawing: arr(obj<Drawing>({ from: str, row: payload.ProposalRow })),
  receipts: num,
});

/** The window grouped into rounds on the days `offsets` read; said beside it, what the worker dresses it with. `whole`: a
 * pull has ended whole, so a reference no round touches is quiet. */
export const windowOf = (
  lines: Lines,
  inbox: Proposals,
  id: string,
  asked: AskedWindow,
  memory: MemoryPayload | null,
  offsets: readonly Offset[],
  whole: boolean,
  given: readonly Drawing[],
  decisions: object,
): Beside<GroupedWindow, WindowSaid> =>
  said("window", lines.window(id, inbox, JSON.stringify(asked), memoryOf(memory), JSON.stringify({ offsets, given, decisions }), whole), WindowSaid);

/** Whether conversation `id` holds a round about `about`: one boolean crosses, whatever the conversation holds. */
export const talksOf = (lines: Lines, id: string, about: string): boolean => lines.talks(id, about);

export const searchOf = (lines: Lines, q: string, whole: boolean): SearchPayload => checked("search", lines.search(q, whole), payload.SearchPayload);

export const WHOLE_SCOPE: SkeletonScope = { type: "Whole" };
export const TITLES_SCOPE: SkeletonScope = { type: "Titles" };
export const conversationScope = (id: string): SkeletonScope => ({ type: "Conversations", ids: [id] });

export const lackingIn = (held: Lines, scope: SkeletonScope): readonly SkeletonNode[] =>
  checked("lacking", held.lacking(JSON.stringify(scope)), arr(payload.SkeletonNode));

/** When a node's object was written: a line's instant, or null for structure, which a whole fetch takes first. */
export const writtenAt = (n: SkeletonNode): string | null => (n.header.node === "line" ? n.header.at : null);

export const lacksIn = (held: Lines, scope: SkeletonScope): { readonly nodes: number; readonly lines: number } =>
  checked("lacks", held.lacks(JSON.stringify(scope)), obj<{ nodes: number; lines: number }>({ nodes: num, lines: num }));

/** Every dead key held: what a purge forgets. */
export const owedOf = (lines: Lines, told: readonly string[]): readonly string[] => checked("owed", lines.owed(JSON.stringify(told)), arr(str));

export const movedOf = (said: string): "All" | readonly string[] => checked("moved", said, d.alt(d.lit("All"), arr(str)));

export const planOf = (lines: Lines, quota: number | undefined): { readonly keep: readonly string[]; readonly ahead: readonly SkeletonNode[] } =>
  checked("plan", lines.plan(quota), obj<{ keep: string[]; ahead: SkeletonNode[] }>({ keep: arr(str), ahead: arr(payload.SkeletonNode) }));

export const chosenOf = (lines: Lines, topics: TopicReading, chosen: readonly string[], pages: number): readonly SkeletonNode[] =>
  checked("chosen", lines.chosen(topics, JSON.stringify(chosen), pages), arr(payload.SkeletonNode));

/** Said beside it: every block of its rounds' answers. Null while the lines held are too few to say any round. */
export const streamOf = (lines: Lines, topics: TopicReading, chosen: readonly string[], pages: number): Beside<StreamPayload, readonly AnsweredBlock[]> | null => {
  const read = lines.stream(topics, JSON.stringify(chosen), pages);
  return read === undefined ? null : said("stream", read, AnsweredBlocks);
};

export const barOf = (topics: TopicReading): text.Text<TopicsPayload> => text.said(topics.bar());

export const heldOf = (lines: Lines): readonly string[] => checked("held", lines.held(), arr(str));

export const copiesOf = (lines: Lines, asked: readonly { readonly key: string; readonly copied: BlockCopied }[]): readonly Recorded[] =>
  checked("copies", lines.copies(JSON.stringify(asked)), arr(Recorded));

export const keptOf = (lines: Lines, rows: readonly Recorded[]): readonly string[] => checked("kept", lines.kept(JSON.stringify(rows)), arr(str));

export const husksOf = (lines: Lines): readonly string[] => checked("husks", lines.husks(), arr(str));

// The names a core holds prints of, a view of the core's answer read again whenever its moves move.
const views = new WeakMap<Lines, { readonly version: number; readonly names: ReadonlySet<string> }>();

/** The names of `names` whose print the core does not hold: the one answer to "is this fetched yet". */
export function lackingOf(lines: Lines, names: readonly string[]): ReadonlySet<string> {
  const version = lines.version();
  const known = views.get(lines);
  const view = known !== undefined && known.version === version ? known : { version, names: new Set(heldOf(lines)) };
  views.set(lines, view);
  return new Set(names.filter((n) => !view.names.has(n)));
}

/** Literals the content's admission checked, held without hashing them again: the one caller of `hold_admitted`
 * (`scripts/web-static.sh`), so only an admitted row reaches the path that does not hash. */
/** Of the conversations `ids`, those the core holds whole: every line and every node they rest on. */
export const wholeOf = (lines: Lines, ids: readonly string[]): readonly string[] => checked("whole", lines.whole_of(JSON.stringify(ids)), arr(str));

export const holdAdmitted = (lines: Lines, rows: readonly content.Admitted[]): readonly string[] =>
  checked("held", lines.hold_admitted(objectsOf(rows.map(content.rowOf)), "[]"), arr(str));

const Needed = obj<content.Named>({ hash: str, size: num });
const Lacking = obj<{ first: content.Named[]; rest: content.Named[] }>({ first: arr(Needed), rest: arr(Needed) });

/** Literals the content's admission checked, held by a store of skeleton nodes: the one caller of its `hold`. What it moved. */
export const holdLiterals = (store: Literals, rows: readonly content.Admitted[]): "All" | readonly string[] =>
  movedOf(store.hold(JSON.stringify(rows.map(content.rowOf).map((r) => ({ hash: r.hash, text: r.literal }))), "[]"));

/** The literals a store's core holds of `names` let go. */
export const letGoLiterals = (store: Literals, names: readonly string[]): void => void store.hold("[]", JSON.stringify(names));

export const heldLiterals = (store: Literals): readonly string[] => checked("held", store.held(), arr(str));
export const namedLiterals = (store: Literals): readonly string[] => checked("named", store.named(), arr(str));

/** The objects a reading reads that the core does not hold the literal of: those it reads first, then the rest. */
export const lackingLiterals = (store: Literals): { readonly first: readonly content.Named[]; readonly rest: readonly content.Named[] } =>
  checked("lacking", store.lacking(), Lacking);
