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
  // The window a visit tells the framework (`prosopon/run.ts`): the elements in view, here the first of the page's painted ids,
  // so a reading that moves them is held and the path that holds it is compiled before a visit needs it.
  const inView = Uint32Array.from({ length: 256 }, (_, i) => i)
  // The stream first: it is the page a visit most often opens on, and its first reading the heaviest.
  // The desk runs on the page's thread alone, so the bar's rehearsal also holds an address with a query for it.
  for (const Page of [glue.SecretaryPage, glue.TodosPage, glue.ConversationPage, glue.InboxPage, glue.StripPage, glue.BarPage, glue.SettingsPage]) {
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
      page.news()
      const take = (to: InstanceType<typeof Page>, input: Written): void => {
        const delivered = written(input)
        named(to, delivered)
        deliver(to, delivered)
        to.effects()
        to.subs()
        to.news()
      }
      for (const input of inputs) {
        take(page, input)
        // What the host asks after each step: the window, through which the held readings pass.
        page.look(0, inView)
        // The draw the host makes of each frame: a reading after the first meets a painted tree, the path a visit takes.
        page.show()
        page.next_new()
      }
      page.show()
      // The box's write for a turn, which the tab tells the page once an act's effect has written.
      page.wrote("")
      // An ask the host will not answer, as the tab lets go of the one an `Again` names (`prosopon/run.ts`).
      page.let_go(0)
      // The page leaves the screen, hears there and returns. A hidden page keeps a copy of its model at a reading that
      // follows a step of the person's, so a move of the address goes before the inputs.
      page.hide()
      take(page, { type: "Moved", hash: "" })
      for (const input of inputs) take(page, input)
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
