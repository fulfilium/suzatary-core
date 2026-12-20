// The rehearsal worker drives each page's class through its rehearsal (`Hosted::rehearsal`) as `prosopon/run.ts` does.
// V8 compiles a wasm function at its first call, into the module every thread shares, so a visit finds compiled what
// the rehearsal's inputs reach; what only a later reading reaches compiles on the page's thread.

import deliver, { named } from "../prosopon/deliver"
import { type Written, written } from "./written"
import time from "../app/time"
import rehearsal from "./rehearsal"

type Glue = typeof import("./views.js")

// The worker's own scope, typed by what this file uses of it (the program's lib is the DOM's).
type Scope = {
  addEventListener: (t: "message", f: (e: MessageEvent<rehearsal.Said>) => void) => void
  postMessage: (told: rehearsal.Told) => void
}
const scope: Scope = self

type Rehearsal = { readonly flags: unknown; readonly inputs: readonly Written[] }

const rehearse = async (module: WebAssembly.Module): Promise<void> => {
  const glue: Glue = await import("./views.js")
  await glue.default({ module_or_path: module })
  // The window the app tells the framework: its pages hold no row still, so it is empty (`pages/program.ts`).
  const inView = new Uint32Array()
  // The stream first: it is the page a visit most often opens on, and its first reading the heaviest.
  for (const Page of [glue.SecretaryPage, glue.TodosPage, glue.ConversationPage, glue.InboxPage, glue.NeedsYouPage, glue.SettingsPage, glue.SheetPage]) {
    const text = Page.rehearsal()
    if (text === undefined) continue
    // A page whose rehearsal is refused, its flags included, costs only its own warmth: the next is still rehearsed.
    let page: InstanceType<typeof Page> | undefined
    try {
      const { flags, inputs }: Rehearsal = JSON.parse(text)
      page = new Page(JSON.stringify(flags))
      page.first()
      page.effects()
      page.subs()
      page.waiting()
      for (const input of inputs) {
        const delivered = written(input)
        named(page, delivered)
        deliver(page, delivered)
        page.effects()
        page.subs()
        page.waiting()
        // What the host asks after each step: the window, through which the held readings pass.
        page.look(inView)
      }
      page.show()
    } catch (e) {
      console.warn("rehearsal", e)
    } finally {
      page?.free()
    }
  }
  // The two verbs the page's thread calls on this module outside a page (`web/src/stores/folds.ts`), over a fold's heads and instant.
  glue.fold_key(JSON.stringify([["life", ["h"]], ["suzatary", null]]))
  glue.fold_until("2026-10-05T04:00:00")
}

scope.addEventListener("message", e => {
  const said = e.data
  switch (said.type) {
    case "Zone":
      return scope.postMessage({ type: "Offsets", zone: said.zone, offsets: time.offsets({ name: said.zone }, ...rehearsal.span(said.now)) })
    case "Module":
      return void rehearse(said.module)
        .catch((err: unknown) => console.warn("rehearsal", err))
        .finally(() => {
          scope.postMessage({ type: "Rehearsed" })
          close()
        })
  }
})
