// The app shell: which files are one build, their names (`b/<build>/app.js`) and the cache that holds them, so no page
// runs two builds' files and a page of an old build runs for as long as it is open. The application names its files and
// its caches in its manifest (`over`); nothing here is its own.

export namespace shell {
  export type Build = { type: "Stamped"; id: string } | { type: "Dev" }
  // `<name>-<SHA-256 in hex>.<ext>`: under every build's name, the same bytes for ever.
  export type ContentNamed = { file: string; plain: string; digest: string; type: string }
  // A file the worker keeps: one build's, in that build's cache and swept with it (`unused`), or named by its bytes, in
  // the one content cache that no build's sweep takes (`stale`).
  export type Kept = { type: "Built"; build: string; file: string } | { type: "Content"; named: ContentNamed }
  // A request to the worker: the page and its loader, from its own cache; the box's build, as last heard; the
  // address a page navigates to for a takeover; a file it keeps; or nothing of the shell's, the API least of all.
  export type Route =
    | { type: "Root"; file: string }
    | { type: "Current" }
    | { type: "Takeover" }
    | { type: "Kept"; kept: Kept }
    | { type: "Pass" }
  export type Cache = { type: "Build"; id: string } | { type: "Content" } | { type: "Heard" } | { type: "Foreign" }
  // What a page running a build says of it, by the builds this device last ran: nothing on its first, once on a new one.
  export type News = { type: "Known" } | { type: "First"; id: string } | { type: "New"; id: string }
  // The line across the top: the build this page started on, said once per device, a served build the reader may load, or
  // the one they pressed Reload for.
  export type Line =
    | { type: "None" }
    | { type: "Updated"; version: string; revision: string }
    | { type: "Ready"; version: string }
    | { type: "Leaving"; version: string }

  // What an application names: the prefix of its caches, its pages, its files and the type of each file named by its bytes.
  export type Manifest = {
    // The page and its loader: build-free names, each worker's own copy.
    readonly name: string
    readonly pages: readonly string[]
    // The files every build has by these names; its chunks besides are named by content, handed to the worker at build.
    readonly files: readonly string[]
    // Kept on first use rather than at install.
    readonly kept: readonly string[]
    // Each file a build may name by its bytes, with the one type a kept response of it may have.
    readonly content: Readonly<Record<string, string>>
    // Sent to the box without waking the worker (Chromium's static routes): an older worker woken as it gives way to a
    // newer one holds the newer one waiting.
    readonly network: readonly string[]
  }
  // What a build names each file named by its bytes (`__CONTENT__`, written by `scripts/build-web.sh`).
  export type Content = Readonly<Record<string, string>>

  // A dev binary names no build, so nothing can be kept under it: a dev tab always runs the network's files.
  export const DEV = "dev"
  export const build = (id: string): Build => (id === "" || id === DEV ? { type: "Dev" } : { type: "Stamped", id })
  // The name a build's files are loaded under, `dev` for a dev binary, as the box serves them.
  export const named = (b: Build): string => (b.type === "Stamped" ? b.id : DEV)
  export const BUILT = "b/"
  // Where the box names the build it serves, beside the files (`serve::versioned`).
  export const CURRENT = "b/current"
  // Where a hidden frame navigates so that the browser tries a waiting worker's takeover again; the worker answers it with
  // no document, so the frame never becomes a page the sweep would ask.
  export const TAKEOVER = "b/takeover"
  export const under = (b: string, file: string): string => `${BUILT}${b}/${file}`
  // The build a page's or a worker's own file was loaded under; a file named by none is a dev build's.
  export const ownBuild = (fileUrl: string): Build => {
    const m = /\/b\/([^/]+)\//.exec(new URL(fileUrl).pathname)
    return build(m?.[1] ?? "")
  }
  export const fold = <R>(b: Build, on: { stamped: (id: string) => R; dev: () => R }): R =>
    b.type === "Stamped" ? on.stamped(b.id) : on.dev()

  // A chunk's name (`<name>-<hash>.js`) says it is some build's: a worker serves an older build's tab its chunks.
  export const chunk = (file: string): boolean => /^[a-z][a-z0-9_]*-[A-Z0-9]{8}\.js$/.test(file)

