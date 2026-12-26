// The document as the drawings need it: an element that keeps its attributes and its children, set as the globals.

export class FakeNode {}
export class FakeElement extends FakeNode {
  readonly attrs = new Map<string, string>()
  readonly kids: FakeNode[] = []
  constructor(readonly tag: string) {
    super()
  }
  setAttribute(k: string, v: string) {
    this.attrs.set(k, v)
  }
  appendChild(k: FakeNode) {
    this.kids.push(k)
  }
  addEventListener() {}
}

/** An element and every element under it, in the order they are drawn. */
export const all = (e: FakeElement): FakeElement[] => [e, ...e.kids.flatMap(k => (k instanceof FakeElement ? all(k) : []))]

Object.assign(globalThis, {
  Node: FakeNode,
  document: {
    createElement: (tag: string) => new FakeElement(tag),
    createElementNS: (_: string, tag: string) => new FakeElement(tag),
    createTextNode: () => new FakeNode(),
  },
})
