/**
 * References in the shell: `print` writes the text form, `parse` reads one the address names, and `hrefOf` links it.
 * The references in a turn's words arrive as runs the Rust read (`chrome::prose`); this file finds none in prose.
 * A turn's URLs are linked here, as `Text` runs, never through `rich.ts`.
 */

import type { ProseRun, Who } from "../wire/generated/pages";
import { el } from "../view/dom";

/** `reference::Reference` in parts. */
export type Reference =
  | { readonly kind: "todo"; readonly chain: string; readonly id: string }
  | { readonly kind: "global"; readonly genesis: string; readonly id: string }
  | { readonly kind: "mail"; readonly hash: string }
  | { readonly kind: "thread"; readonly id: string }
  | { readonly kind: "briefing"; readonly date: string }
  | { readonly kind: "proposal"; readonly conversation: string; readonly index: number }
  | { readonly kind: "batch"; readonly chain: string; readonly head: string }
  | { readonly kind: "round" | "note"; readonly conversation: string; readonly turn: number };

/** The text form the model writes and the store holds; the inverse of `parse`. */
export function print(reference: Reference): string {
  switch (reference.kind) {
    case "todo":
      return `todo:${reference.chain}/${reference.id}`;
    case "global":
      return `todo:+${reference.genesis}/${reference.id}`;
    case "mail":
      return `mail:${reference.hash}`;
    case "thread":
      return `thread:${reference.id}`;
    case "briefing":
      return `briefing:${reference.date}`;
    case "proposal":
      return `proposal:${reference.conversation}/${reference.index}`;
    case "batch":
      return `batch:${reference.chain}/${reference.head}`;
    case "round":
    case "note":
      return `${reference.kind}:${reference.conversation}/${reference.turn}`;
  }
}

/** `null` for anything the Rust would refuse: erring toward "not a link" is the safe direction. */
export function parse(text: string): Reference | null {
  const cut = text.indexOf(":");
  if (cut === -1) return null;
  const rest = text.slice(cut + 1);
  switch (text.slice(0, cut)) {
    case "todo": {
      const slash = rest.indexOf("/");
      if (slash <= 0 || slash === rest.length - 1) return null;
      const chain = rest.slice(0, slash);
      const id = rest.slice(slash + 1);
      if (/^\+[0-9a-f]{8,64}$/.test(chain) && /^[a-z0-9_-]+$/.test(id)) {
        return { kind: "global", genesis: chain.slice(1), id };
      }
      if (!/^[a-z][a-z0-9-]{0,31}$/.test(chain)) return null;
      if (!/^[a-z0-9_-]+$/.test(id)) return null;
      return { kind: "todo", chain, id };
    }
    case "mail":
      return /^[0-9a-f]{6,64}$/.test(rest) ? { kind: "mail", hash: rest } : null;
    case "thread":
      return /^[A-Za-z0-9._-]{1,128}$/.test(rest) ? { kind: "thread", id: rest } : null;
    case "briefing":
      return isDay(rest) ? { kind: "briefing", date: rest } : null;
    case "proposal": {
      const slash = rest.indexOf("/");
      if (slash <= 0) return null;
      const conversation = rest.slice(0, slash);
      const index = rest.slice(slash + 1);
      if (!/^[a-z0-9][a-z0-9-]{0,63}$/.test(conversation)) return null;
      if (!/^\d{1,9}$/.test(index)) return null;
      return { kind: "proposal", conversation, index: Number(index) };
    }
    case "batch": {
      const slash = rest.indexOf("/");
      if (slash <= 0) return null;
      const chain = rest.slice(0, slash);
      const head = rest.slice(slash + 1);
      if (!/^[a-z][a-z0-9-]{0,31}$/.test(chain)) return null;
      if (!/^[0-9a-f]{8,64}$/.test(head)) return null;
      return { kind: "batch", chain, head };
    }
    case "round":
      return target("round", rest);
    case "note":
      return target("note", rest);
    default:
      return null;
  }
}