  export const contentKey = (file: string): string => `c/${file}`
  export const promised = (n: ContentNamed, digest: ArrayBuffer): boolean =>
    [...new Uint8Array(digest)].map(b => b.toString(16).padStart(2, "0")).join("") === n.digest

  export const script = (id: string) => `./sw.js?build=${encodeURIComponent(id)}`
  export const buildOf = (scriptUrl: string): Build => build(new URL(scriptUrl).searchParams.get("build") ?? "")

  // `last` is the build this device last announced; a dev build has no revision to name.
  export const news = (last: readonly string[], running: Build): News =>
    running.type === "Dev" || last.includes(running.id) ? { type: "Known" }
    : last.length === 0 ? { type: "First", id: running.id }
    : { type: "New", id: running.id }

  // The rules of an application's shell: its caches, its files and the route of a request to its worker.
  export type Rules = {
    readonly manifest: Manifest
    readonly cacheOf: (id: string) => string
    readonly CONTENT: string
    // The cache the box's build is last heard in: one name for every build, and no build's, so no sweep takes it.
    readonly HEARD: string
    readonly cache: (name: string) => Cache
    // The build caches a worker of `id` may delete, by the build each open page answered it runs (`null`: none): a build's
    // cache stays while a page runs it, and nothing goes while a page has not answered.
    readonly unused: (names: readonly string[], id: string, pages: readonly (string | null)[]) => string[]
    readonly byContent: (file: string) => ContentNamed | null
    // The content cache's files a worker of `id` may delete: those its manifest does not name, once every open page and
    // every worker installing or waiting runs `id`, since an older build's page may still ask for its own.
    readonly stale: (kept: readonly string[], content: Content, id: string, builds: readonly (string | null)[]) => string[]
    // A build's shell: its fixed files and its chunks, all kept at install.
    readonly files: (chunks: readonly string[]) => readonly string[]
    // Relative to the worker's scope; the scope itself is the page, which is index.html.
    readonly route: (url: string, scope: string, method: string) => Route
  }

  export const over = (m: Manifest): Rules => {
    const prefix = `${m.name}-shell-`
    const CONTENT = `${m.name}-content`
    const HEARD = `${m.name}-current`
    const cacheOf = (id: string): string => `${prefix}${id}`
    const cache = (name: string): Cache =>
      name.startsWith(prefix) ? { type: "Build", id: name.slice(prefix.length) }
      : name === CONTENT ? { type: "Content" }
      : name === HEARD ? { type: "Heard" }
      : { type: "Foreign" }
    const byContent = (file: string): ContentNamed | null => {
      const found = /^([a-z][a-z0-9_]*)-([0-9a-f]{64})(\.[a-z0-9]+)$/.exec(file)
      const [, name = "", digest = "", ext = ""] = found ?? []
      const plain = `${name}${ext}`
      const type = m.content[plain]
      return found !== null && type !== undefined ? { file, plain, digest, type } : null
    }
    const files = (chunks: readonly string[]): readonly string[] => [...m.files, ...chunks]
    return {
      manifest: m,
      cacheOf,
      CONTENT,
      HEARD,
      cache,
      unused: (names, id, pages) =>
        pages.includes(null) ? [] : names.filter(n => {
          const c = cache(n)
          return c.type === "Build" && c.id !== id && !pages.includes(c.id)
        }),
      byContent,
      stale: (kept, content, id, builds) => (builds.every(b => b === id) ? kept.filter(f => !Object.values(content).includes(f)) : []),
      files,
      route: (url, scope, method) => {
        if (method !== "GET" || !url.startsWith(scope)) return { type: "Pass" }
        const rel = url.slice(scope.length).replace(/[?#].*$/, "")
        const root = rel === "" ? "index.html" : rel
        if (m.pages.includes(root)) return { type: "Root", file: root }
        if (rel === CURRENT) return { type: "Current" }
        if (rel === TAKEOVER) return { type: "Takeover" }
        const built = /^b\/([^/]+)\/(.+)$/.exec(rel)
        if (built === null) return { type: "Pass" }
        const [, b = "", file = ""] = built
        const n = byContent(file)
        return n !== null ? { type: "Kept", kept: { type: "Content", named: n } }
          : m.files.includes(file) || chunk(file) || m.kept.includes(file) ? { type: "Kept", kept: { type: "Built", build: b, file } }
          : { type: "Pass" }
      },
    }
  }
}
export default shell
