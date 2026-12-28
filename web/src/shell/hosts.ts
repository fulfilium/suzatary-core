// The framework's host of layers, `prosopon/layers.ts`, with this application's word: which Escape a page takes itself.

import layers from "../prosopon/layers"
import names from "../prosopon/names"
import loaded from "../pages/loaded"

export namespace hosts {
  // The stack of sheets (`app/pages/src/layers.rs`) once its module is here. A Typst editor with its completions open
  // takes the Escape that closes them.
  export const layersOn = (): void =>
    void loaded.ready.then(glue =>
      layers.install(new glue.Stacking(), { claims: event => event.key === "Escape" && document.querySelector(names.at(".sourcefield-menu:not([hidden])")) !== null }),
    )
}
export default hosts
