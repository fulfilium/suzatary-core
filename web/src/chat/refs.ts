/**
 * The links a page's runs draw. The core reads references and web addresses out of the words (`span::spans`);
 * a run's words are a text child, and never decide where its link goes.
 */

import type { ProseRun } from "../wire/generated/pages";
import { el } from "../view/dom";

/** A todo's page, as `Route::href` prints it. */
export const todoHref = (id: string): string => `#/todo/${encodeURIComponent(id)}`;

export function referenceRun(run: Extract<ProseRun, { type: "Reference" }>): HTMLElement {
  const inner = [el("span", { class: "reflabel" }, run.words), ...(run.state === null ? [] : [el("span", { class: "refstate" }, run.state)])];
  return run.href === null ? el("span", { class: run.class }, ...inner) : el("a", { class: run.class, href: run.href }, ...inner);
}

// `noopener`: the opened tab gets no `window.opener` back into this one.
export const urlRun = (run: Extract<ProseRun, { type: "Url" }>): HTMLElement =>
  el("a", { class: "actlink", href: run.url, target: "_blank", rel: "noopener" }, run.url);
