// The chain this browser last read is not in the hash, so a todo link opens that id on the chain the reader is on.

import tab from "./tab";
import registers from "./registers";

/** The first chain, and what an unset selection means. */
export const DEFAULT_CHAIN = "life";

/** A chain name is a slug because it is a path segment; a stale stored value must not become `/api/../fold`. */
export function isChainName(value: unknown): value is string {
  return typeof value === "string" && /^[a-z][a-z0-9-]{0,31}$/.test(value);
}

export function remembered(): string {
  const held = tab.cell(registers.chain).get();
  return isChainName(held) ? held : DEFAULT_CHAIN;
}

export function remember(name: string): void {
  tab.cell(registers.chain).set(name);
}
