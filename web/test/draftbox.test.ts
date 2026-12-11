// A composer's box over its draft: a reading of one value is seen, so two boxes on one draft never conflict with
// themselves, and a question written elsewhere unseen stands beside the box's as a conflict.

import { test } from "node:test"
import assert from "node:assert/strict"

import register from "../src/algebra/register"
import draftbox from "../src/chat/draftbox"
import drafts from "../src/chat/drafts"
import question from "../src/chat/question"
import ui from "../src/app/ui"
import kv from "../src/app/kv"
import { forAll, memoryStore, PREFIX } from "./gen"

const said = (text: string): question.T => ({ ...question.empty, text })

const two = () => {
  const m = memoryStore()
  return [drafts.of(ui.over(PREFIX, kv.over(() => m), "wide"), "c"), drafts.of(ui.over(PREFIX, kv.over(() => m), "panel"), "c")] as const
}

test("two boxes writing the same words, each hearing the other, then a keystroke: no conflict", () =>
  forAll(100, r => {
    const [a, b] = two()
    let x = draftbox.open(a)
    let y = draftbox.open(b)
    const words = `hello ${r.int(99)}`
    x = draftbox.typed(a, x, said(words))
    y = draftbox.typed(b, y, said(words))
    x = draftbox.heard(a, x)
    y = draftbox.heard(b, y)
    assert.equal(a.read().type, "Value", "two equal writes read as one value")
    y = draftbox.typed(b, y, said(`${words}!`))
    assert.deepEqual(a.read(), { type: "Value", v: said(`${words}!`) })
    assert.equal(draftbox.heard(a, x).draft.text, `${words}!`)
  }))

test("words typed in a box that has not heard the other's stand beside them; settling sees both", () => {
  const [a, b] = two()
  let x = draftbox.open(a)
  let y = draftbox.open(b)
  x = draftbox.typed(a, x, said("from the phone"))
  y = draftbox.typed(b, y, said("from the desk"))
  assert.equal(a.read().type, "Conflict")
  assert.equal(draftbox.heard(b, y), y, "a conflict leaves the box as it was")
  y = draftbox.settled(b, y.draft)
  assert.deepEqual(a.read(), { type: "Value", v: said("from the desk") })
  assert.equal(draftbox.heard(a, x).draft.text, "from the desk")
})

test("a box of spaces keeps its spaces when its blank draft reads back", () => {
  const [a] = two()
  const x = draftbox.typed(a, draftbox.open(a), said("   "))
  assert.equal(draftbox.heard(a, x).draft.text, "   ")
})

test("a box hearing its draft emptied (sent, here or elsewhere) empties, whatever it last held", () => {
  const [a, b] = two()
  let x = draftbox.typed(a, draftbox.open(a), said("sent already"))
  const y = draftbox.heard(b, draftbox.open(b))
  draftbox.typed(b, y, question.empty)
  assert.equal(a.read().type, "Unwritten")
  x = draftbox.heard(a, x)
  assert.deepEqual(x.draft, question.empty)
})

const chipped: question.T = {
  text: "what is due?",
  references: ["todo:life/permit", "mail:0f3a"],
  files: [{ id: "ab".repeat(32), media_type: "application/pdf", name: "notice.pdf", private: "" }],
  attachments: [{ id: "ab".repeat(32), media_type: "application/pdf", name: "notice.pdf" }],
}

test("a draft with a reference and a file reads back equal after the register is written and read again", () => {
  const m = memoryStore()
  const open = () => drafts.of(ui.over(PREFIX, kv.over(() => m), "tab"), "c")
  draftbox.typed(open(), draftbox.open(open()), chipped)
  assert.deepEqual(draftbox.open(open()).draft, chipped, "a fresh replica over the same storage reads the whole question")
})

test("every draft stored as a bare string, as the old build wrote it, reads as that text with nothing else", () => {
  const m = memoryStore()
  const write = (by: string, v: string) => ({ by, n: 1, seen: { [by]: 1 }, v })
  // Three conversations hold one draft each, and a fourth two written on two devices, so four registers hold five.
  const old: Record<string, readonly string[]> = { a: ["first"], b: ["second"], c: ["third"], d: ["from the phone", "from the desk"] }
  for (const [id, words] of Object.entries(old)) m.setItem(`${PREFIX}draft/${id}`, JSON.stringify(words.map((w, i) => write(`old${i}`, w))))
  const u = ui.over(PREFIX, kv.over(() => m), "tab")
  for (const [id, words] of Object.entries(old)) {
    const g = drafts.of(u, id).read()
    assert.deepEqual(
      register.candidates(g),
      words.map(said),
    )
  }
  assert.equal(Object.values(old).flat().length, 5)
})
