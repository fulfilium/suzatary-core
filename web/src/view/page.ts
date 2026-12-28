// The box moving is heard by what the page reads, never told to the page.

interface Mounted {
  readonly destroy: () => void
}

// A page with its code loaded, drawn in one synchronous step.
export type Draw = (root: HTMLElement) => Mounted
