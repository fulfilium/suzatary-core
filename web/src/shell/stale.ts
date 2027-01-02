// A cache is honest only while the page says which moment its numbers are from, which is also why `sw.ts` keeps only the shell.

import { el } from "../view/dom";
import act from "../view/act";
import type { StaleBanner } from "../wire/generated/pages";

export namespace stale {
  // Retry is an act built once, so a redraw never re-enables a press in flight; the banner is already the report, so a
  // failed retry says nothing more.
  export const install = (bar: HTMLElement, retry: () => Promise<unknown>): ((b: StaleBanner) => void) => {
    const message = el("span", { class: "stalewhat" });
    bar.replaceChildren(message, act.view({ label: "Retry", cls: "staleretry", run: () => retry(), failed: () => {} }));
    return b => {
      bar.hidden = b.type === "Hidden";
      if (b.type === "Shown" && message.textContent !== b.text) message.replaceChildren(b.text);
    };
  };
}
export default stale
