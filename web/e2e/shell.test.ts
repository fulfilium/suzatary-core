// The app shell and the beacon, in a browser: each build's files under its own name, a cold start on the build the box
// serves, a running page offered a new one and never reloaded without a tap, a tab's failure in the box's log.

import assert from "node:assert/strict"
import { copyFileSync, existsSync, readFileSync, readdirSync, renameSync, writeFileSync } from "node:fs"

import { DESKTOP, PHONE, TYPST_MODULE, WRITE_BASE, suite, trustThisDevice, updatesPicture } from "./harness"
import shell from "../src/app/shell"
import site, { SERIF } from "../src/app/site"

const need = (name: string): string => {
  const v = process.env[name]
  if (v === undefined || v === "") throw new Error(`${name} is unset — scripts/web-e2e.sh sets it`)
  return v
}
const SHELL = need("E2E_BASE_SHELL")
const BUILD = need("E2E_SHELL_BUILD")
const LOG = need("E2E_WRITE_LOG")
const INSTANCE = need("E2E_SHELL_INSTANCE")
const DIST = need("E2E_SHELL_DIST")

const app = await suite("shell")

// A failed scene keeps the browser's whole network and worker timeline in its trace.
await app.journal()

// The scenes share one browser, and each starts it afresh: `coldOn` is a device that never opened the box, running the
// build the scene reads, so the order of the scenes changes nothing.
const scene = app.scene

const controlledBy = (id: string) => `navigator.serviceWorker.controller?.scriptURL.includes("build=${id}") === true`
const cacheNames = () => app.page.evaluate<string[]>(`caches.keys()`)
const kept = (name: string) =>
  app.page.evaluate<string[]>(`caches.open(${JSON.stringify(name)}).then((c) => c.keys()).then((rs) => rs.map((r) => new URL(r.url).pathname))`)
const logged = (fragment: string) => readFileSync(LOG, "utf8").includes(fragment)
// This build's chunks, as its bundling named them: `<name>-<hash>.js`.
const CHUNKS = readdirSync(DIST).filter(shell.chunk)
const inContent = (file: string) => `caches.open(${JSON.stringify(site.CONTENT)}).then((c) => c.match(${JSON.stringify(shell.contentKey(file))})).then((r) => r !== undefined)`

scene("a stamped build keeps its whole shell in the cache named by it, and never the API", async () => {
  await coldOn("e2e-1")
  assert.deepEqual((await cacheNames()).sort(), [site.HEARD, "suzatary-shell-e2e-1"])
  assert.deepEqual(await kept(site.HEARD), ["/b/current"], "the box's build, as last heard")
  const paths = await kept("suzatary-shell-e2e-1")
  assert.ok(CHUNKS.length > 0, "the app is split into chunks")
  for (const f of ["/index.html", "/boot.js", ...["app.js", "prodrome.js", "prodrome_bg.wasm", "views.js", "views_bg.wasm", "style.css", "tokens.css", ...CHUNKS].map(f => `/b/e2e-1/${f}`)])
    assert.ok(paths.includes(f), `${f} is kept: ${paths.join(", ")}`)
  assert.ok(paths.some(p => p.startsWith("/b/e2e-1/fonts/")), "the fonts are kept under the build's name")
  // Every file the build ships is kept at install, kept on first use, or a path no build names: a page of an old build
  // loads only its own build's files, and the box has none of them once it moved on.
  const served = ["sw.js", "manifest.webmanifest", "icon.svg", "icon-192.png", "icon-512.png", "index.html", "boot.js"]
  // The build's directories (its fonts, its Typst kit, `.well-known`) have no extension; a file of it has one.
  const loose = readdirSync(DIST)
    .filter(f => !f.startsWith(".") && f.includes(".") && !f.endsWith(".br") && !f.endsWith(".map"))
    .filter(f => !served.includes(f) && !site.manifest.files.includes(f) && !site.manifest.kept.includes(f) && !shell.chunk(f) && site.byContent(f) === null)
  assert.deepEqual(loose, [], "a file the build ships that no build's worker keeps")
  for (const f of ["views.js", "views_bg.wasm", "pagework.js"]) assert.ok(paths.includes(`/b/e2e-1/${f}`), `${f} is kept: ${paths.join(", ")}`)
  // A serif face is kept on first use, never at install: one in the cache is one this page drew in (the list's muted
  // italic lines draw in the italic), and so one the document loaded.
  const loaded = await app.page.evaluate<string[]>(`[...document.fonts].filter((f) => f.status === "loaded" && f.family === "Source Serif 4").map((f) => f.style)`)
  for (const f of SERIF)
    if (paths.includes(`/b/e2e-1/fonts/${f}`))
      assert.ok(loaded.includes(f.includes("italic") ? "italic" : "normal"), `${f} is kept only once a page drew in it: loaded ${loaded.join(", ")}`)
  assert.deepEqual(paths.filter(p => !p.startsWith("/b/e2e-1/") && p !== "/index.html" && p !== "/boot.js"), [], "every build file under its build's name")
  assert.deepEqual(paths.filter(p => p.startsWith("/api/") || p === "/events"), [], "the API is never the worker's")
  assert.equal(await app.page.evaluate<boolean>(`document.getElementById("updated").hidden`), true, "a device's first build is not news")
})

