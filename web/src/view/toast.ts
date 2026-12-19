// One line over the foot of where the person is: the answer to their act (a refusal in the server's words, an Undo
// within `undo.ts`'s window), or an aside about what moved without them. It is fixed, so it moves no content: above the
// tab bar on a phone, at the foot of the tile that made it, else of the window (`.toast` in style.css).

import { byId, el } from "./dom";
import { UNDO_WINDOW_MS, undoStillLive } from "../todo/undo";
import time from "../app/time";
import announce from "../prosopon/announce";

const DWELL_MS = 6000;

export interface ToastAction {
  readonly label: string;
  readonly onClick: () => void;
  // How long the button stays (ms), where it is not `undo.ts`'s window.
  readonly lasts?: number;
}

// The line of readings a page holds back ("2 updates", with Show): it stands in the same box whenever no notice does.
// Each page that holds some reports its rows by its root; the line counts them all and Show shows them all.
const waiting = new Map<Element, { readonly rows: number; readonly show: () => void }>();

// An aside never replaces an act's notice while it dwells: it waits, the newest alone, until that notice ends. An act's
// notice is shown at once.
export namespace notice {
  export type Notice =
    | { readonly type: "Act"; readonly message: string; readonly action?: ToastAction; readonly within?: Element }
    | { readonly type: "Aside"; readonly message: string };
  export type Act = Extract<Notice, { type: "Act" }>;

  export type T =
    | { readonly type: "Hidden" }
    | { readonly type: "Shown"; readonly notice: Notice; readonly until: number }
    | { readonly type: "Holding"; readonly notice: Act; readonly until: number; readonly aside: string };

  // `Ended`: the dwell ran out, or the person used the button.
  export type Event = { readonly type: "Offered"; readonly notice: Notice; readonly at: number } | { readonly type: "Ended"; readonly at: number };

  export const HIDDEN: T = { type: "Hidden" };

  const dwell = (n: Notice): number => (n.type === "Act" && n.action !== undefined ? (n.action.lasts ?? UNDO_WINDOW_MS) : DWELL_MS);
  const shownFor = (n: Notice, at: number): T => ({ type: "Shown", notice: n, until: at + dwell(n) });

  const ended = (t: T, at: number): T => {
    switch (t.type) {
      case "Hidden":
      case "Shown":
        return HIDDEN;
      case "Holding":
        return shownFor({ type: "Aside", message: t.aside }, at);
    }
  };

  export const step = (t: T, e: Event): T => {
    if (e.type === "Ended") return ended(t, e.at);
    const now = t.type !== "Hidden" && e.at >= t.until ? ended(t, t.until) : t;
    const n = e.notice;
    switch (now.type) {
      case "Hidden":
        return shownFor(n, e.at);
      case "Shown":
        if (n.type === "Aside" && now.notice.type === "Act") return { type: "Holding", notice: now.notice, until: now.until, aside: n.message };
        return shownFor(n, e.at);
      case "Holding":
        return n.type === "Aside" ? { ...now, aside: n.message } : { type: "Holding", notice: n, until: e.at + dwell(n), aside: now.aside };
    }
  };

  export const shown = (t: T): Notice | null => (t.type === "Hidden" ? null : t.notice);
}

let state: notice.T = notice.HIDDEN;
let clearing = 0;
// What the box holds now: a notice, the standing line (by its words), or nothing.
let drawnNow: notice.Notice | string | null = null;

const standing = (): { readonly words: string; readonly show: () => void } | null => {
  for (const root of [...waiting.keys()]) if (!root.isConnected) waiting.delete(root);
  const held = [...waiting.values()];
  const rows = held.reduce((n, h) => n + h.rows, 0);
  return rows === 0 ? null : { words: `${rows} ${rows === 1 ? "update" : "updates"}`, show: () => held.forEach(h => h.show()) };
};

function lineDrawn(words: string, show: () => void): (string | HTMLElement)[] {
  const button = el("button", { type: "button", class: "toastact" }, "Show");
  button.addEventListener("click", show);
  return [words, button];
}

function drawn(n: notice.Notice): (string | HTMLElement)[] {
  if (n.type === "Aside" || n.action === undefined) return [n.message];
  const action = n.action;
  const shownAt = time.now();
  const button = el("button", { type: "button", class: "toastact" }, action.label);
  button.addEventListener("click", () => {
    // A click that raced the timeout by a tick fires nothing.
    if (!undoStillLive(shownAt, time.now())) return;
    settle({ type: "Ended", at: time.now() });
    action.onClick();
  });
  return [n.message, button];
}

