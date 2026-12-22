// The box in `index.html` the notice is drawn in, and what it stands clear of. The notice itself is the framework's
// (`prosopon/toast.ts`), and `components.css` draws it.
import notices from "../prosopon/toast";
import { byId } from "./dom";
import time from "../app/time";

// Places the notice on screen again. A composer grows after the notice is drawn (a refusal's words, a second line of
// the question), so its size is followed for as long as the notice is the newest.
let place = (): void => {};
const sizes = new ResizeObserver(() => place());

// The span of the tile the notice came from, and how far that tile's foot, or its composer's top where that is higher,
// stands above the window's foot: the properties `.toast` reads. A notice from no tile (a refusal heard by the drain)
// clears the composer of the tile the person is working in.
function anchored(box: HTMLElement, n: notices.Notice): void {
  const within = n.type === "Act" && n.within?.isConnected === true ? n.within : null;
  const page = within ?? document.activeElement?.closest(".tile") ?? document.querySelector("#view:not(.tiled)");
  const composer = page?.querySelector(".compose") ?? null;
  place = (): void => {
    const tile = within?.getBoundingClientRect() ?? null;
    const under = [tile?.bottom, composer?.isConnected === true ? composer.getBoundingClientRect().top : undefined]
      .flatMap((y) => (y === undefined ? [] : [Math.max(window.innerHeight - y, 0)]));
    const props: Record<string, string | null> = {
      "--toast-left": tile && `${Math.max(tile.left, 0)}px`,
      "--toast-right": tile && `${Math.max(window.innerWidth - tile.right, 0)}px`,
      "--toast-end": under.length === 0 ? null : `${Math.max(...under)}px`,
    };
    for (const [name, value] of Object.entries(props)) value === null ? box.style.removeProperty(name) : box.style.setProperty(name, value);
  };
  sizes.disconnect();
  // The composer's parent too: what grows above a composer that is not yet stuck to the foot moves it down.
  for (const e of [within, composer, composer?.parentElement]) if (e) sizes.observe(e);
  place();
}

const host = notices.host({ box: () => byId("toast"), now: time.now, anchor: anchored, changed: () => {} });

/** The answer to what the person just did, in the tile `within` when it came from one. */
export const toast = host.act;

/** What moved without the person. */
export const aside = host.aside;
