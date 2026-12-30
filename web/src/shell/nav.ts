import app from "../app/app";
import data from "../algebra/data";
import { byId, el } from "../view/dom";
import marks from "../view/marks";
import leaving from "../prosopon/leaving";
import names from "../prosopon/names";
import type { NavItem, NavPick, NavView, TabStanding } from "../wire/generated/pages";
import type { Sheets } from "./keyboard";
import { THEMES, type Theme, labelFor, setTheme } from "../app/theme";

export namespace nav {
  /** One `components::Choice` of buttons, in the markup the pages' `Choice` prints: a listbox, whose chosen option does nothing
   * when pressed. */
  function choice(said: string, options: readonly { label: string; here: boolean; pick: () => void }[]): HTMLElement {
    return el(
      "div",
      { class: names.of("choice"), role: "listbox", "aria-label": said },
      ...options.map((o) =>
        el(
          "button",
          {
            type: "button",
            class: names.of("tap"),
            role: "option",
            "aria-selected": o.here ? "true" : "false",
            onclick: o.here
              ? undefined
              : () => {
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

  const STANDS: { readonly [K in TabStanding]: string } = { Focused: " active", Shown: " shown", Away: "" };

  function tabLink(l: NavItem, kind: "tab" | "morelink"): HTMLElement {
    const said = [l.label, ...(l.count === 0 ? [] : [`${l.count} waiting`]), ...(l.stands === "Shown" ? ["also on the screen"] : [])];
    return el(
      "a",
      {
        class: `${kind}${STANDS[l.stands]}`,
        href: l.href,
        "aria-current": l.stands === "Focused" ? "page" : null,
        "aria-label": said.length === 1 ? null : said.join(", "),
      },
      l.stands === "Focused" ? marks.diamond() : null,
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
    data.same({ ...was, more: { ...was.more, open: now.more.open } }, now);

  const moreRows = (now: NavView, dispatch: (e: app.Event) => void, sheets: Sheets): readonly (HTMLElement | null)[] => [
    chainRow(now.more.picks, dispatch),
    ...now.more.places.map((l) => tabLink(l, "morelink")),
    el(
      "div",
      { class: "moreapp", role: "group", "aria-label": "This app" },
      el("p", { class: "morehead" }, "This app"),
      ...now.more.app.map((l) => tabLink(l, "morelink")),
      opener("Search and commands", () => sheets.find(), dispatch),
      themeRow(now.more.theme),
    ),
  ];

  /** The More sheet, in a host of its own outside the bar, whose blur would hold it. It stands in the page only while it is open, and a redraw of an open one keeps its layer, so it does not enter again. */
  function paintMore(now: NavView, dispatch: (e: app.Event) => void, sheets: Sheets): void {
    const stands = document.getElementById("moresheet");
    if (!now.more.open) {
      if (stands !== null) leaving.leave(stands);
      return;
    }
    const sheet = el(
      "div",
      { class: names.of("sheet"), "data-foot": "sheet", role: "dialog", "aria-modal": "true", "aria-label": "More" },
      ...moreRows(now, dispatch, sheets),
    );
    if (stands === null) {
      byId("morelayer").append(
        el("div", { class: `${names.of("sheet-layer")} moresheet`, id: "moresheet", "data-layer": "more", "data-opener": "more" }, el("div", { class: names.of("scrim") }), sheet),
      );
      return;
    }
    // A theme picked from the sheet redraws it; the keyboard stays on the pick it made.
    const picking = (document.activeElement?.closest(".themerow") ?? null) !== null;
    stands.querySelector(names.at(".sheet"))?.replaceChildren(...sheet.childNodes);
    if (picking) stands.querySelector<HTMLElement>('.themerow [aria-selected="true"]')?.focus();
  }

  /** Put `now` in the bar and in the More sheet. A toggle of the sheet alone keeps the bar's nodes. */
  export function paint(bar: HTMLElement, now: NavView, was: NavView | null, dispatch: (e: app.Event) => void, sheets: Sheets): void {
    paintMore(now, dispatch, sheets);
    const button = bar.querySelector<HTMLElement>("button.tab");
    if (was !== null && button !== null && sameBut(was, now)) {
      button.setAttribute("aria-expanded", now.more.open ? "true" : "false");
      return;
    }
    const toggle = el(
      "button",
      {
        type: "button",
        class: now.more.on ? "tab active" : "tab",
        "aria-expanded": now.more.open ? "true" : "false",
        "aria-controls": "moresheet",
        "data-field": "more",
        "data-dismisses": "more",
        onclick: () => {
          dispatch({ type: "More", open: !app.now().more });
        },
      },
      now.more.on ? marks.diamond() : null,
      el("span", { class: "tablabel" }, "More"),
    );
    bar.replaceChildren(...now.tabs.map((l) => tabLink(l, "tab")), toggle);
  }
}
export default nav
