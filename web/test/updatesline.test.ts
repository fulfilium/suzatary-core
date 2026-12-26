// The box of the notice and of the line of readings the pages hold back. The line's button shows what waits at the
// press, and the box fades with its words in it.

import { test } from "node:test"
import assert from "node:assert/strict"

import { aside, news } from "../src/view/toast"

class FakeNode {
  hidden = true
  inert = false
  readonly style = { cssText: "" }
  kids: unknown[] = []
  press: () => void = () => {}
  setAttribute() {}
  addEventListener(_: string, f: () => void) {
    this.press = f
  }
  append(...kids: unknown[]) {
    this.kids.push(...kids)
  }
  appendChild(kid: unknown) {
    this.kids.push(kid)
  }
  replaceChildren(...kids: unknown[]) {
    this.kids = kids
  }
}
const box = new FakeNode()
Object.assign(globalThis, {
  window: { setTimeout: (f: () => void, ms: number) => setTimeout(f, ms), clearTimeout: (t: number) => clearTimeout(t) },
  getComputedStyle: () => ({ getPropertyValue: () => "8s" }),
  Node: FakeNode,
  document: { documentElement: new FakeNode(), body: new FakeNode(), getElementById: () => box, createElement: () => new FakeNode(), createTextNode: () => new FakeNode(), dispatchEvent: () => true },
})

const page = () => ({ isConnected: true }) as { isConnected: boolean } & HTMLElement

test("Show calls the page that holds at the press, when another page's equal count took the line", () => {
  const shown: string[] = []
  const [first, second] = [page(), page()]
  news({ type: "Changed", rows: 1 }, () => shown.push("first"), first)
  first.isConnected = false
  news({ type: "Changed", rows: 1 }, () => shown.push("second"), second)
  assert.equal(box.kids[0], "1 update")
  ;(box.kids[1] as FakeNode).press()
  assert.deepEqual(shown, ["second"])
  news({ type: "None" }, () => {}, second)
})

test("a line or a notice that ends keeps its words in the box it hides, which takes no press", (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] })
  const at = page()
  news({ type: "New", rows: 2 }, () => {}, at)
  news({ type: "None" }, () => {}, at)
  assert.deepEqual([box.kids[0], box.hidden, box.inert], ["2 new", true, true])
  aside("Saved")
  assert.deepEqual([box.kids[0], box.hidden, box.inert], ["Saved", false, false])
  t.mock.timers.tick(60_000)
  assert.deepEqual([box.kids[0], box.hidden, box.inert], ["Saved", true, true])
})
