// The framework's browser hosts that need this application's words: which Escape a page takes itself, and which press
// moves the list under a finger. The hosts are `prosopon/layers.ts` and `prosopon/stay.ts`.

import layers from "../prosopon/layers"
import names from "../prosopon/names"
import stay from "../prosopon/stay"
import loaded from "../pages/loaded"

export namespace hosts {
  // The stack of sheets (`app/pages/src/layers.rs`) once its module is here. A Typst editor with its completions open
  // takes the Escape that closes them.
  export const layersOn = (): void =>
    void loaded.ready.then(glue =>
      layers.install(new glue.Stacking(), { claims: event => event.key === "Escape" && document.querySelector(names.at(".sourcefield-menu:not([hidden])")) !== null }),
    )

  // A checkbox, and a button of an open row or of the pile, can take its item away, and what stands below moves up.
  export const stayOn = (): void =>
    stay.install({ controls: "button, a[href], [data-intent]", marks: control => (control.matches(names.at(".unfolds .checkbox, .unfolds .button, .settledbatch .button")) ? control.closest(".unfolds, .settledbatch") : null) })
}
export default hosts
