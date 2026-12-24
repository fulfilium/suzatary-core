// The box in `index.html` the notice is drawn in. The notice itself is the framework's (`prosopon/toast.ts`): it
// stands where its layer puts it, and `components.css` draws it. Whenever no notice stands, the box holds the line of
// readings a page holds back ("N updates", with Show).
import notices from "../prosopon/toast";
import { byId, el } from "./dom";
import announce from "../prosopon/announce";
import floor from "../prosopon/floor";
import time from "../app/time";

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
    // Read at the press: the same words may stand for another page's rows.
    button.addEventListener("click", () => [...waiting.values()].forEach(h => h.show()));
    box.replaceChildren(words, button);
    announce.shared().say(words, "Polite");
  }
  floor.answer(box, undefined);
  box.hidden = false;
}

const host = notices.host({
  box: () => byId("toast"),
  now: time.now,
  changed: () => {
    lineOn = false;
    lineWords = "";
    line();
  },
});

/** The answer to what the person just did, in the tile `within` when it came from one. */
export const toast = host.act;

/** What moved without the person. */
export const aside = host.aside;

/** Draws what a page holds back, as the line's Show does. */
export const drawWaiting = (within: Element): void => waiting.get(within)?.show();

/** The rows a page holds back, by its root: 0 takes its share of the line away. */
export function updates(rows: number, show: () => void, within: HTMLElement): void {
  if (rows === 0) waiting.delete(within);
  else waiting.set(within, { rows, show });
  line();
}
