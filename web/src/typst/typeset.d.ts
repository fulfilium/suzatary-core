/**
 * Prosopon's `typeset` glue, declared: a build output copied beside the bundle (`build-web.sh`), so
 * `import("./typeset.js")` resolves here for `tsc` while esbuild keeps the specifier external. The names are
 * the Rust ones, documented in Prosopon's `crates/typeset/src/lib.rs`; the module is its `typeset-full-wasm`,
 * built with `html` and `ide`. A call that fails throws the text of the compiler's refusal.
 */

/** Instantiate the module once per tab: from a response it streams, from bytes it does not. */
export default function init(init: { module_or_path: Response | BufferSource }): Promise<unknown>;

/** A world kept between compilations; `closed()`'s library has no `html` and no `plugin`. */
export class Typesetter {
  constructor();
  static closed(): Typesetter;
  /** Set the file at `path`, which starts with `/`; throws why a path names no file. */
  set_file(path: string, text: string): void;
  remove(path: string): boolean;
  /** `{html, diagnostics}` in JSON: `html` is `null` when an error stopped the compile. */
  compile_html(main: string): string;
  /** `[{from, to, tag}]` in JSON, UTF-16, sorted and disjoint: the syntax highlighting of `source`. */
  static highlight(source: string): string;
  /** `{from, items}` in JSON, or `null`. */
  complete(path: string, cursor: number, explicit: boolean): string;
  /** `{kind, text}` in JSON, or `null`. */
  hover(path: string, cursor: number): string;
  free(): void;
}
