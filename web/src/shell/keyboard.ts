import type { ActName, KeyAction, KeyKind, Keyed, Navigate, Press, Route } from "../wire/generated/pages";
import names from "../prosopon/names";
import desk from "./desk";

/** What a page can answer; a page with no cursor lets the key fall through to nothing rather than a guess. */
export interface KeyTarget {
  readonly move?: (by: number) => void;
  readonly open?: () => void;
  readonly close?: () => void;
  readonly act?: (name: ActName) => void;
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

/** The page that holds the keys, for a sheet to give back. */
export function keyTarget(): KeyTarget {
  return target;
}

function typing(node: Element | null): boolean {
  if (node === null) return false;
  if (node instanceof HTMLInputElement || node instanceof HTMLTextAreaElement || node instanceof HTMLSelectElement) {
    return true;
  }
  return node instanceof HTMLElement && node.isContentEditable;
}

// The views module's keymap: no key means anything before it has loaded, and no page is drawn before then.
let keymap: (p: Press) => KeyAction | null = () => null;

/** What a key opens over the page: the sheet is drawn by the host (`shell/sheet.ts`). */
export interface Sheets {
  readonly find: () => void;
  readonly keys: () => void;
  /** Where a row of the palette and a `g` key go: the way a bar tab does, so one move into view is one entry of the history however it was asked. */
  readonly request: (to: Navigate<string>) => void;
}

/** The prefix expires, so a stray `g` cannot swallow a key pressed a minute later. */
const PREFIX_MS = 1500;

/** Gives the page that holds the keys `key`, as if pressed; false when it answers none. */
export function pass(key: Keyed): boolean {
  switch (key.type) {
    case "Move":
      return target.move === undefined ? false : (target.move(key.by), true);
    case "Open":
      return target.open === undefined ? false : (target.open(), true);
    case "Close":
      return target.close === undefined ? false : (target.close(), true);
    case "Act":
      return target.act === undefined ? false : (target.act(key.name), true);
    case "Undo":
      return target.undo === undefined ? false : (target.undo(), true);
    case "Redo":
      return target.redo === undefined ? false : (target.redo(), true);
    case "Search":
      return target.focusSearch === undefined ? false : (target.focusSearch(), true);
    case "Add":
      return target.add === undefined ? false : (target.add(), true);
    case "Escape":
      return target.escape?.() ?? false;
  }
}

const KEYS: readonly KeyKind[] = ["Move", "Open", "Close", "Act", "Undo", "Redo", "Search", "Add", "Escape"];

/** What the page that holds the keys answers: the sheet offers exactly this. */
export function answers(): KeyKind[] {
  const has: { readonly [K in KeyKind]: boolean } = {
    Move: target.move !== undefined,
    Open: target.open !== undefined,
    Close: target.close !== undefined,
    Act: target.act !== undefined,
    Undo: target.undo !== undefined,
    Redo: target.redo !== undefined,
    Search: target.focusSearch !== undefined,
    Add: target.add !== undefined,
    Escape: target.escape !== undefined,
  };
  return KEYS.filter((k) => has[k]);
}

function run(action: KeyAction, sheets: Sheets): boolean {
  switch (action.type) {
    case "Move":
    case "Open":
    case "Close":
    case "Act":
    case "Undo":
    case "Redo":
    case "Search":
    case "Add":
    case "Escape":
      return pass(action);
    case "Help":
      sheets.keys();
      return true;
    case "Palette":
      sheets.find();
      return true;
    case "Go":
      sheets.request({ type: "Push", url: action.href });
      return true;
    case "Arm":
      return true;
  }
}

// `here` is the page the desk read the address as, none before the first.
export function installKeyboard(here: () => Route | null, views: Promise<desk.Asks>, sheets: Sheets): void {
  void views.then((glue) => {
    keymap = (press) => desk.ask(glue, { type: "Key", press });
  });
  let armed = false;
  let expiry = 0;
  document.addEventListener("keydown", (event: KeyboardEvent) => {
    if (event.isComposing) return;
    // Enter on a focused button is that button's press.
    if (event.key === "Enter" && document.activeElement?.closest("button") != null) return;
    // A page's keys act only where the focus is in its own tile, or in none, so the secretary beside the list moves no cursor of it.
    const tile = document.activeElement?.closest(names.at("#view > .tile")) ?? null;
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
    if (run(action, sheets)) event.preventDefault();
  });
}
