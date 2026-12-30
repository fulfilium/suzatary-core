// The box in `index.html` the notice is drawn in. The notice itself is the framework's (`prosopon/toast.ts`): it
// stands where its layer puts it, and `components.css` draws it. Whenever no notice stands, the box holds the line of
// the rows that wait on a page ("N new", or "N updates" where no row is new, with Show).
import notices from "../prosopon/toast";
import { byId, el } from "./dom";
import announce from "../prosopon/announce";
import floor from "../prosopon/floor";
import names from "../prosopon/names";
import time from "../app/time";
import type { News } from "../wire/generated/viewtree";

type Waiting = Exclude<News, { readonly type: "None" }>;
// What waits on each page, by its root; the line counts the rows across the pages, and Show shows them all.
const waiting = new Map<Element, { readonly news: Waiting; readonly show: () => void }>();
let lineOn = false;
let lineWords = "";

const rowsOf = (type: Waiting["type"]): number =>
  [...waiting.values()].reduce((n, h) => (h.news.type === type ? n + h.news.rows : n), 0);

// Changed rows are counted only where no row is new: a new row is what the person misses.
const said = (): string | null => {
  const [fresh, changed] = [rowsOf("New"), rowsOf("Changed")];
  if (fresh > 0) return `${fresh} new`;
  return changed > 0 ? `${changed} update${changed === 1 ? "" : "s"}` : null;
};

// The line stands only where no notice does; a notice over it hides it, and it comes back after.
function line(): void {
  const box = byId("toast");
  if (!box.hidden && !lineOn) return;
  for (const root of [...waiting.keys()]) if (!root.isConnected) waiting.delete(root);
  const words = said();
  lineOn = words !== null;
  if (words === null) {
    lineWords = "";
    // The words stay in the box, which fades with them and takes no press.
    box.inert = true;
    box.hidden = true;
    return;
  }
  if (words !== lineWords) {
    lineWords = words;
    const button = el("button", { type: "button", class: names.of("toastact") }, "Show");
    // Read at the press: the same words may stand for another page's rows.
    button.addEventListener("click", () => [...waiting.values()].forEach(h => h.show()));
    box.replaceChildren(words, button);
    announce.shared().say(words, "Polite");
  }
  floor.answer(box, undefined);
  // A notice that ends leaves the box inert while it fades, and the line's Show has to be pressed.
  box.inert = false;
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

/** What moved without the person. Not said where the line waits on a page: it says the same, and its Show is not to be covered. */
export function aside(message: string): void {
  if (![...waiting.keys()].some(root => root.isConnected)) host.aside(message);
}

/** What waits on the page at `within`. */
export function news(news: News, show: () => void, within: HTMLElement): void {
  if (news.type === "None") waiting.delete(within);
  else waiting.set(within, { news, show });
  line();
}
