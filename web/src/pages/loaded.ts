// The views module once it has loaded, for a part drawn inside a page: a page is mounted only after the load.

export namespace loaded {
  type Glue = typeof import("./views.js")
  let held: Glue | null = null

  export const keep = (glue: Glue): void => {
    held = glue
  }

  export const views = (): Glue => {
    if (held === null) throw new Error("a part asked for the views module before it loaded")
    return held
  }
}
export default loaded
