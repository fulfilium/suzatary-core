// Serves a built example (`scripts/prosopon-example.sh build`) on this machine's loopback: `node serve.mjs <dir> [port]`.
// Port 0 takes any free port. It prints the address it serves, as one line.

import { createServer } from "node:http"
import { readFile } from "node:fs/promises"
import { extname, join, normalize, resolve, sep } from "node:path"

const [dir, port = "8788"] = process.argv.slice(2)
if (dir === undefined) {
  console.error("usage: node serve.mjs <dir> [port]")
  process.exit(64)
}
const base = resolve(dir)
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" }

createServer(async (request, response) => {
  const path = normalize(decodeURIComponent(new URL(request.url ?? "/", "http://localhost").pathname))
  const file = resolve(join(base, path.endsWith("/") ? `${path}index.html` : path))
  if (!file.startsWith(base + sep)) return void response.writeHead(403).end()
  try {
    const body = await readFile(file)
    response.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" }).end(body)
  } catch {
    response.writeHead(404).end("not found")
  }
}).listen(Number(port), "127.0.0.1", function () {
  console.log(`http://127.0.0.1:${this.address().port}/`)
})
