// The line of readings the pages hold back: its button shows what waits at the press.

import { test } from "node:test"
import assert from "node:assert/strict"

import { news } from "../src/view/toast"

class FakeNode {
  hidden = true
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
  Node: FakeNode,
  document: { body: new FakeNode(), getElementById: () => box, createElement: () => new FakeNode(), createTextNode: () => new FakeNode(), dispatchEvent: () => true },
})

const page = () => ({ isConnected: true }) as { isConnected: boolean } & HTMLElement

test("Show calls the page that holds at the press, when another page's equal count took the line", () => {
  const shown: string[] = []
  const first = page()
  news({ type: "Changed", rows: 1 }, () => shown.push("first"), first)
  first.isConnected = false
  news({ type: "Changed", rows: 1 }, () => shown.push("second"), page())
  assert.equal(box.kids[0], "1 update")
  ;(box.kids[1] as FakeNode).press()
  assert.deepEqual(shown, ["second"])
})
