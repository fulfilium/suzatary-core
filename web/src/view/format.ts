/** A value as its whole percent, for a pie's hover title: `0.129` → `13%`. */
export function percent(value: number): string {
  return `${Math.round(value * 100)}%`;
}
