// A value kept by what it was made from: made once while that stands, whoever else asks meanwhile.

import { test } from "node:test"
import assert from "node:assert/strict"

import last from "../src/algebra/last"
import { forAll } from "./gen"

test("law: each name's value is made once for what it is made from, however the asks of other names fall between", () =>
  forAll(300, r => {
    const freed: object[] = []
    const kept = last.each<number, { readonly of: string }>(Object.is, a => void freed.push(a))
    const now = new Map<string, { readonly k: number; readonly a: object }>()
    const replaced: object[] = []
    for (let i = 0; i < 40; i += 1) {
      const name = r.pick(["a", "b", "c"])
      const k = r.int(3)
      const stood = now.get(name)
      let made = 0
      const a = kept(name, k, () => {
        made += 1
        return { of: `${name}/${k}` }
      })
      assert.equal(a.of, `${name}/${k}`)
      if (stood?.k === k) assert.deepEqual([made, a === stood.a], [0, true])
      else {
        assert.equal(made, 1)
        if (stood !== undefined) replaced.push(stood.a)
      }
      now.set(name, { k, a })
    }
    assert.deepEqual(freed, replaced)
  }))
