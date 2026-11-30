import { el } from "../view/dom";
import { closeOverlay, openOverlayName, overlayOpen, showOverlay } from "../view/overlay";
import type { KeyAction, Press, Route, Shortcut } from "../wire/generated/pages";
import type { ActionName } from "../todo/todos";
import address from "./address";
import desk from "./desk";

/** What a page can answer; a page with no cursor lets the key fall through to nothing rather than a guess. */
export interface KeyTarget {
  readonly move?: (by: number) => void;
  readonly open?: () => void;
  readonly close?: () => void;
  readonly act?: (name: ActionName) => void;
  /** Undo/redo the last event on whatever this page calls "focused". */
  readonly undo?: () => void;
  readonly redo?: () => void;
  readonly focusSearch?: () => void;
  readonly add?: () => void;
  /** True when the page consumed the Escape (it closed its own sheet, say). */
  readonly escape?: () => boolean;
  /** The page's element: while the focus is in a tile that does not hold it, its keys are not this page's. */
  readonly within?: Element;
}

const NOBODY: KeyTarget = {};
// The actions a page answers, as against the shell's own (help, the palette, `g`, Escape over an overlay).
const PAGE_KEYS: ReadonlySet<KeyAction["type"]> = new Set(["Move", "Open", "Close", "Act", "Undo", "Redo", "Search", "Add"]);
let target: KeyTarget = NOBODY;

export function setKeyTarget(next: KeyTarget): void {
  target = next;
}

/** Only the page that registered may clear it, so a page destroyed late cannot take its successor's keyboard. */
export function clearKeyTarget(mine: KeyTarget): void {
  if (target === mine) target = NOBODY;
}

/** Whether no page holds the keys: the one a page drawn again may take them back from. */
export function keysFree(): boolean {
  return target === NOBODY;
}

/** What the current page answers; the palette offers exactly this. */
export function keyTarget(): KeyTarget {
  return target;
}

// Registered rather than imported: `palette.ts` reads this module's target, so importing it back would be a cycle.
let palette: (() => void) | null = null;

export function setPaletteOpener(open: () => void): void {
  palette = open;
}

function typing(node: Element | null): boolean {
  if (node === null) return false;
  if (node instanceof HTMLInputElement || node instanceof HTMLTextAreaElement || node instanceof HTMLSelectElement) {
    return true;
  }
  return node instanceof HTMLElement && node.isContentEditable;
}

const SHORTCUT_SHEET = "shortcuts";

// The views module's keymap and its sheet (`app/pages/src/keys.rs`): no key means anything before it has loaded, and no
// page is drawn before then.
let keymap: (p: Press) => KeyAction | null = () => null;
let sheet: readonly Shortcut[] = [];

/** The shortcuts, from the same table the keys are read by. */
export function toggleShortcuts(): void {
  if (openOverlayName() === SHORTCUT_SHEET) {
    closeOverlay();
    return;
  }
  showOverlay(
    SHORTCUT_SHEET,
    "Keyboard shortcuts",
    el(
      "div",
      { class: "shortcuts" },
      el("h2", { class: "overlaytitle" }, "Keyboard"),
      el(
        "dl",
        { class: "shortcutlist" },
        sheet.map((row) => [el("dt", null, el("kbd", null, row.keys)), el("dd", null, row.what)]),
      ),
      el("p", { class: "legend" }, "Keys are ignored while a field has the keyboard — except Escape, which leaves it."),
    ),
  );
}

/** The prefix expires, so a stray `g` cannot swallow a key pressed a minute later. */
const PREFIX_MS = 1500;

function run(action: KeyAction): boolean {
  switch (action.type) {
    case "Move":
      if (target.move === undefined) return false;
      target.move(action.by);
      return true;
    case "Open":
      if (target.open === undefined) return false;
      target.open();
      return true;
    case "Close":
      if (target.close === undefined) return false;
      target.close();
      return true;
    case "Act":
      if (target.act === undefined) return false;
      target.act(action.name);
      return true;
    case "Undo":
      if (target.undo === undefined) return false;
      target.undo();
      return true;
    case "Redo":
      if (target.redo === undefined) return false;
      target.redo();
      return true;
    case "Search":
      if (target.focusSearch === undefined) return false;
      target.focusSearch();
      return true;
    case "Add":
      if (target.add === undefined) return false;
      target.add();
      return true;
    case "Escape":
      // The top thing open is what Escape means, whatever page is under it.
      if (overlayOpen()) return closeOverlay();
      return target.escape?.() ?? false;
    case "Help":
      toggleShortcuts();
      return true;
    case "Palette":
      if (palette === null) return false;
      palette();
      return true;
    case "Go":
      address.navigate({ type: "Push", url: action.href });
      return true;
    case "Arm":
      return true;
  }
}

// `here` is the page the desk read the address as, none before the first.
export function installKeyboard(here: () => Route | null, views: Promise<desk.Asks>): void {
  void views.then((glue) => {
    keymap = (press) => desk.ask(glue, { type: "Key", press });
    sheet = desk.ask(glue, { type: "Shortcuts" });
  });
  let armed = false;
  let expiry = 0;
  document.addEventListener("keydown", (event: KeyboardEvent) => {
    if (event.isComposing) return;
    // Enter on a focused button is that button's press.
    if (event.key === "Enter" && document.activeElement?.closest("button") != null) return;
    // A page's keys act only where the focus is in its own tile, or in none, so the secretary beside the list moves no cursor of it.
    const tile = document.activeElement?.closest("#view > .tile") ?? null;
    const elsewhere = tile !== null && target.within !== undefined && !tile.contains(target.within);
    const action = keymap({
      key: event.key,
      typing: typing(document.activeElement),
      armed,
      modified: event.ctrlKey || event.metaKey || event.altKey,
      here: here(),
    });
    window.clearTimeout(expiry);
    armed = false;
    if (action === null) return;
    if (elsewhere && PAGE_KEYS.has(action.type)) return;
    if (action.type === "Arm") {
      armed = true;
      expiry = window.setTimeout(() => {
        armed = false;
      }, PREFIX_MS);
    }
    // A key nobody answered stays the browser's: `/` with no search is its quick find.
    if (run(action)) event.preventDefault();
  });
}