// Chromium's static routes (`site.manifest.network`) send the API to the network without waking the worker, so the page's calls
// cannot reach an older worker as it gives way to a newer one; Resource Timing says where a request was routed.
scene("the API goes to the box without the worker, and a shell file and the build the box serves through it", async () => {
  await coldOn("e2e-1")
  const routed = (path: string) =>
    app.page.evaluate<{ matched: string; worker: number }>(
      `fetch(${JSON.stringify(path)}, { cache: "no-store" }).then((r) => r.text()).then(() => performance.getEntriesByType("resource").filter((e) => new URL(e.name).pathname === ${JSON.stringify(path)}).at(-1)).then((e) => ({ matched: e.workerMatchedSourceType, worker: e.workerStart }))`,
    )
  assert.equal((await routed("/api/about")).matched, "network", "the API is routed past the worker")
  const shellFile = await routed("/b/e2e-1/tokens.css")
  assert.equal(shellFile.matched, "", "a shell file matches no route")
  assert.ok(shellFile.worker > 0, "and the worker is given it")
  assert.equal((await routed("/b/current")).matched, "", "the build the box serves is the worker's to answer as last heard")
})

scene("today's list fetches no Typst; the first Typst view keeps the module in the content cache, under no build's name", async () => {
  await coldOn("e2e-1")
  const fetchedTypst = () => app.page.evaluate<boolean>(`performance.getEntriesByType("resource").some((e) => e.name.endsWith(${JSON.stringify(`/${TYPST_MODULE}`)}))`)
  assert.equal(await fetchedTypst(), false, "today's list asked for the Typst module")
  assert.equal(await app.page.evaluate<boolean>(inContent(TYPST_MODULE)), false, "the install precached the Typst module")
  await app.page.navigate(`${SHELL}/#/typst`)
  await app.page.waitFor(`document.querySelector(".typstframe .tview") !== null`, { timeout: 30000 })
  await app.page.waitFor(inContent(TYPST_MODULE), { timeout: 20000 })
  assert.deepEqual((await kept("suzatary-shell-e2e-1")).filter(p => p.includes("typeset_bg")), [], "the build's cache holds no module")
  await app.page.navigate(`${SHELL}/#/`)
  await app.page.waitFor(`document.querySelectorAll(".tree .row").length > 0`)
})

scene("a second visit takes the core and the typesetter from the worker's caches, not the box", async () => {
  await coldOn("e2e-1")
  await app.page.navigate(`${SHELL}/#/typst`)
  await app.page.waitFor(`document.querySelector(".typstframe .tview") !== null`, { timeout: 30000 })
  await app.page.waitFor(inContent(TYPST_MODULE), { timeout: 20000 })
  const seen = await app.page.answeredBy(["/prodrome_bg.wasm", `/${TYPST_MODULE}`])
  await app.page.navigate("about:blank")
  await app.page.navigate(`${SHELL}/#/typst`)
  await app.page.waitFor(`document.querySelector(".typstframe .tview") !== null`, { timeout: 30000 })
  assert.deepEqual(
    seen().map(r => `${new URL(r.url).pathname} ${r.by}`).sort(),
    ["/b/e2e-1/prodrome_bg.wasm cache-storage", `/b/e2e-1/${TYPST_MODULE} cache-storage`],
  )
  await app.page.navigate(`${SHELL}/#/`)
  await app.page.waitFor(`document.querySelectorAll(".tree .row").length > 0`)
})

