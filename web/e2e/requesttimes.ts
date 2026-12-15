/**
 * The box's own account of its requests, as the pages scene prints it. With `SUZATARY_E2E_TRACE_REQUESTS=1` the server
 * logs each request, read or signed, under `suzatary::requests` as `<method> <path> name=… at=… status=… <how> total=<n>ms
 * stages=[("<stage>", <n>), …]` (`Traced` in `app/server/src/serve/route.rs`). It never logs a body or a nonce.
 */

import { readFileSync } from "node:fs";

/** One logged request: its route, its total in ms and its stages in ms. */
interface Request {
  readonly route: string;
  readonly ms: number;
  readonly stages: ReadonlyMap<string, number>;
}

const STAMP = /^(\S+Z)\s/;
const LINE = /suzatary::requests: (?:GET|POST|PUT|DELETE) (\S+) .* total=(\d+)ms stages=\[(.*)\]\s*$/;
const STAGE = /\("([^"]+)", (\d+)\)/g;

/** A path segment that names one thing, not a kind of thing: it holds a digit or is a long hexadecimal name. */
const NAMES_ONE = /\d|^[0-9a-f]{8,}$/;

/** The request's path without its query, each segment that names one thing as `:`, so a route holds no id or hash. */
const routeOf = (target: string): string =>
  (target.split("?")[0] ?? "")
    .split("/")
    .map((segment) => (NAMES_ONE.test(segment) ? ":" : segment))
    .join("/");

/** The server colours its log's level and target when it is not told otherwise. */
const PLAIN = /\x1b\[[0-9;]*m/g;

const requestOf = (line: string): Request | null => {
  const found = LINE.exec(line.replace(PLAIN, ""));
  if (found === null) return null;
  const stages = new Map<string, number>();
  for (const [, stage, ms] of (found[3] ?? "").matchAll(STAGE)) stages.set(stage as string, Number(ms));
  return { route: routeOf(found[1] as string), ms: Number(found[2]), stages };
};

/** The log's size now, the point after which a page's requests are read. */
export const logSize = (log: string): number => readFileSync(log).length;

/**
 * One line per route of the requests logged in `log` after byte `from`, slowest total first, as
 * `<route> <n>x <total> ms, slowest <max> ms, stages <stage> <total> ms, …`; none when the log holds no request.
 */
export function requestLines(log: string, from: number): string[] {
  const sums = new Map<string, { count: number; ms: number; slowest: number; stages: Map<string, number> }>();
  for (const line of new TextDecoder().decode(readFileSync(log).subarray(from)).split("\n")) {
    const request = requestOf(line);
    if (request === null) continue;
    const sum = sums.get(request.route) ?? { count: 0, ms: 0, slowest: 0, stages: new Map<string, number>() };
    sum.count += 1;
    sum.ms += request.ms;
    sum.slowest = Math.max(sum.slowest, request.ms);
    for (const [stage, ms] of request.stages) sum.stages.set(stage, (sum.stages.get(stage) ?? 0) + ms);
    sums.set(request.route, sum);
  }
  return [...sums]
    .sort((a, b) => b[1].ms - a[1].ms)
    .map(([route, s]) => {
      const stages = [...s.stages].sort((a, b) => b[1] - a[1]).map(([stage, ms]) => `${stage} ${ms} ms`);
      return `${route} ${s.count}x ${s.ms} ms, slowest ${s.slowest} ms, stages ${stages.join(", ") || "none"}`;
    });
}

/**
 * Milliseconds between `since` and `until` (epoch ms) in which the box was answering a request, as the log has it: a
 * request is logged as it ends, so it ran from its stamp less its total to its stamp. Requests that overlap count once.
 * The box's own time only: it leaves out what the network and the browser add.
 */
export function boxBusyMs(log: string, from: number, since: number, until: number): number {
  const spans: [number, number][] = [];
  for (const line of new TextDecoder().decode(readFileSync(log).subarray(from)).split("\n")) {
    const plain = line.replace(PLAIN, "");
    const stamp = STAMP.exec(plain);
    const request = requestOf(plain);
    if (stamp === null || request === null) continue;
    const end = Date.parse(stamp[1] as string);
    spans.push([Math.max(since, end - request.ms), Math.min(until, end)]);
  }
  let busy = 0;
  let reached = since;
  for (const [a, b] of spans.sort((x, y) => x[0] - y[0])) {
    busy += Math.max(0, b - Math.max(a, reached));
    reached = Math.max(reached, b);
  }
  return busy;
}
