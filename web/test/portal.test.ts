// portal's laws: a page with no app asks nothing, an app without a method is not asked for it, and a save ends only in the
// app's own answer to it.

import { test } from "node:test"
import assert from "node:assert/strict"

import portal from "../src/app/portal"

test("a wipe asks the shell to forget, and a page with no shell asks nothing", () => {
  let forgot = 0
  portal.forget({ [portal.BRIDGE]: { forget: () => void forgot++ } })
  portal.forget({})
  portal.forget({ [portal.BRIDGE]: {} })
  assert.equal(forgot, 1)
})

// A page whose app sends `messages` for each save it is asked, `ID` standing for that save's.
const app = (messages: readonly { data: object; origin?: string }[]): EventTarget => {
  const page = new EventTarget()
  Reflect.set(page, portal.BRIDGE, {
    save: (id: string) =>
      queueMicrotask(() => {
        for (const { data, origin } of messages)
          page.dispatchEvent(new MessageEvent("message", { data: JSON.stringify(data).replace("ID", id), origin: origin ?? "" }))
      }),
  })
  return page
}

const saved = (page: EventTarget): Promise<portal.Answer> => {
  const saver = portal.saver(page)
  assert.equal(saver.type, "App")
  return saver.type === "App" ? saver.save({ name: "a.pdf", media: "application/pdf", base64: "" }) : Promise.reject(saver)
}

test("a save ends in the answer the app gives to it, whichever it is", async () => {
  for (const answer of ["saved", "dismissed", "failed"] as const) assert.equal(await saved(app([{ data: { save: "ID", answer } }])), answer)
})

test("law: no message but the app's answer to this save ends it", async () => {
  const page = app([
    { data: { save: "another", answer: "saved" } },
    { data: { save: "ID", answer: "saved" }, origin: "https://elsewhere.example" },
    { data: { save: "ID", answer: "yes" } },
    { data: { pushToken: "a-token" } },
    { data: { save: "ID", answer: "failed" } },
  ])
  assert.equal(await saved(page), "failed")
})

test("a browser has no app to ask, and an app built before the method is outdated", () => {
  const before = new EventTarget()
  Reflect.set(before, portal.BRIDGE, { forget: () => {} })
  assert.equal(portal.saver(new EventTarget(), "Mozilla/5.0").type, "Browser")
  assert.equal(portal.saver(new EventTarget(), `Mozilla/5.0 ${portal.AGENT}`).type, "Outdated")
  assert.equal(portal.saver(before, "Mozilla/5.0").type, "Outdated")
})
