// The box in `index.html` the notice is drawn in, and what it stands clear of. The notice itself is the framework's
// (`prosopon/toast.ts`), and `components.css` draws it.
import notices from "../prosopon/toast";
import { byId } from "./dom";
import time from "../app/time";

// The page under a notice changes while it stands (a composer grows, the person moves to another page), so what it
// stands clear of is followed until the notice leaves or a newer one takes its place.
let unfollow = (): void => {};

// An element out of the document, or hidden, has no box, and counts as absent.
const boxOf = (e: Element | null): DOMRect | null => (e !== null && e.getClientRects().length > 0 ? e.getBoundingClientRect() : null);

// The span of the tile the notice came from, and how far that tile's foot, or a composer's top where that is higher,
// stands above the window's foot: the properties `.toast` reads. With no tile (a refusal heard by the drain, a page the
// person has left) the notice spans the window and clears every composer in view.
function anchored(box: HTMLElement, n: notices.Notice): void {
  const within = n.type === "Act" ? (n.within ?? null) : null;
  const view = byId("view");
  const place = (): void => {
    const tile = boxOf(within);
    const composers = [...((tile && within) || view).querySelectorAll(".compose")];
    const under = [tile?.bottom, ...composers.map((c) => boxOf(c)?.top)]
      .flatMap((y) => (y === undefined ? [] : [Math.max(window.innerHeight - y, 0)]));
    const props: Record<string, string> = {
      "--toast-left": tile ? `${Math.max(tile.left, 0)}px` : "",
      "--toast-right": tile ? `${Math.max(window.innerWidth - tile.right, 0)}px` : "",
      "--toast-end": under.length === 0 ? "" : `${Math.max(...under)}px`,
    };
    const moved = Object.entries(props).filter(([name, value]) => box.style.getPropertyValue(name) !== value);
    // An empty value removes the property.
    for (const [name, value] of moved) box.style.setProperty(name, value);
    // `floor.watch` reads where a notice stands when the page's elements change, not its style.
    if (moved.length > 0) (box.append(""), box.lastChild?.remove());
    // What grows above a composer that is not yet stuck to the foot moves it down, so its parent is followed too.
    for (const e of [within, ...composers, ...composers.map((c) => c.parentElement)]) if (e) sizes.observe(e);
  };
  const follow = (): void => (box.hidden ? unfollow() : place());
  unfollow();
  const sizes = new ResizeObserver(follow);
  const pages = new MutationObserver(follow);
  pages.observe(view, { subtree: true, childList: true, attributes: true, attributeFilter: ["hidden", "class"] });
  unfollow = () => (sizes.disconnect(), pages.disconnect());
  place();
}

const host = notices.host({ box: () => byId("toast"), now: time.now, anchor: anchored, changed: () => {} });

/** The answer to what the person just did, in the tile `within` when it came from one. */
export const toast = host.act;

/** What moved without the person. */
export const aside = host.aside;