// The box serves no file of a build it moved from, so every file an open tab of the old build loads after the deploy is
// from that build's cache; a tab that lost one moves to the box's build at the page it asked for (`newbuild.lost`).
scene("a tab of an old build loads its Rust pages' module from its build's cache after a deploy, and draws them", async () => {
  await coldOn("e2e-1")
  await app.page.evaluate(`(window.e2eMark = true)`)
  writeFileSync(BUILD, "e2e-1b\n")
  try {
    assert.equal((await fetch(`${SHELL}/b/e2e-1/views.js`)).status, 404, "the box serves no file of a build it moved from")
    for (const f of ["views.js", "views_bg.wasm", "pagework.js"])
      assert.equal(await app.page.evaluate<number>(`fetch("/b/e2e-1/${f}").then((r) => r.status)`), 200, `${f}, from e2e-1's cache`)
    await app.page.evaluate(`(location.hash = "#/secretary", true)`)
    await app.page.waitFor(`document.querySelector("#view .secretarystream") !== null`, { timeout: 30000 })
    assert.equal(await app.page.evaluate<boolean>(`window.e2eMark === true`), true, "the tab was not reloaded")
    assert.equal(await app.page.evaluate<boolean>(`document.querySelector("#view .problem") === null`), true, "no problem is drawn")
  } finally {
    writeFileSync(BUILD, "e2e-1\n")
  }
  await app.page.navigate(`${SHELL}/#/`)
  await app.page.waitFor(`${controlledBy("e2e-1")} && document.querySelectorAll(".tree .row").length > 0`, { timeout: 20000 })
})

scene("a page whose code will not load says so in words and offers to load it again, never the error", async () => {
  await coldOn("e2e-1")
  // A page no worker serves, so its own requests are the ones failed: the Rust pages' module, and the worker that
  // would otherwise take the page over and fetch the module itself.
  await app.page.evaluate(`navigator.serviceWorker.getRegistrations().then((rs) => Promise.all(rs.map((r) => r.unregister())))`)
  await app.page.navigate("about:blank")
  await app.page.failRequests(["/views.js", "/views_bg.wasm", "/sw.js"])
  try {
    await app.page.navigate(`${SHELL}/#/secretary`)
    await app.page.waitFor(`document.querySelector("#view .problem .retry") !== null`, { timeout: 30000 })
    const said = await app.page.evaluate<string>(`document.getElementById("view").textContent`)
    assert.match(said, /This page could not be loaded/, said)
    assert.equal(/TypeError|import|views\.js/.test(said), false, said)
    // The message is the tiles' host's to draw: a rotation, or any resize, keeps it.
    await app.resize([PHONE[1], PHONE[0]])
    await app.resize(PHONE)
    assert.equal(await app.page.evaluate<boolean>(`document.querySelector("#view .problem .retry") !== null`), true, "a resize took the message away")
  } finally {
    await app.page.resumeRequests()
  }
  await app.page.evaluate(`(document.querySelector("#view .problem .retry").click(), true)`)
  await app.page.waitFor(`location.hash === "#/secretary" && document.querySelector("#view .secretarystream") !== null`, { timeout: 30000 })
  await app.page.navigate(`${SHELL}/#/`)
  await app.page.waitFor(`${controlledBy("e2e-1")} && document.querySelectorAll(".tree .row").length > 0`, { timeout: 30000 })
})

// A page that has not reloaded still holds this mark; a reload, of any kind, drops it.
const MARK = `(window.e2eMark = true)`
const marked = `window.e2eMark === true`
const line = `document.getElementById("updated")`
const lineSays = () => app.page.evaluate<string>(`${line}.hidden ? "" : ${line}.textContent`)
// The page to the background and back, as a phone's app switcher does; the browser's own is never hidden headless.
const shown = (state: "hidden" | "visible") =>
  `(Object.defineProperty(document, "visibilityState", { value: ${JSON.stringify(state)}, configurable: true }), document.dispatchEvent(new Event("visibilitychange")), true)`
const deploy = (id: string): void => writeFileSync(BUILD, `${id}\n`)
const coldOn = async (id: string): Promise<void> => {
  await app.page.navigate("about:blank")
  await app.page.forget(new URL(SHELL).origin)
  deploy(id)
  await app.open(SHELL)
  await app.page.waitFor(controlledBy(id), { timeout: 20000 })
}
// Every stream a document opens, kept where a scene can cut it. Headless Chromium's offline mode leaves an open
// stream open, so the cut is the browser's own: the socket closed and its error told, then the network back.
const STREAMS = `(() => {
  const Real = window.EventSource
  window.e2eStreams = []
  window.EventSource = class extends Real {
    constructor(url, init) { super(url, init); window.e2eStreams.push(this) }
  }
})()`
// The stream cut and back: the page's stream gives up, the network comes back, it opens anew, and the page asks
// which build the box serves.
const reconnect = async (): Promise<void> => {
  await app.page.evaluate(`(window.e2eStreams.forEach((s) => { s.close(); s.dispatchEvent(new Event("error")) }), true)`)
  await app.page.evaluate(`(window.dispatchEvent(new Event("online")), true)`)
}
const landedOn = (id: string) => `${controlledBy(id)} && document.readyState === "complete" && !(${marked})`
const land = async (id: string): Promise<void> => {
  try {
    await app.page.waitFor(landedOn(id), { timeout: 30000 })
  } catch (e) {
    const at = await app.page.evaluate<string>(`JSON.stringify({ reloaded: !(${marked}), worker: navigator.serviceWorker.controller?.scriptURL ?? null, apps: performance.getEntriesByType("resource").map((e) => new URL(e.name).pathname).filter((p) => p.endsWith("/app.js") || p === "/b/current") })`)
    throw new Error(`the page did not land on ${id}: ${at}`, { cause: e })
  }
}

