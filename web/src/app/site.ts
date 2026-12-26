// This application's shell: the files of a build and the names of its caches (`shell.ts` holds the rules).

import shell from "./shell"

// The look's three faces, kept with the shell and asked for before the first text: the look draws with a fallback when a
// face is late. The italic (130 KB) is kept as the stylesheet first draws a text in it, which the browser fetches only then.
export const FACES: readonly string[] = ["CrimsonPro-200-900.woff2", "source-sans-3-latin-wght-normal.woff2", "source-serif-4-latin-opsz-normal.woff2"]
export const ITALIC = "source-serif-4-latin-opsz-italic.woff2"
export const FONTS: readonly string[] = [...FACES, ITALIC]
// The Typst kit and its views: data, fetched the first time a Typst view is drawn, with the packages they import.
export const TYPST: readonly string[] = ["kit.typ", "list.typ"]
export const PACKAGES = "packages.json"

export const manifest: shell.Manifest = {
  name: "suzatary",
  pages: ["index.html", "boot.js"],
  files: [
    "app.js",
    "prodrome.js",
    "prodrome_bg.wasm",
    "prodromework.js",
    // Loaded by a page of an old build after the box moved on.
    "views.js",
    "views_bg.wasm",
    "pagework.js",
    "tokens.css",
    "style.css",
    ...FACES.map(f => `fonts/${f}`),
  ],
  // Kept on first use rather than at install: most visits never draw a Typst view.
  kept: ["typeset.js", "typstwork.js", ...[...TYPST, PACKAGES].map(f => `typst/${f}`), `fonts/${ITALIC}`],
  content: { "typeset_bg.wasm": "application/wasm" },
  network: ["api/*"],
}

export const site = shell.over(manifest)
export default site
