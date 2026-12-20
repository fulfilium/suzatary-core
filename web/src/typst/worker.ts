// The editor's Typst, in a worker the page can terminate: Prosopon's `sourcework.serve` over the typesetter module the build hashes.

import sourcework from "../prosopon/sourcework"

const at = (file: string): URL => new URL(`./${file}`, self.location.href)

sourcework.serve({ script: at("typeset.js"), wasm: at(__CONTENT__["typeset_bg.wasm"]), fonts: [] })