const resume = async (): Promise<void> => {
  await app.page.evaluate(shown("hidden"))
  await app.page.evaluate(shown("visible"))
}
const ready = `!${line}.hidden && ${line}.textContent.includes("is ready")`
const settle = `new Promise((ok) => setTimeout(() => ok(true), 1500))`

scene("a running page hears a new build on a reconnect and as it comes back, and is offered it, never reloaded; Reload moves it and says so once", async () => {
  await coldOn("e2e-1")
  await app.page.beforeEveryDocument(STREAMS)
  await app.page.reload()
  await app.page.waitFor(`${controlledBy("e2e-1")} && document.querySelectorAll(".tree .row").length > 0`, { timeout: 20000 })
  await app.page.evaluate(MARK)
  deploy("e2e-2")
  await reconnect()
  await app.page.waitFor(ready, { timeout: 30000 })
  assert.match(await lineSays(), /^Suzatary \S+ is readyReloadDismiss$/)
  await app.page.click(".updateddismiss")
  await resume()
  await app.page.waitFor(settle)
  assert.equal(await lineSays(), "", "a dismissed build is not offered again")
  assert.equal(await app.page.evaluate<boolean>(`${marked} && ${controlledBy("e2e-1")}`), true, "nothing moved under the reader")
  deploy("e2e-2b")
  await resume()
  await app.page.waitFor(ready, { timeout: 30000 })
  await app.page.waitFor(settle)
  assert.equal(await app.page.evaluate<boolean>(marked), true, "coming back offers a newer build, and reloads nothing")
  await updatesPicture(app.page, "new version", "1-ready")
  // The box moves past the build it offered: Reload goes to the one it serves at the press. The page's question is held
  // while the pressed line is drawn, and its 2 s limit never fires in this document, so a slow runner is not a race.
  deploy("e2e-3")
  const answer = await app.page.holdRequests(["/api/about"])
  await app.page.evaluate(`(() => { const real = window.setTimeout; window.setTimeout = (f, ms, ...a) => (ms === 2000 ? 0 : real(f, ms, ...a)); return true })()`)
  await app.page.click(".updatedreload")
  await app.page.untilHeld()
  assert.match(await lineSays(), /^Suzatary \S+ is readyOpening…Dismiss$/)
  await updatesPicture(app.page, "new version", "2-opening")
  await answer()
  await land("e2e-3")
  await app.page.waitFor(`caches.keys().then((ns) => ns.filter((n) => n.startsWith(${JSON.stringify(site.cacheOf(""))})).join() === "suzatary-shell-e2e-3")`, { timeout: 20000 })
  await app.page.waitFor(`!${line}.hidden`, { timeout: 20000 })
  assert.match(await lineSays(), /^Updated to Suzatary \S+ \(e2e-3\)Dismiss$/)
  await app.page.click(".updateddismiss")
  assert.equal(await app.page.evaluate<boolean>(`${line}.hidden`), true)
  await app.page.reload()
  await app.page.waitFor(`${controlledBy("e2e-3")} && document.querySelectorAll(".tree .row").length > 0`, { timeout: 20000 })
  await app.page.waitFor(`fetch("/api/about").then(() => ${settle})`)
  assert.equal(await lineSays(), "", "said once: a plain reload says nothing")
})

const apps = () => app.page.evaluate<string[]>(`performance.getEntriesByType("resource").map((e) => new URL(e.name).pathname).filter((p) => p.endsWith("/app.js"))`)

scene("a start runs the build last heard with nothing asked of the box first, offers the box's newer one, and the next start runs it", async () => {
  await coldOn("e2e-3")
  deploy("e2e-4")
  await app.page.evaluate(MARK)
  await app.page.reload()
  await app.page.waitFor(`document.documentElement.dataset["started"] === "app" && document.readyState === "complete"`, { timeout: 30000 })
  assert.deepEqual(await apps(), ["/b/e2e-3/app.js"], "the build heard before the deploy")
  await app.page.waitFor(ready, { timeout: 30000 })
  await app.page.reload()
  await land("e2e-4")
  assert.deepEqual(await apps(), ["/b/e2e-4/app.js"])
  await app.page.waitFor(`!${line}.hidden`, { timeout: 20000 })
  assert.match(await lineSays(), /^Updated to Suzatary \S+ \(e2e-4\)/)
})

