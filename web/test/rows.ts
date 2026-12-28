// A device's rows as a recording prints them: JSON, with bytes as `{"$bytes": <hex>}`.

import { hex } from "../src/prodrome/hash"

const bytes = (hex: string): Uint8Array => Uint8Array.from(hex.match(/../g) ?? [], h => parseInt(h, 16))
/** The value of a recorded row, its bytes as bytes. */
export const decoded = (v: unknown): unknown =>
  Array.isArray(v)
    ? v.map(decoded)
    : v !== null && typeof v === "object"
      ? "$bytes" in v && typeof v.$bytes === "string"
        ? bytes(v.$bytes)
        : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, decoded(x)]))
      : v
/** The same value as a recording prints it. */
export const encoded = (v: unknown): unknown =>
  v instanceof Uint8Array
    ? { $bytes: hex(v) }
    : Array.isArray(v)
      ? v.map(encoded)
      : v !== null && typeof v === "object"
        ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, encoded(x)]))
        : v