/** `topics::target::Target`'s grammar: a conversation id and a turn with no leading zero. */
function target(kind: "round" | "note", rest: string): Reference | null {
  const slash = rest.lastIndexOf("/");
  if (slash <= 0) return null;
  const conversation = rest.slice(0, slash);
  const turn = rest.slice(slash + 1);
  if (!/^[a-z0-9][a-z0-9-]{0,63}$/.test(conversation) || conversation === "memory") return null;
  if (!/^(0|[1-9]\d{0,15})$/.test(turn)) return null;
  return { kind, conversation, turn: Number(turn) };
}

/** Cheaper than the Rust's chrono check; a 31 February only links to a briefing that says it does not exist. */
function isDay(text: string): boolean {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
  if (match === null) return false;
  const month = Number(match[2]);
  const day = Number(match[3]);
  return month >= 1 && month <= 12 && day >= 1 && day <= 31;
}

/** A todo's page drops the chain; a proposal, a round and a note go to their conversation, a batch to its card. A todo named by its genesis links nowhere: the tab holds no store's genesis. The pages' prints are `Route::href`'s. */
export const todoHref = (id: string): string => `#/todo/${encodeURIComponent(id)}`;

export function hrefOf(reference: Reference): string | null {
  const at = encodeURIComponent;
  switch (reference.kind) {
    case "todo":
      return todoHref(reference.id);
    case "global":
      return null;
    case "mail":
      return `#/mail/${at(reference.hash)}`;
    case "thread":
      return `#/mail/thread/${at(reference.id)}`;
    case "briefing":
      return `#/briefings/${at(reference.date)}`;
    case "batch":
      return "#/inbox";
    case "proposal":
    case "round":
    case "note":
      return `#/secretary/${at(reference.conversation)}`;
  }
}

/** The address of the page a reference's text names, where it names one. */
export const pageOf = (text: string): string | null => {
  const r = parse(text);
  return r === null ? null : hrefOf(r);
};

export type UrlToken = { readonly text: string } | { readonly url: string };

/**
 * URLs are linked only in an act turn, the box's own words (the sign-in URL); a model's URL stays text,
 * since a crafted mail could aim a tap with it. The scheme is checked by `URL`, not trusted from the match.
 */
const URL_PATTERN = /https?:\/\/[^\s<>"']+/g;

function schemeIsLinkable(url: string): boolean {
  try {
    const parsed = new URL(url);
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

export function urlTokens(text: string): UrlToken[] {
  const out: UrlToken[] = [];
  let at = 0;
  URL_PATTERN.lastIndex = 0;
  for (let match = URL_PATTERN.exec(text); match !== null; match = URL_PATTERN.exec(text)) {
    const url = match[0];
    if (!schemeIsLinkable(url)) continue;
    const start = match.index;
    if (start > at) out.push({ text: text.slice(at, start) });
    out.push({ url });
    at = start + url.length;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}

// `noopener`: the opened tab gets no `window.opener` back into this one.
function urlAnchor(url: string): HTMLElement {
  return el("a", { class: "actlink", href: url, target: "_blank", rel: "noopener" }, url);
}

function proseWithUrls(text: string, linkify: boolean): Node[] {
  if (!linkify) return [document.createTextNode(text)];
  return urlTokens(text).map((token) =>
    "url" in token ? urlAnchor(token.url) : document.createTextNode(token.text),
  );
}

/** A reference run's words are a text child: whatever they hold, they never decide where the link goes. */
export function referenceRun(run: Extract<ProseRun, { type: "Reference" }>): HTMLElement {
  const inner = [el("span", { class: "reflabel" }, run.words), ...(run.state === null ? [] : [el("span", { class: "refstate" }, run.state)])];
  return run.href === null ? el("span", { class: run.class }, ...inner) : el("a", { class: run.class, href: run.href }, ...inner);
}

/** `who` is required on purpose, so every call site names whose words these are before a URL is linked. */
export function textRun(text: string, who: Who): Node[] {
  return proseWithUrls(text, who === "act" || who === "box");
}
