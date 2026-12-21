// The notice's place in this application: the box in `index.html`, and where `.toast` stands (style.css). The notice
// itself is the framework's (`prosopon/toast.ts`). Whenever no notice stands, the box holds the line of readings a page
// holds back ("N updates", with Show).

import notices from "../prosopon/toast";
import { byId, el } from "./dom";
import announce from "../prosopon/announce";
import time from "../app/time";
import { UNDO_WINDOW_MS } from "../todo/undo";

// The tile's span of the window, and how far its foot stands above the window's, as the properties `.toast` reads; the
// window's own when there is none. A composer in the page of the notice lifts it clear of that composer.
function anchored(box: HTMLElement, n: notices.Notice | null): void {
  const within = n !== null && n.type === "Act" && n.within?.isConnected === true ? n.within : null;
  const tile = within?.getBoundingClientRect() ?? null;
  // A notice no tile claimed (a refusal heard by the drain) clears the composer of the tile the person is working in.
  const page = within ?? document.activeElement?.closest(".tile") ?? document.querySelector("#view:not(.tiled)");
  const composer = page?.querySelector(".compose")?.getBoundingClientRect() ?? null;
  const end = tile === null && composer === null ? null : Math.max(tile === null ? 0 : window.innerHeight - tile.bottom, composer === null ? 0 : window.innerHeight - composer.top);
  const props: Record<string, string | null> = {
    "--toast-left": tile && `${Math.max(tile.left, 0)}px`,
    "--toast-width": tile && `${Math.min(tile.right, window.innerWidth) - Math.max(tile.left, 0)}px`,
    "--toast-end": end === null ? null : `${end}px`,
  };
  for (const [name, value] of Object.entries(props)) value === null ? box.style.removeProperty(name) : box.style.setProperty(name, value);
}

// Each page that holds readings back reports them by its root; the line counts the rows held across the pages, and Show
// shows them all.
const waiting = new Map<Element, { readonly rows: number; readonly show: () => void }>();
let lineOn = false;
let lineWords = "";

// The line stands only where no notice does; a notice over it hides it, and it comes back after.
function line(): void {
  const box = byId("toast");
  if (!box.hidden && !lineOn) return;
  for (const root of [...waiting.keys()]) if (!root.isConnected) waiting.delete(root);
  const held = [...waiting.values()];
  const rows = held.reduce((n, h) => n + h.rows, 0);
  lineOn = rows > 0;
  if (!lineOn) {
    lineWords = "";
    box.replaceChildren();
    box.hidden = true;
    return;
  }
  const words = `${rows} update${rows === 1 ? "" : "s"}`;
  if (words !== lineWords) {
    lineWords = words;
    const button = el("button", { type: "button", class: "toastact" }, "Show");
    button.addEventListener("click", () => held.forEach(h => h.show()));
    box.replaceChildren(words, button);
    announce.shared().say(words, "Polite");
  }
  anchored(box, null);
  box.hidden = false;
}

const host = notices.host({
  box: () => byId("toast"),
  now: time.now,
  anchor: anchored,
  changed: () => {
    lineOn = false;
    lineWords = "";
    line();
  },
});

/** The answer to what the person just did, in the tile `within` when it came from one. */
export const toast = (message: string, action?: { readonly label: string; readonly onClick: () => void; readonly lasts?: number }, within?: Element): void =>
  host.act(message, action && { ...action, lasts: action.lasts ?? UNDO_WINDOW_MS }, within);

/** What moved without the person. */
export const aside = host.aside;

// While this device has an act of its person in flight or just answered, what that act brings about (a refusal, a price,
// a healed line) is the person's own step, not an outside reading, however late it comes: a page that holds such a
// reading shows it at once. The person scrolling takes the door shut again, for then they are reading, not waiting.
let answering = false;
const reading = (): void => {
  answering = false;
  for (const kind of SCROLLS) window.removeEventListener(kind, reading, true);
};
const SCROLLS = ["wheel", "touchmove"];
export function ownWrite(): void {
  if (answering) return;
  answering = true;
  for (const kind of SCROLLS) window.addEventListener(kind, reading, { capture: true, passive: true });
}

/** The rows a page holds back, by its root: 0 takes its share of the line away. */
export function updates(rows: number, show: () => void, within: HTMLElement): void {
  if (rows > 0 && answering) {
    waiting.delete(within);
    queueMicrotask(show);
  } else if (rows === 0) waiting.delete(within);
  else waiting.set(within, { rows, show });
  line();
}
