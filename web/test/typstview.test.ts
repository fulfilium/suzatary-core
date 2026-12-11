// The kit and the list view, compiled by the tab's own typesetter over generated states, node by node as the
// tab's fold compiles them: a wave of nodes is each node compiled alone, every page passes the box's tripwire,
// and prints every text it was handed as that text.

import { test } from "node:test"
import assert from "node:assert/strict"
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

import type { Core } from "../src/stores/core"
import memo from "../src/algebra/memo"
import compiler from "../src/typst/compiler"
import type { TypstOpened, TypstRow, TypstState, TypstText } from "../src/wire/generated/pages"
import viewtree from "../src/typst/tree"
import fulfillment from "../src/todo/fulfillment"
import { HOSTILE, entry, forAll } from "./gen"

type Typesetter = { set_file: (path: string, text: string) => void; compile_html: (main: string) => string }
type Glue = { initSync: (m: { module: BufferSource }) => unknown; Typesetter: { new (): Typesetter; closed: () => Typesetter } }

const built = (name: string): string => {
  const v = process.env[name]
  if (v === undefined || v === "") throw new Error(`${name} is unset — run scripts/web-test.sh`)
  return v
}

// The two glues are a build output with no types of their own here; each is named by the type the tab reads it at.
const core = createRequire(import.meta.url)(`${built("SUZATARY_PRODROME_WASM")}/nodejs/prodrome.js`) as Core
const glue = (await import(pathToFileURL(`${built("SUZATARY_TYPESET_WASM")}/web/typeset.js`).href)) as Glue
glue.initSync({ module: readFileSync(`${built("SUZATARY_TYPESET_WASM")}/web/typeset_bg.wasm`) })
const named: memo.Namer = (own, kids) => core.memo_name(own, kids)

// The packages the kit imports, keyed as the tab is handed them (scripts/typst-packages.mjs).
const packages = JSON.parse(readFileSync(built("SUZATARY_TYPST_PACKAGES"), "utf8")) as Record<string, string>

const typesetter = new glue.Typesetter()
const world = compiler.world(typesetter, {
  ...packages,
  "/kit.typ": readFileSync("web/typst/kit.typ", "utf8"),
  "/list.typ": readFileSync("web/typst/list.typ", "utf8"),
})

const body = (html: string): string => html.slice(html.indexOf("<body>") + "<body>".length, html.lastIndexOf("</body>"))

// One compile of the view over a wave of nodes, as the fold's algebra compiles one.
const wave = (owns: readonly string[]): string =>
  compiler.fold(world.compile("/list.typ", `[${owns.join(",")}]`), { html: body, failed: es => assert.fail(es.join("; ")) })

// The page a state draws, as one string: every node compiled alone, its children placed before its element closes,
// and a run drawn as its children.
const compile = (s: TypstState): string =>
  memo.plain(
    memo.pointwise<viewtree.Part, string>("page", (v, kids) => (v.node.type === "Run" ? kids.join("") : wave([v.own]).replace(/<\/[a-z0-9]+>$/, m => kids.join("") + m))),
    viewtree.of(s, named),
  )

const nodes = (t: viewtree.Tree): viewtree.Part[] => [t.v, ...t.kids.flatMap(nodes)]

// typst's own escaping of element text: `&` and `<`, and `>` left alone.
const escaped = (t: string): string => t.replace(/&/g, "&amp;").replace(/</g, "&lt;")

const prose = (text: string): TypstText => ({ type: "Prose", text })
const state = (rows: TypstRow[], open: TypstOpened = { type: "None" }): TypstState => ({ schema: "suzatary.view/1", at: "", chain: "life", rows, open })

// A state over generated rows, every text a writer's words on one line as `typstlist.rs` hands them, and the first row
// open half the time.
const line = (t: string): string => t.replace(/\s+/g, " ").trim()
const generated = (es: ReturnType<typeof entry>[], opens: boolean): TypstState => {
  const title = (e: ReturnType<typeof entry>): string => line(e.authored?.body ?? "") || e.todo
  const rows = es.map((e): TypstRow => ({ ref: `todo:life/${e.todo}`, title: prose(title(e)), category: e.authored?.category ?? "", value: typeof e.value === "number" ? e.value : null, unconfirmed: e.unconfirmed, complete: e.state === "open" }))
  const [first] = rows
  const why = (es[0]?.authored?.rationale ?? []).map(line).filter(l => l !== "").map(prose)
  return state(rows, opens && first !== undefined ? { type: "Todo", row: first, created: "", detail: prose(line(es[0]?.authored?.detail ?? "")), why } : { type: "None" })
}

test("a wave of nodes compiles to each node compiled alone, in order", () =>
  forAll(20, r => {
    const es = r.array(r.int(10), () => entry(r))
    const owns = nodes(viewtree.of(generated(es, r.bool()), named)).filter(p => p.node.type !== "Run").map(p => p.own)
    assert.equal(wave(owns), owns.map(o => wave([o])).join(""))
  }))

