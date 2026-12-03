// What the editor's worker answers, read in the tab: an escaped title opens in its prose, a compile names where typst
// stopped and what the HTML export dropped, and the tab's restricted project refuses and admits what the box's does
// (one implementation, the Prodrome's `Project.restricted()`, checked against the box's own vectors). The editor's
// machine is Rust, and its laws are in `app/pages/src/editor/tests.rs`.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

import type { Core } from "../src/stores/core"
import edit from "../src/typst/edit"
import type { EditChecked } from "../src/wire/generated/pages"
import { HOSTILE } from "./gen"

type Restricted = { set: (key: string, text: string) => string | undefined; compile: (main: string, state: string) => string }
type Glue = {
  initSync: (m: { module: BufferSource }) => unknown
  highlight: (source: string) => string
  Project: { restricted: () => Restricted }
}

const built = (name: string): string => {
  const v = process.env[name]
  if (v === undefined || v === "") throw new Error(`${name} is unset — run scripts/web-test.sh`)
  return v
}

const core = createRequire(import.meta.url)(`${built("SUZATARY_PRODROME_WASM")}/nodejs/prodrome.js`) as Core
const glue = (await import(pathToFileURL(`${built("SUZATARY_TYPST_WASM")}/web/typst.js`).href)) as Glue
glue.initSync({ module: readFileSync(`${built("SUZATARY_TYPST_WASM")}/web/typst_bg.wasm`) })

const check = (source: string): EditChecked => {
  const p = glue.Project.restricted()
  const refused = p.set(edit.MAIN, source)
  return refused === undefined ? edit.checked(p.compile(edit.MAIN, "{}")) : edit.failed(refused)
}

test("an escaped title opens in its prose, and markup a writer wrote opens unchanged", () => {
  for (const prose of ["File the *permit* renewal", "Pay $40 to ada@x.test", ...HOSTILE]) {
    const stored = prose.replace(/[\\[\]#$@*_<>`]/g, c => `\\${c}`)
    const opened = edit.opened(stored, core.prose)
    assert.equal(opened.text, prose)
    assert.equal(opened.wasProse, stored !== prose)
  }
  assert.deepEqual(edit.opened("Renew *passport*", core.prose), { text: "Renew *passport*", wasProse: false })
})

// The box's vectors: the same texts the Rust door is tested against, admitted or refused alike in the tab.
const vectors = JSON.parse(readFileSync("app/api/tests/web/closed-world.json", "utf8")) as { text: string; admitted: boolean }[]

test("the tab's restricted project admits exactly what the box's does", () => {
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