// Long enough to wrap past the box's most lines, so the last of them is only in view if the box follows the caret.
const DRAFT = "a draft typed before the deploy ".repeat(14).trim()
const composer = `document.querySelector("#compose")`
// The composer is drawn again as the page learns this device's key is trusted; words typed into the one it replaced
// would be typed into nothing, so the draft is typed into a box that has stood still, and seen there.
const typeDraft = async (): Promise<void> => {
  for (;;) {
    await app.page.waitFor(`(window.e2eBox = ${composer}) !== null`, { timeout: 20000 })
    await app.page.waitFor(settle)
    if (await app.page.evaluate<boolean>(`window.e2eBox === ${composer}`)) break
  }
  await app.page.type("#compose", DRAFT)
  await app.page.waitFor(`document.activeElement === ${composer} && ${composer}.value === ${JSON.stringify(DRAFT)}`, { timeout: 5000 })
  const inView = await app.page.evaluate<boolean>(`(() => {
    const box = ${composer}
    const r = box.getBoundingClientRect()
    return box.scrollTop + box.clientHeight >= box.scrollHeight - 1 && r.top >= 0 && r.bottom <= innerHeight
  })()`)
  assert.equal(inView, true, "the last line of the draft is in view")
}

scene("Reload keeps the composer's draft", async () => {
  await coldOn("e2e-4")
  await trustThisDevice(app.page, SHELL, INSTANCE)
  await app.page.navigate(`${SHELL}/#/secretary/default`)
  await app.page.waitFor(controlledBy("e2e-4"), { timeout: 20000 })
  await typeDraft()
  await app.page.evaluate(MARK)
  deploy("e2e-5")
  await resume()
  await app.page.waitFor(ready, { timeout: 30000 })
  assert.equal(await app.page.evaluate<boolean>(marked), true, "nothing reloaded by itself")
  await app.page.click(".updatedreload")
  await land("e2e-5")
  await app.page.waitFor(`${composer}?.value === ${JSON.stringify(DRAFT)}`, { timeout: 20000 })
})

scene("the line sits across the top at phone and desktop width", async () => {
  for (const [name, size] of [["phone", PHONE], ["desktop", DESKTOP]] as const) {
    await app.page.viewport(size[0], size[1])
    await app.page.navigate(`${SHELL}/#/`)
    await app.page.waitFor(`document.querySelectorAll(".tree .row").length > 0`, { timeout: 20000 })
    const box = await app.page.evaluate<{ left: number; right: number; top: number; view: number; header: number }>(`(() => {
      const bar = ${line}
      bar.hidden = false
      bar.replaceChildren(Object.assign(document.createElement("span"), { className: "updatedwhat", textContent: "Updated to Suzatary 0.0.0 (e2e)" }), Object.assign(document.createElement("button"), { className: "updateddismiss", textContent: "Dismiss" }))
      const r = bar.getBoundingClientRect()
      return { left: r.left, right: r.right, top: r.top, view: document.documentElement.clientWidth, header: document.querySelector("header").getBoundingClientRect().bottom }
    })()`)
    assert.ok(box.left >= 0 && box.right <= box.view, `${name}: inside the page: ${JSON.stringify(box)}`)
    assert.ok(box.top >= box.header - 1, `${name}: under the header: ${JSON.stringify(box)}`)
    assert.equal(await app.page.evaluate<number>(`document.documentElement.scrollWidth - document.documentElement.clientWidth`), 0, `${name}: no sideways scroll`)
    const shots = process.env["SUZATARY_E2E_SHOTS"]
    if (shots !== undefined && shots !== "") await app.page.screenshot(`${shots}/updated-${name}.png`)
    await app.page.viewport(PHONE[0], PHONE[1])
    await app.page.reload()
  }
})

