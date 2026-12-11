// The question a draft keeps: its words, the references it names and the files attached to it. A file is named by the
// hash of its bytes; the bytes stay in the device's upload store (`stores/uploads.ts`). This is the one place a stored
// draft is decoded.

import d from "../wire/decoder"
import type { Question } from "../wire/generated/pages"

export namespace question {
  export type T = Question

  export const empty: T = { text: "", references: [], files: [], attachments: [] }

  const File = d.obj<T["files"][number]>({ id: d.str, media_type: d.str, name: d.str, private: d.str })
  export const decode: d.Decoder<T> = d.obj<T>({ text: d.str, references: d.arr(d.str), files: d.arr(File), attachments: d.arr(d.unknown) })

  // A draft stored before the question was a record is its words alone.
  export const stored: d.Decoder<T> = d.alt(
    d.map(d.str, (text): T => ({ ...empty, text })),
    decode,
  )

  // Words of spaces are nothing typed: a question of nothing else is the empty one, and the draft is not kept.
  export const kept = (q: T): T => (q.text.trim() === "" ? { ...q, text: "" } : q)

  export const same = (a: T, b: T): boolean => JSON.stringify(a) === JSON.stringify(b)
}
export default question
