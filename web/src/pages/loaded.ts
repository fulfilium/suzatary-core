// The views module once it has loaded, for a part drawn inside a page: a page is mounted only after the load.

export namespace loaded {
  type Glue = typeof import("./views.js")
  let held: Glue | null = null
  let heard: (glue: Glue) => void = () => {}

  // Settles once, when the module is kept.
  export const ready: Promise<Glue> = new Promise(k => (heard = k))

  export const keep = (glue: Glue): void => {
    held = glue
    heard(glue)
  }

  // For a draw that may come before the load and can do without the module.
  export const peek = (): Glue | null => held

  export const views = (): Glue => {
    if (held === null) throw new Error("a part asked for the views module before it loaded")
    return held
  }
}
export default loaded
