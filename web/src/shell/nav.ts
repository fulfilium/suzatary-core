import app from "../app/app";
import { byId, el } from "../view/dom";
import marks from "../view/marks";
import type { NavItem, NavPick, NavView } from "../wire/generated/pages";
import type { Sheets } from "./keyboard";
import { THEMES, type Theme, labelFor, setTheme } from "../app/theme";

export namespace nav {
  /** One `.choice` of buttons, the radio pattern, as the pages' `Choice` draws it. */
  function choice(said: string, options: readonly { label: string; here: boolean; pick: () => void }[]): HTMLElement {
    return el(
      "div",
      { class: "choice", role: "radiogroup", "aria-label": said },
      ...options.map((o) =>
        el(
          "button",
          {
            type: "button",
            class: "tap",
            role: "radio",
            "aria-checked": o.here ? "true" : "false",
            onclick: () => {
              o.pick();
            },
          },
          o.label,
        ),
      ),
    );
  }

  /** Light, dark, or the machine's answer: three buttons, because a switch cannot say "keep following it". */
  function themeRow(here: Theme): HTMLElement {
    return el(
      "div",
      { class: "themerow" },
      el("span", { class: "themelabel" }, "Theme"),
      choice(
        "Theme",
        THEMES.map((value) => ({ label: labelFor(value), here: value === here, pick: () => setTheme(value) })),
      ),
    );
  }

  function tabLink(l: NavItem, kind: "tab" | "morelink"): HTMLElement {
    return el(
      "a",
      {
        class: l.active ? `${kind} active` : kind,
        href: l.href,
        "aria-current": l.active ? "page" : null,
        "aria-label": l.count === 0 ? null : `${l.label}, ${l.count} waiting`,
      },
      l.active ? marks.diamond() : null,
      el("span", { class: "tablabel" }, l.label),
      l.count === 0 ? null : el("span", { class: "tabbadge", "aria-hidden": "true" }, String(l.count)),
    );
  }

  const chainRow = (picks: readonly NavPick[], dispatch: (e: app.Event) => void): HTMLElement | null =>
    picks.length === 0
      ? null
      : el(
          "div",
          { class: "chainrow" },
          choice(
            "Which list",
            picks.map((p) => ({ label: p.label, here: p.here, pick: () => dispatch({ type: "Pinned", chain: p.name }) })),
          ),
        );

  /** A row of the More sheet that opens a sheet over the page, for a phone, which has no key for it: the More sheet shuts first, so it is not under what opens. */
  const opener = (label: string, open: () => void, dispatch: (e: app.Event) => void): HTMLElement =>
    el(
      "button",
      {
        type: "button",
        class: "moreopen",
        onclick: () => {
          dispatch({ type: "More", open: false });
          open();
        },
      },
      label,
    );

  const sameBut = (was: NavView, now: NavView) =>
    JSON.stringify({ ...was, more: { ...was.more, open: now.more.open } }) === JSON.stringify(now);

  /** Put `now` in the bar, and the More sheet in its own host: a sheet of the stack (`layers.ts`) stands outside the bar, whose blur would hold it. A toggle of the sheet alone keeps the nodes. */
  export function paint(bar: HTMLElement, now: NavView, was: NavView | null, dispatch: (e: app.Event) => void, sheets: Sheets): void {
    const host = byId("morelayer");
    const sheet = host.querySelector<HTMLElement>(".sheet-layer");
    const button = bar.querySelector<HTMLElement>("button.tab");
    if (was !== null && sheet !== null && button !== null && sameBut(was, now)) {
      sheet.hidden = !now.more.open;
      if (now.more.open) sheet.dataset.sheet = "More";
      else delete sheet.dataset.sheet;
      button.setAttribute("aria-expanded", now.more.open ? "true" : "false");
      return;
    }
    const more = el(
      "div",
      { class: "sheet-layer moresheet", id: "moresheet", hidden: !now.more.open, "data-sheet": now.more.open ? "More" : null, "data-opener": "more" },
      el("div", { class: "scrim" }),
      el(
        "div",
        { class: "sheet", role: "dialog", "aria-modal": "true", "aria-label": "More" },
        chainRow(now.more.picks, dispatch),
        ...now.more.places.map((l) => tabLink(l, "morelink")),
        el(
          "div",
          { class: "moreapp", role: "group", "aria-label": "This app" },
          el("p", { class: "morehead" }, "This app"),
          ...now.more.app.map((l) => tabLink(l, "morelink")),
          opener("Search and commands", () => sheets.find(), dispatch),
          opener("Keyboard shortcuts", () => sheets.keys(), dispatch),
          themeRow(now.more.theme),
        ),
      ),
    );
    const toggle = el(
      "button",
      {
        type: "button",
        class: now.more.on ? "tab active" : "tab",
        "aria-expanded": now.more.open ? "true" : "false",
        "aria-controls": "moresheet",
        "data-field": "more",
        "data-dismisses": "More",
        onclick: () => {
          dispatch({ type: "More", open: !app.now().more });
        },
      },
      now.more.on ? marks.diamond() : null,
      el("span", { class: "tablabel" }, "More"),
    );
    // A theme picked from the sheet redraws it; the keyboard stays on the pick it made.
    const picking = (document.activeElement?.closest(".themerow") ?? null) !== null;
    bar.replaceChildren(...now.tabs.map((l) => tabLink(l, "tab")), toggle);
    host.replaceChildren(more);
    if (picking) more.querySelector<HTMLElement>('.themerow [aria-checked="true"]')?.focus();
  }
}
export default nav