scene("a tab on an old build loads only that build's files, though the box moved and its worker was stopped before its first Typst view", async () => {
  await coldOn("e2e-5")
  await app.page.waitFor(`${controlledBy("e2e-5")} && document.querySelectorAll(".tree .row").length > 0`, { timeout: 20000 })
  assert.ok(!(await kept("suzatary-shell-e2e-5")).includes("/b/e2e-5/typeset.js"), "this build never drew a Typst view")
  await app.page.evaluate(MARK)
  deploy("e2e-6")
  // A browser stops an idle worker; nothing it held in memory is left to say which build this tab runs.
  await app.page.stopWorkers()
  const seen = await app.page.answeredBy([...site.manifest.files, ...site.manifest.kept])
  await app.page.evaluate(`(location.hash = "#/typst", true)`)
  // The Typst view's module and kit are asked for; the old build's are gone from the box and were never kept.
  await app.page.waitFor(`performance.getEntriesByType("resource").some((e) => e.name.endsWith(${JSON.stringify(TYPST_MODULE)}) || e.name.endsWith("typeset.js"))`, { timeout: 20000 })
  await app.page.waitFor(`new Promise((ok) => setTimeout(() => ok(true), 1500))`)
  // `b/current` is the loader's ask of the box's build, as the page loaded: a name, no build's file.
  const asked = await app.page.evaluate<string[]>(`performance.getEntriesByType("resource").map((e) => new URL(e.name).pathname).filter((p) => p.startsWith("/b/") && p !== "/b/current")`)
  assert.ok(asked.length > 0, "the page asked for its build's files")
  assert.deepEqual(asked.filter(p => !p.startsWith("/b/e2e-5/")), [], "nothing of another build")
  assert.deepEqual(seen().map(r => new URL(r.url).pathname).filter(p => !p.startsWith("/b/e2e-5/")), [], "nothing of another build answered")
  assert.equal(await app.page.evaluate<boolean>(marked), true, "the tab was not reloaded")
  await app.page.navigate(`${SHELL}/#/`)
})

// A fresh document, started until it runs `id` under its worker: the first start after a deploy runs the build heard
// before it, and hears the new one behind its answer.
const startOn = async (id: string): Promise<void> => {
  await app.page.navigate("about:blank")
  await app.page.forget(new URL(SHELL).origin)
  deploy(id)
  for (let k = 0; k < 3; k++) {
    await app.page.navigate("about:blank")
    await app.page.navigate(`${SHELL}/#/`)
    await app.page.waitFor(`document.documentElement.dataset["started"] === "app" && document.querySelectorAll(".tree .row").length > 0`, { timeout: 30000 })
    await app.page.waitFor(`fetch("/api/about").then(() => ${settle})`)
    if (await app.page.evaluate<boolean>(controlledBy(id))) return
  }
  await land(id)
}

scene("a new build that names the same Typst module draws a Typst view with no fetch of it, and the content cache keeps only what the build names", async () => {
  await startOn("e2e-6")
  await app.page.evaluate(`(location.hash = "#/typst", true)`)
  await app.page.waitFor(`document.querySelector(".typstframe .tview") !== null`, { timeout: 30000 })
  // Another typesetter's module, as an older build would have kept it.
  const older = `typeset_bg-${"0".repeat(64)}.wasm`
  await app.page.evaluate(`caches.open(${JSON.stringify(site.CONTENT)}).then((c) => c.put(${JSON.stringify(shell.contentKey(older))}, new Response("older", { headers: { "content-type": "application/wasm" } }))).then(() => true)`)
  deploy("e2e-9")
  try {
    // The new build's worker takes this page of the old build over and sweeps; the page still runs e2e-6, so nothing goes.
    await app.page.evaluate(`navigator.serviceWorker.register(${JSON.stringify(shell.script("e2e-9"))}).then(() => true)`)
    await app.page.waitFor(`${controlledBy("e2e-9")} && navigator.serviceWorker.controller.state === "activated"`, { timeout: 30000 })
    assert.equal(await app.page.evaluate<boolean>(inContent(older)), true, "a module stays while a page of another build is open")
    const seen = await app.page.answeredBy([`/${TYPST_MODULE}`])
    await startOn("e2e-9")
    await app.page.evaluate(`(location.hash = "#/typst", true)`)
    await app.page.waitFor(`document.querySelector(".typstframe .tview") !== null`, { timeout: 30000 })
    assert.deepEqual(seen().map(r => `${new URL(r.url).pathname} ${r.by}`), [`/b/e2e-9/${TYPST_MODULE} cache-storage`], "the module is the content cache's, never the box's")
    await app.page.waitFor(`${inContent(older)}.then((held) => !held)`, { timeout: 20000 })
    assert.equal(await app.page.evaluate<boolean>(inContent(TYPST_MODULE)), true, "the module the build names stays")
  } finally {
    deploy("e2e-6")
  }
})