// How far a composer's top stands above the window's foot. A sticky one stands at its stuck place wherever the page is
// scrolled, so a line drawn before the page reached its foot still clears it.
function stands(compose: Element): number {
  const rect = compose.getBoundingClientRect();
  const style = getComputedStyle(compose);
  const stuck = style.position === "sticky" ? Number.parseFloat(style.bottom) : Number.NaN;
  return Number.isNaN(stuck) ? window.innerHeight - rect.top : stuck + rect.height;
}

let anchoredTo: { within: Element | null; compose: Element | null; n: notice.Notice | null } = { within: null, compose: null, n: null };

// The tile's span of the window, and how far its foot stands above the window's, as the properties `.toast` reads; the
// window's own when there is none. A composer in the page of the notice lifts it clear of that composer.
function anchored(box: HTMLElement, n: notice.Notice | null): void {
  const within = n !== null && n.type === "Act" && n.within?.isConnected === true ? n.within : null;
  // A notice no tile claimed (a refusal heard by the drain) clears the composer of the tile the person is working in.
  const page = within ?? document.activeElement?.closest(".tile") ?? document.querySelector("#view:not(.tiled)");
  const compose = page?.querySelector(".compose") ?? null;
  // Measured only when what it is measured against changed: a still frame reads no layout and writes no style.
  if (anchoredTo.within === within && anchoredTo.compose === compose && anchoredTo.n === n) return;
  anchoredTo = { within, compose, n };
  const tile = within?.getBoundingClientRect() ?? null;
  const composer = compose === null ? null : stands(compose);
  const end = tile === null && composer === null ? null : Math.max(tile === null ? 0 : window.innerHeight - tile.bottom, composer ?? 0);
  const props: Record<string, string | null> = {
    "--toast-left": tile && `${Math.max(tile.left, 0)}px`,
    "--toast-width": tile && `${Math.min(tile.right, window.innerWidth) - Math.max(tile.left, 0)}px`,
    "--toast-end": end === null ? null : `${end}px`,
  };
  for (const [name, value] of Object.entries(props)) value === null ? box.style.removeProperty(name) : box.style.setProperty(name, value);
}

// Redrawn only when the notice changes, so a button stays the one the person sees.
function settle(e: notice.Event): void {
  state = notice.step(state, e);
  draw();
  window.clearTimeout(clearing);
  if (state.type !== "Hidden") clearing = window.setTimeout(() => settle({ type: "Ended", at: time.now() }), Math.max(0, state.until - time.now()));
}

function draw(): void {
  const now = notice.shown(state);
  const line = now === null ? standing() : null;
  const want = now ?? line?.words ?? null;
  const box = byId("toast");
  if (want !== drawnNow) {
    drawnNow = want;
    anchoredTo = { within: null, compose: null, n: null };
    if (now !== null) box.replaceChildren(...drawn(now));
    else if (line !== null) (box.replaceChildren(...lineDrawn(line.words, line.show)), announce.shared().say(line.words, "Polite"));
    else box.replaceChildren();
  }
  // The line stands over no control either: it clears the composer of the page it speaks of, as a notice does, and the
  // page may have been drawn anew since the line was.
  if (want !== null) anchored(box, now);
  box.hidden = want === null;
}

/** The answer to what the person just did, in the tile `within` when it came from one. */
export function toast(message: string, action?: ToastAction, within?: Element): void {
  const act: notice.Act = { type: "Act", message, ...(action === undefined ? {} : { action }), ...(within === undefined ? {} : { within }) };
  settle({ type: "Offered", notice: act, at: time.now() });
}

/** What moved without the person. */
export function aside(message: string): void {
  settle({ type: "Offered", notice: { type: "Aside", message }, at: time.now() });
}

// When this device last began or finished an act of its person. What it brings about on another page (a deferral priced, a rule
// listed) is the person's own step, not an outside reading: for a few seconds a page that holds such a reading shows it at once.
const OWN_WRITE_MS = 6000;
let ownWriteAt = Number.NEGATIVE_INFINITY;
export function ownWrite(): void {
  ownWriteAt = time.now();
}

/** The rows a page holds back, by its root: 0 takes its share of the line away. A notice over the line hides it, and it comes back after. */
export function updates(rows: number, show: () => void, within: HTMLElement): void {
  if (rows > 0 && time.now() - ownWriteAt < OWN_WRITE_MS) {
    waiting.delete(within);
    queueMicrotask(show);
    draw();
    return;
  }
  rows === 0 ? waiting.delete(within) : waiting.set(within, { rows, show });
  draw();
}
