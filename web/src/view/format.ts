// Presentation only, in `suzatary_pages::chrome`'s vocabulary, so both consumers say a number the same way.

import { el } from "./dom";
import time from "../app/time";

/** A value as its whole percent, for a pie's hover title: `0.129` → `13%`. */
export function percent(value: number): string {
  return `${Math.round(value * 100)}%`;
}

/** Every modifier `style.css` gives `.chip`, closed so a class the stylesheet lacks is a compile error. */
export type ChipKind = "" | "prov" | "ok" | "cat" | "kind" | "done" | "queuedmark";

export function chip(label: string, kind: ChipKind = ""): HTMLElement {
  return el("span", { class: kind === "" ? "chip" : `chip ${kind}` }, label);
}

/** The owner's day an instant falls on, `YYYY-MM-DD`; "" for "", and a string that names no instant as it came. */
export function dayOf(at: string, zone: time.Zone): string {
  const t = time.ms(at);
  return t === null ? at : time.date(zone, t);
}

/** An instant for a sentence, `11:32 on 2026-09-04` on the owner's clock; zero is a moment nobody recorded, not 1970. */
export function when(ms: number, zone: time.Zone): string {
  if (ms === 0) return "an unknown time";
  const [d, hm] = time.minute(zone, ms).split(" ");
  return `${hm ?? ""} on ${d ?? ""}`;
}