scene("a Typst module whose bytes are not the ones its name promises is never kept, and the page says Typst did not load", async () => {
  await startOn("e2e-6")
  await app.page.evaluate(`caches.open(${JSON.stringify(site.CONTENT)}).then((c) => c.delete(${JSON.stringify(shell.contentKey(TYPST_MODULE))})).then(() => true)`)
  // The module cut short under its full name; the box serves a file's .br before the file, so that goes aside.
  const module = `${DIST}/${TYPST_MODULE}`
  renameSync(module, `${module}.kept`)
  renameSync(`${module}.br`, `${module}.br.kept`)
  writeFileSync(module, readFileSync(`${module}.kept`).subarray(0, 4096))
  try {
    await app.page.navigate("about:blank")
    await app.page.navigate(`${SHELL}/#/typst`)
    await app.page.waitFor(`document.querySelector(".typstframe .problem") !== null`, { timeout: 30000 })
    const said = await app.page.evaluate<string>(`document.querySelector(".typstframe .problem").textContent`)
    assert.match(said, /^Typst did not load: .*HTTP 502 Not the bytes its name promises$/, said)
    assert.equal(await app.page.evaluate<boolean>(inContent(TYPST_MODULE)), false, "the cut module is kept nowhere")
  } finally {
    renameSync(`${module}.kept`, module)
    renameSync(`${module}.br.kept`, `${module}.br`)
  }
  await app.page.navigate("about:blank")
  await app.page.navigate(`${SHELL}/#/typst`)
  await app.page.waitFor(`document.querySelector(".typstframe .tview") !== null`, { timeout: 30000 })
  await app.page.waitFor(inContent(TYPST_MODULE), { timeout: 20000 })
})

scene("an old build's files are the box's 404 once it moved, and a tab on that build still draws a page from its cache", async () => {
  await startOn("e2e-6")
  await app.page.evaluate(MARK)
  deploy("e2e-6b")
  for (const f of ["views.js", "views_bg.wasm"])
    assert.equal((await fetch(`${SHELL}/b/e2e-6/${f}`)).status, 404, `the box serves no ${f} of a build it moved from`)
  await app.page.evaluate(`(location.hash = "#/typst", true)`)
  await app.page.waitFor(`document.querySelector(".typstpane") !== null`, { timeout: 30000 })
  assert.equal(await app.page.evaluate<boolean>(marked), true, "the tab was not reloaded")
  deploy("e2e-6")
})

scene("a tab whose build's worker a newer tab's worker took over still draws a page it never opened, from its own build's cache", async () => {
  await startOn("e2e-6")
  await app.page.evaluate(MARK)
  deploy("e2e-8")
  try {
    // Done from this tab, since over the fixture's HTTP/1.1 a second tab would wait on the six connections a host gets,
    // which this one's streams hold; the new build's worker claims every tab.
    await app.page.evaluate(`navigator.serviceWorker.register(${JSON.stringify(shell.script("e2e-8"))}).then(() => true)`)
    await app.page.waitFor(controlledBy("e2e-8"), { timeout: 30000 })
    assert.equal(await app.page.evaluate<boolean>(`document.querySelector(".typstpane") === null`), true, "the tab had not opened the page")
    await app.page.evaluate(`(location.hash = "#/typst", true)`)
    await app.page.waitFor(`document.querySelector(".typstpane") !== null`, { timeout: 30000 })
    assert.equal(await app.page.evaluate<boolean>(`${marked} && ${controlledBy("e2e-8")}`), true, "the same document, under the newer worker")
  } finally {
    deploy("e2e-6")
  }
})

// The order that left a page on the old build's worker. The new one asks to take over while the old one still answers a
// request; requests start the old one again as the browser stops it, which drops the order. Chromium acts on the first
// ask of a waiting worker alone, so no later `skipWaiting` gives the order again.
scene("a new build's worker takes over though requests start the old one again as the browser stops it", async () => {
  await startOn("e2e-6")
  const old = await app.page.workerVersion("build=e2e-6", "activated")
  await app.page.evaluate(`(navigator.serviceWorker.addEventListener("message", (e) => { if (e.data.type === "takeover") window.e2eAsked = true }), true)`)
  // Kept on first use, so the old build's worker asks the box for it and the new one's install does not.
  const held = await app.page.holdWorkerRequest("build=e2e-6", "/b/e2e-6/typst/kit.typ")
  await app.page.evaluate(`(void fetch("/b/e2e-6/typst/kit.typ").catch(() => {}), true)`)
  await held.arrived
  deploy("e2e-8")
  try {
    await app.page.evaluate(`(void navigator.serviceWorker.register(${JSON.stringify(shell.script("e2e-8"))}), true)`)
    await app.page.workerVersion("build=e2e-8", "installed")
    await app.page.runInWorker("build=e2e-8", "void self.skipWaiting()")
    await app.page.stopWorker(old, `Promise.all([...Array(20).keys()].map((ms) => new Promise((ok) => setTimeout(ok, ms)).then(() => fetch("/b/current")))).then(() => true)`)
    await held.release()
    await app.page.waitFor(controlledBy("e2e-8"), { timeout: 10000 })
    assert.equal(await app.page.evaluate<boolean>(`window.e2eAsked === true`), true, "the takeover was dropped, and asked for again")
  } finally {
    await held.release()
    deploy("e2e-6")
  }
})