test("every generated state compiles, and the box's tripwire passes the page", () =>
  forAll(40, r => {
    const es = r.array(r.int(10), () => entry(r))
    const html = compile(generated(es, r.bool()))
    assert.equal(core.suspicious(html), undefined)
  }))

test("a hostile title is printed as its text, never read as markup or HTML", () => {
  const title = HOSTILE.join(" ")
  const row: TypstRow = { ref: "todo:life/hostile", title: prose(title), category: "home", value: 0.3, unconfirmed: false, complete: true }
  const html = compile(state([row], { type: "Todo", row, created: "", detail: prose(title), why: [prose(title)] }))
  assert.equal(core.suspicious(html), undefined)
  assert.ok(html.includes(`<span class="ttitle">${escaped(title)}</span>`), html)
  assert.ok(!/<(script|strong|a|code|pre)\b/.test(html), html)
})

const markup = (source: string): TypstText => ({ type: "Markup", source })
const opened = (title: TypstText, detail: TypstText = prose("")): TypstState => {
  const row: TypstRow = { ref: "todo:life/marked", title, category: "home", value: 0.4, unconfirmed: false, complete: true }
  return state([row], { type: "Todo", row, created: "", detail, why: [] })
}

test("confirmed markup is read as markup: the row keeps a link's words, the open todo keeps the link", () => {
  const html = compile(opened(markup('File the *permit* renewal at #link("https://example.invalid/permits")[the office]')))
  assert.equal(core.suspicious(html), undefined)
  const button = html.match(/<button[^>]*class="topen"[^>]*>(.*?)<\/button>/)?.[1] ?? ""
  assert.ok(button.includes("<strong>permit</strong>") && button.includes("the office") && !button.includes("<a "), button)
  assert.ok(/<h2 class="tpanetitle">.*<a href="https:\/\/example.invalid\/permits">the office<\/a>/.test(html), html)
})

test("the same text as prose is printed as its source", () => {
  const source = "File the *permit* renewal"
  const html = compile(opened(prose(source)))
  assert.ok(html.includes(`<span class="ttitle">${source}</span>`) && !html.includes("<strong>"), html)
})

test("confirmed markup that makes a script, a handler or a javascript: link is refused by the box's tripwire", () => {
  for (const source of ['#html.elem("script")[alert(1)]', '#html.elem("span", attrs: (onclick: "alert(1)"))[x]', '#link("javascript:alert(1)")[go]']) {
    const html = compile(opened(markup(source)))
    assert.notEqual(core.suspicious(html), undefined, source)
  }
})

test("law: the colour the kit gives a value is the one the tab's own pies are drawn in, the package's scale", () =>
  forAll(10, r => {
    const vs = r.array(1 + r.int(30), () => r.int(1_000_001) / 1_000_000)
    typesetter.set_file("/colours.typ", `#import "/kit.typ": colour\n#(${vs.join(", ")},).map(colour).join(";")`)
    const printed = compiler.fold(world.compile("/colours.typ", "{}"), { html: body, failed: es => assert.fail(es.join("; ")) })
    const drawn = [...printed.matchAll(/oklch\(([\d.]+)% ([\d.]+) ([\d.]+)\)/g)].map(m => ({ l: Number(m[1]), c: Number(m[2]), h: Number(m[3]) }))
    assert.equal(drawn.length, vs.length, printed)
    for (const [i, v] of vs.entries()) {
      const [kit, tab] = [drawn[i], fulfillment.lch(v)]
      assert.ok(kit !== undefined)
      assert.ok(Math.abs(kit.l - tab.l) < 0.01 && Math.abs(kit.c - tab.c) < 1e-4 && Math.abs(kit.h - tab.h) < 0.01, `${v}: ${JSON.stringify(kit)} ${JSON.stringify(tab)}`)
    }
  }))

// The closed world every writer's markup is admitted in: typst's library with `html` and `plugin` removed. The
// package's marks and callouts compile there too, so adopting it widened nothing that world holds; its pie, which
// reaches for `html.frame` wherever a `target` exists, is refused there rather than granted.
test("the packages compile in the closed world, its page passes the box's tripwire, and its html stays out", () => {
  const uses = "#sep[a][b][c]\n#capsule-rule()\n#note(title: [A note])[its body]\n#notice[a notice]\n#panel[a panel]\n#percent(0.42) #fulfillment-color(0.42)"
  const closed = compiler.world(glue.Typesetter.closed(), {
    ...packages,
    "/main.typ": `#import "@local/typst-design:0.1.0": *\n#show: callout-rules\n${uses}`,
    "/pie.typ": `#import "@local/typst-design:0.1.0": pie\n#pie(0.42)`,
  })
  const html = compiler.fold(closed.compile("/main.typ", "{}"), { html: h => h, failed: es => assert.fail(es.join("; ")) })
  assert.equal(core.suspicious(html), undefined)
  compiler.fold(closed.compile("/pie.typ", "{}"), {
    html: h => assert.fail(h),
    failed: es => assert.ok(es.some(e => e.includes("does not contain `html`")), es.join("; ")),
  })
})
