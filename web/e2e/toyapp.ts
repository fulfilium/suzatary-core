/**
 * A second application on the framework, of one page: its own manifest, its own effects and handlers, and a program
 * written by hand in place of a wasm class. It imports the framework's files alone (`test/framework.test.ts` holds that
 * to the painter and the host); the page draws "hello 0", asks a timer and a move of the address, and draws "hello 1"
 * when the timer answers.
 */

import host from "../src/prosopon/host";
import plain from "../src/prosopon/plain";
import type drain from "../src/prosopon/drain";
import painter from "../src/prosopon/painter";
import type run from "../src/prosopon/run";
import shell from "../src/app/shell";
import { OP, TAGS, type Handle } from "../src/wire/generated/viewtree";

// The toy's own effects, and what each does while its page is not on screen.
type Say = { readonly type: "After"; readonly ms: number; readonly ask: Handle } | { readonly type: "Go"; readonly href: string };
type Heard = { readonly type: "Context" } | { readonly type: "Answered"; readonly ask: Handle; readonly answer: { readonly type: "Done"; readonly body: Uint8Array } };

const VERDICTS: drain.Table<Say["type"]> = {
  After: { hidden: "Performs", leaving: "Drops", owing: "Nothing" },
  Go: { hidden: "Drops", leaving: "Drops", owing: "Nothing" },
};

const manifest: shell.Manifest = { name: "toy", pages: ["index.html"], files: ["toy.js"], kept: [], content: {}, network: ["api/*"] };

const utf8 = new TextEncoder();
const text = (id: number, parent: number, words: string): number[] => {
  const bytes = utf8.encode(words);
  return [OP.Text, id, parent, 0, bytes.length, ...bytes];
};

// "hello <n>" in a paragraph, kept by the program as its model.
class Hello implements run.Module {
  private n = 0;
  private pending: readonly Say[] = [{ type: "After", ms: 5, ask: 0 }, { type: "Go", href: "#/elsewhere" }];
  first = (): Uint8Array => new Uint8Array([OP.Element, 1, 0, 0, TAGS.indexOf("p"), ...text(2, 1, "hello 0")]);
  input = (): Uint8Array => new Uint8Array();
  asked = (): string => "Tick";
  let_go = (): Uint8Array => new Uint8Array();
  wrote = (): undefined => undefined;
  look = (): undefined => undefined;
  show = (): undefined => undefined;
  hide = (): void => {};
  news = (): string => '{"type":"None"}';
  next_new = (): undefined => undefined;
  reply = (): Uint8Array => {
    this.n += 1;
    const bytes = utf8.encode(`hello ${this.n}`);
    return new Uint8Array([OP.Retext, 2, bytes.length, ...bytes]);
  };
  event = (): undefined => undefined;
  effects = (): string => {
    const now = this.pending;
    this.pending = [];
    return JSON.stringify(now);
  };
  subs = (): string => "[]";
  free = (): void => {};
}

export type Report = { readonly drawn: string; readonly later: string; readonly moves: readonly string[]; readonly caches: readonly string[]; readonly route: string };

export const toy = async (shown: host.Shown): Promise<Report> => {
  const root = document.createElement("div");
  document.body.appendChild(root);
  const moves: string[] = [];
  const site = shell.over(manifest);
  host.mount<Heard, Say, never, never, null>(
    {
      page: "toy",
      flags: () => "{}",
      make: () => new Hello(),
      parts: { draw: () => document.createTextNode(""), gone: () => {}, refresh: () => false },
      door: painter.PLAIN,
      layer: null,
      box: () => root,
      around: null,
      standing: { shown: () => shown, hear: () => () => {} },
      verdicts: VERDICTS,
      handlers: {
        After: (e, at) => at.later(e.ms, () => at.send({ type: "Answered", ask: e.ask, answer: { type: "Done", body: utf8.encode("null") } })),
        Go: e => void moves.push(e.href),
      },
      keeps: () => false,
      listen: () => () => {},
      surroundings: { input: () => ({ type: "Context" }), hear: [] },
      hid: () => {},
      showed: () => {},
      painted: () => {},
      news: plain.news,
    },
    root,
  );
  const drawn = root.textContent ?? "";
  await new Promise(done => setTimeout(done, 60));
  return { drawn, later: root.textContent ?? "", moves, caches: [site.cacheOf("b1"), site.CONTENT, site.HEARD], route: JSON.stringify(site.route("https://toy.test/b/b1/toy.js", "https://toy.test/", "GET")) };
};
export default toy;
