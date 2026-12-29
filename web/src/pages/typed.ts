// The values typed on one mounted page that it sends once more (`app/pages/src/runtime.rs`, `Secret`): in this mount's
// memory only (no register, replica or storage), so none outlives the page, and the program never holds one.

import type { Secret } from "../wire/generated/pages"

export namespace typed {
  // `sent` is the value typed; null is a field or a kept value that is gone.
  export type T = {
    readonly sent: (s: Secret, field: (name: string) => string | null) => { readonly value: string } | null
    readonly forget: (kept: string) => void
    readonly clear: () => void
  }

  export const create = (): T => {
    const held = new Map<string, string>()
    const sent: T["sent"] = (s, field) => {
      switch (s.type) {
        case "Field": {
          const value = field(s.field)
          if (value === null) return null
          if (s.keep !== null) held.set(s.keep, value)
          return { value }
        }
        case "Kept": {
          const value = held.get(s.kept)
          held.delete(s.kept)
          return value === undefined ? null : { value }
        }
      }
    }
    return { sent, forget: kept => void held.delete(kept), clear: () => held.clear() }
  }
}
export default typed