// A build whose files differ from the one the worker kept: its page marks itself, and its app draws a host the old
// build's page never had. Undone after, so the scenes that follow serve the build they were built from.
const differing = (): (() => void) => {
  const files = ["index.html", "app.js"]
  for (const f of files) {
    copyFileSync(`${DIST}/${f}`, `${DIST}/${f}.kept`)
    // The server serves a file's .br before the file; the new build has none.
    if (existsSync(`${DIST}/${f}.br`)) renameSync(`${DIST}/${f}.br`, `${DIST}/${f}.br.kept`)
  }
  writeFileSync(`${DIST}/index.html`, readFileSync(`${DIST}/index.html.kept`, "utf8").replace("</head>", `<meta name="e2e-page" content="new" /></head>`))
  writeFileSync(`${DIST}/app.js`, `${readFileSync(`${DIST}/app.js.kept`, "utf8")}\ndocument.getElementById("view").before(Object.assign(document.createElement("div"), { id: "e2enewhost" }));\n`)
  return () => {
    for (const f of files) {
      renameSync(`${DIST}/${f}.kept`, `${DIST}/${f}`)
      if (existsSync(`${DIST}/${f}.br.kept`)) renameSync(`${DIST}/${f}.br.kept`, `${DIST}/${f}.br`)
    }
  }
}

scene("a cold start runs a new build that draws a host the old page lacks, under the old build's worker and page", async () => {
  await startOn("e2e-6")
  const undo = differing()
  try {
    deploy("e2e-7")
    // The first start runs the build heard before the deploy, and hears the new one behind its answer.
    await app.page.navigate("about:blank")
    await app.page.navigate(`${SHELL}/#/`)
    await app.page.waitFor(`document.documentElement.dataset["started"] === "app"`, { timeout: 30000 })
    assert.deepEqual(await apps(), ["/b/e2e-6/app.js"])
    await app.page.waitFor(ready, { timeout: 30000 })
    await app.page.navigate("about:blank")
    await app.page.navigate(`${SHELL}/#/`)
    await app.page.waitFor(`document.getElementById("e2enewhost") !== null && document.documentElement.dataset["started"] === "app"`, { timeout: 30000 })
    assert.equal(await app.page.evaluate<boolean>(`document.querySelector('meta[name="e2e-page"]') === null`), true, "the old build's worker served its own page")
    const files = await app.page.evaluate<string[]>(`performance.getEntriesByType("resource").map((e) => new URL(e.name).pathname).filter((p) => p.endsWith("/app.js") || p.endsWith(".css"))`)
    assert.deepEqual(files.sort(), ["/b/e2e-7/app.js", "/b/e2e-7/style.css", "/b/e2e-7/tokens.css"])
    await app.page.waitFor(`document.querySelectorAll(".tree .row").length > 0`, { timeout: 20000 })
  } finally {
    undo()
  }
})

scene("a rejection nobody handled reaches the box's log as one line", async () => {
  await app.open(WRITE_BASE)
  await app.page.evaluate(`(Promise.reject(new Error("e2e beacon rejection")), true)`)
  await app.page.waitFor(`new Promise((ok) => setTimeout(() => ok(true), 200))`)
  const until = Date.now() + 10000
  while (!logged("e2e beacon rejection") && Date.now() < until) await new Promise(ok => setTimeout(ok, 100))
  const line = readFileSync(LOG, "utf8").split("\n").find(l => l.includes("e2e beacon rejection")) ?? ""
  assert.match(line, /client rejection from \S+ on build dev at todos \(.*Chrome\/\d+\.\d+\.\d+\.\d+/, line)
})

scene("a core that will not load is told to the box", async () => {
  await app.open(WRITE_BASE)
  await app.page.failRequests(["prodrome_bg.wasm"])
  try {
    await app.page.reload()
    const until = Date.now() + 15000
    while (!logged("client core from") && Date.now() < until) await new Promise(ok => setTimeout(ok, 100))
    assert.ok(logged("client core from"), "the core's failure is in the log")
  } finally {
    await app.page.resumeRequests()
  }
})
