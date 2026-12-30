// The pages' wasm module (`app/pages`), copied beside the bundle by `build-web.sh`: declared so `tsc` resolves
// `import("./views.js")` while esbuild keeps it external.

/** The JSON of the answer to the JSON of a `ShellAsk` (`app/pages/src/shell.rs`). */
export function ask(json: string): string;

/** `tiles::kept` (`app/tiles/src/running.rs`): JSON of `{running, tiles, behind, keep}` in, of each running page's fate out. */
export function running_kept(json: string): string;

/** `suzatary_api::fold_key` (`app/api/src/fold_key.rs`): JSON of `[[chain, heads | null], …]` in; undefined while a chain is unheard. */
export function fold_key(known: string): string | undefined;

/** `suzatary_api::fold_key::until_ms`: the epoch milliseconds a fold's `next.at` names; throws on a text that is no ISO instant. */
export function fold_until(at: string): number;

/** The circuit of one field of Typst source (`sourcefield::SourceField`, `viewtree::export_circuit!` in `app/pages/src/lib.rs`): JSON of a `SourceEvent` in, of a `SourceStep` out. */
export class Editor {
  constructor();
  /** JSON of the `SourceReading` it opens with. */
  reading(): string;
  step(event: string): string;
  free(): void;
}

/** The fold on screen (`app/pages/src/onscreen.rs`, `viewtree::export_circuit!`): JSON of an `OnscreenEvent` in, of an `OnscreenFold` out. */
export class Onscreen {
  constructor();
  /** JSON of null when the event changes nothing. */
  step(event: string): string;
  /** JSON of a `Wake`, for JSON of a `WakeAsk`. */
  wake(ask: string): string;
  /** JSON of a `StaleBanner`, for JSON of a `BannerAsk`. */
  banner(ask: string): string;
  free(): void;
}

/** The app's one stack of sheets (`app/pages/src/layers.rs`, `viewtree::export_circuit!`): JSON of a stack event in, of what it tells out. */
export class Stacking {
  constructor();
  /** JSON of the `StackReading` it opens with. */
  reading(): string;
  step(event: string): string;
  free(): void;
}

/** A share that settles to a new one (`components::Settle`, `viewtree::export_circuit!`): JSON of a `SettleEvent` in, of a `Settle` out. */
export class Settling {
  constructor();
  step(event: string): string;
  /** JSON of the `Share` drawn at an instant, for JSON of that instant. */
  shown(at: string): string;
  free(): void;
}

/** `viewtree::stays` (`app/viewtree/src/paint.rs`): the places in `now` of the keys that stay put when `old` becomes `now`. */
export function keyed_stays(old: string[], now: string[]): Uint32Array;

/** Once per tab. */
export default function init(init: { module_or_path: Response | BufferSource | WebAssembly.Module }): Promise<unknown>;

/** A page as `viewtree::export_element!` makes it. */
declare class Page {
  /** Throws when the JSON does not read as the page's flags. */
  constructor(flags: string);
  /** Once. */
  first(): Uint8Array;
  /** undefined when the input names an ask the page no longer holds. */
  input(json: string): Uint8Array | undefined;
  reply(json: string, text: Uint8Array): Uint8Array | undefined;
  /** undefined when no handler took the event. `at` is the element that took it, which the host marks busy. */
  event(id: number, on: number, words: string, at: number | undefined): Uint8Array | undefined;
  /** The current view drawn from nothing, for a new painter. */
  fresh(): Uint8Array;
  /** A JSON array, since last asked. */
  effects(): string;
  /** A JSON array of `SubPatch`es, since last asked: applied before the effects of the same steps. */
  subs(): string;
  /** The name of the ask a handle stands for; undefined once it stands for none. */
  asked(handle: number): string | undefined;
  /** The person wrote `object`: it is pending until a state that holds it is heard. */
  wrote(object: string): Uint8Array | undefined;
  /** The host will not answer the effect that carries the handle: the patches that clear what waited on it. */
  let_go(handle: number): Uint8Array;
  /** The first row in view and every painted element in view, by id; the patches of the held readings that this lets through. */
  look(anchor: number | undefined, ids: Uint32Array): Uint8Array | undefined;
  /** Takes the held readings, in order, whatever they move. */
  show(): Uint8Array | undefined;
  /** JSON of the `News` the held readings bring. */
  news(): string;
  /** The first row the last `show` brought that is out of view, by id. */
  next_new(): number | undefined;
  /** The page is off the screen: it builds no view until its next `show`. */
  hide(): void;
  free(): void;
  /** `{"flags": …, "inputs": […]}` (`Hosted::rehearsal`), or undefined for a page that has none. */
  static rehearsal(): string | undefined;
}

export class MailPage extends Page {}
export class MessagePage extends Page {}
export class ThreadPage extends Page {}
export class MemoryPage extends Page {}
export class AboutPage extends Page {}
export class CalendarPage extends Page {}
export class BriefingsPage extends Page {}
export class BriefingPage extends Page {}

export class SettingsPage extends Page {}
export class InboxPage extends Page {}
export class SecretaryPage extends Page {}
export class ConversationPage extends Page {}
export class ConversationsPage extends Page {}
export class StripPage extends Page {}
/** The sheet over the pages: the palette or the shortcuts (`app/pages/src/sheet.rs`). */
export class SheetPage extends Page {}
/** An address nothing is routed at (`app/pages/src/unknown.rs`). */
export class UnknownPage extends Page {}
/** A todo's page (`app/pages/src/todo.rs`). */
export class TodoPage extends Page {}
/** The list (`app/pages/src/todos.rs`). */
export class TodosPage extends Page {}
/** The list drawn by Typst (`app/pages/src/typstlist.rs`). */
export class TypstPage extends Page {}

/** The tiles of the app's pages (`app/pages/src/desk.rs`), the one application, as `viewtree::export_application!` makes
 * it: its flags are `DeskFlags`, its inputs `DeskSaid`, its effects `Navigate`s. */
export class Desk extends Page {
  /** JSON of the address, `#` first: it moved, by any cause. */
  changed(url: string): Uint8Array;
  /** JSON of `Requested`: a link followed or an open asked. */
  requested(request: string): Uint8Array;
  /** The line between the tiles keyed `before` and `after` taken where JSON of a `Pull` says, and kept. */
  pull(before: number, after: number, by: string): Uint8Array;
  /** JSON of the `Shown` while that line is held there: nothing is kept. */
  pulling(before: number, after: number, by: string): string;
}
