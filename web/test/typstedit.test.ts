// What the editor's worker answers, read in the tab: a compile names where typst stopped and what the HTML export
// dropped, and the tab's closed typesetter refuses and admits what the box's does (one implementation, the
// Prosopon's `Typesetter.closed()`, checked against the box's own vectors). The editor's machine is Rust, and its
// laws are in `app/pages/src/editor/tests.rs`.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

import type { Core } from "../src/stores/core"
import edit from "../src/typst/edit"
import type { EditChecked } from "../src/wire/generated/pages"

type Glue = { initSync: (m: { module: BufferSource }) => unknown; Typesetter: { closed: () => Closed } }
type Closed = { set_file: (path: string, text: string) => void; compile_html: (main: string) => string }

const built = (name: string): string => {
  const v = process.env[name]
  if (v === undefined || v === "") throw new Error(`${name} is unset — run scripts/web-test.sh`)
  return v
}

const core = createRequire(import.meta.url)(`${built("SUZATARY_PRODROME_WASM")}/nodejs/prodrome.js`) as Core
const glue = (await import(pathToFileURL(`${built("SUZATARY_TYPESET_WASM")}/web/typeset.js`).href)) as Glue
glue.initSync({ module: readFileSync(`${built("SUZATARY_TYPESET_WASM")}/web/typeset_bg.wasm`) })

const check = (source: string): EditChecked => {
  const p = glue.Typesetter.closed()
  p.set_file("/state.json", "{}")
  const refused = edit.refusal(() => p.set_file(edit.MAIN, source))
  return refused === undefined ? edit.checked(p.compile_html(edit.MAIN)) : edit.failed(refused)
}

// The box's vectors: the same texts the Rust door is tested against, admitted or refused alike in the tab.
const vectors = JSON.parse(readFileSync("app/api/tests/web/closed-world.json", "utf8")) as { text: string; admitted: boolean }[]

test("the tab's closed typesetter admits exactly what the box's does", () => {
  assert.ok(vectors.length > 5)
  for (const v of vectors) {
    const c = check(v.text)
    const clean = c.type === "Html" && core.suspicious(c.html) === undefined
    assert.equal(clean, v.admitted, `${v.text}: ${JSON.stringify(c)}`)
  }
})

test("a refusal names where in the text typst stopped", () => {
  const c = check("Renew #html.elem(\"b\")[x]")
  assert.equal(c.type, "Failed")
  assert.deepEqual(c.type === "Failed" ? c.diagnostics.map(x => [x.message, x.from]) : [], [["unknown variable: html", 7]])
})

test("a compile says what the HTML export dropped, in the owner's terms, and a clean text says nothing", () => {
  const dropped = (source: string): readonly (readonly [string, number | null])[] => {
    const c = check(source)
    return c.type === "Html" ? c.warnings.map(w => [w.message, w.from] as const) : []
  }
  assert.deepEqual(dropped("a #circle(radius: 1cm) b"), [["circle is not shown: shapes have no HTML form", 3]])
  assert.deepEqual(dropped("#place(top)[x]"), [["place is not shown: placed content has no HTML form", 1]])
  assert.deepEqual(dropped("#grid(columns: 2)[a][b]"), [["grid is not shown: it has no HTML form", 1]])
  assert.deepEqual(dropped("*a* and _b_"), [])
  assert.equal(check("#circle()").type, "Html")
  assert.equal(check("#circle() ]").type, "Failed")
})
