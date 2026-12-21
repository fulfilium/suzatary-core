// The notice's place in this application: the box in `index.html`, and where `.toast` stands (style.css). The notice
// itself is the framework's (`prosopon/toast.ts`).

import notices from "../prosopon/toast";
import { byId } from "./dom";
import time from "../app/time";
import { UNDO_WINDOW_MS } from "../todo/undo";

// The tile's span of the window, and how far its foot stands above the window's, as the properties `.toast` reads; the
// window's own when there is none. A composer in the page of the notice lifts it clear of that composer.
function anchored(box: HTMLElement, n: notices.Notice): void {
  const within = n.type === "Act" && n.within?.isConnected === true ? n.within : null;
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

const host = notices.host({ box: () => byId("toast"), now: time.now, anchor: anchored, changed: () => {} });

/** The answer to what the person just did, in the tile `within` when it came from one. */
export const toast = (message: string, action?: { readonly label: string; readonly onClick: () => void; readonly lasts?: number }, within?: Element): void =>
  host.act(message, action && { ...action, lasts: action.lasts ?? UNDO_WINDOW_MS }, within);

/** What moved without the person. */
export const aside = host.aside;
