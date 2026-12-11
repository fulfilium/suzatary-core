/** Prosopon's `typeset` glue (its `typeset-full-wasm`), copied beside the bundle by `build-web.sh`. A failed call throws the compiler's text. */

export default function init(init: { module_or_path: Response | BufferSource }): Promise<unknown>;

export class Typesetter {
  constructor();
  /** Its library has no `html` and no `plugin`. */
  static closed(): Typesetter;
  set_file(path: string, text: string): void;
  /** `{html, diagnostics}` in JSON: `html` is `null` when an error stopped the compile. */
  compile_html(main: string): string;
  /** `[{from, to, tag}]` in JSON, UTF-16, sorted and disjoint. */
  static highlight(source: string): string;
  /** `{from, items}` in JSON, or `null`. */
  complete(path: string, cursor: number, explicit: boolean): string;
  /** `{kind, text}` in JSON, or `null`. */
  hover(path: string, cursor: number): string;
}
