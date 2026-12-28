// The editor's Typst, in a worker the page can terminate: Prosopon's `sourcework` over the typesetter module the build hashes.

import { serve } from "../prosopon/away"
import sourcework from "../prosopon/sourcework"

const at = (file: string): URL => new URL(`./${file}`, self.location.href)

serve(sourcework.load({ script: at("typeset.js"), wasm: at(__CONTENT__["typeset_bg.wasm"]), fonts: [] }))
