// Presentation only, in `suzatary_pages::chrome`'s vocabulary, so both consumers say a number the same way.

import time from "../app/time";

/** A value as its whole percent, for a pie's hover title: `0.129` → `13%`. */
export function percent(value: number): string {
  return `${Math.round(value * 100)}%`;
}

/** An instant for a sentence, `11:32 on 2026-09-04` on the owner's clock; zero is a moment nobody recorded, not 1970. */
export function when(ms: number, zone: time.Zone): string {
  if (ms === 0) return "an unknown time";
  const [d, hm] = time.minute(zone, ms).split(" ");
  return `${hm ?? ""} on ${d ?? ""}`;
}

