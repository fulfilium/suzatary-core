// The tab's closed typesetter refuses and admits what the box's does (one implementation, Prosopon's `Typesetter.closed()`,
// checked against the box's own vectors).

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

import type { Core } from "../src/stores/core"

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

// Whether the text is admitted: the module takes it, it compiles to HTML, and the tripwire finds nothing in the page.
const admitted = (source: string): boolean => {
  const p = glue.Typesetter.closed()
  p.set_file("/state.json", "{}")
  try {
    p.set_file("/main.typ", source)
  } catch {
    return false
  }
  const { html } = JSON.parse(p.compile_html("/main.typ")) as { html: string | null }
  return html !== null && core.suspicious(html) === undefined
}

// The box's vectors: the same texts the Rust door is tested against, admitted or refused alike in the tab.
const vectors = JSON.parse(readFileSync("app/api/tests/web/closed-world.json", "utf8")) as { text: string; admitted: boolean }[]

test("the tab's closed typesetter admits exactly what the box's does", () => {
  assert.ok(vectors.length > 5)
  for (const v of vectors) {
    assert.equal(admitted(v.text), v.admitted, v.text)
  }
})
