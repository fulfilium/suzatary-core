// The core's thirty days as one line, coloured by its own value.

import type { CurveDrawn, CurveFork, CurveWindow, Sample as CurveSample } from "../wire/generated/pages"
import { el, svg } from "../view/dom"
import fulfillment from "./fulfillment"
import time from "../app/time"

export namespace curve {
  const DAY = 24 * 3600

  // The core's run through now (`suzatary_todo::thirty`), in seconds.
  export type Window = CurveWindow
  export type Sample = CurveSample
  export type Drawn = CurveDrawn

  // The drawing's own units: the frame is W wide and H tall, and stretches to its box.
  export const W = 1000
  export const H = 100

  export const x = (win: Window, w: number) => (t: number): number => ((t - win.from) / (win.to - win.from)) * w
  // A value to a height, 1 at the top.
  export const y = (v: number): number => (1 - v) * H

  // The knots joined by straight lines: the core's own reading between two.
  export const path = (win: Window, ps: readonly Sample[]): string =>
    ps.map((p, i) => `${i === 0 ? "M" : "L"} ${x(win, W)(p.t).toFixed(2)} ${y(p.v).toFixed(2)}`).join(" ")

  // The past runs up to now's value, so the two halves meet.
  export const halves = (d: Drawn): { readonly past: readonly Sample[]; readonly ahead: readonly Sample[] } => ({
    past: d.past.length === 0 ? [] : [...d.past, d.now],
    ahead: [d.now, ...d.after],
  })

  // A vertical gradient keyed to the value, so every point of the stroke is its own value's colour.
  export const STOPS = 20
  export const stops = (): readonly number[] => Array.from({ length: STOPS + 1 }, (_, i) => i / STOPS)

  const WEEK = 7 * DAY

  // A page draws several curves, and each names its own gradient.
  let drawings = 0

  const gradient = (id: string): SVGLinearGradientElement =>
    svg(
      "linearGradient",
      { id, gradientUnits: "userSpaceOnUse", x1: 0, y1: y(0), x2: 0, y2: y(1) },
      stops().map(v => svg("stop", { offset: v, "stop-color": fulfillment.colour(v) })),
    )

  const stroke = (win: Window, ps: readonly Sample[], cls: string, colour: string): SVGPathElement | null =>
    ps.length < 2 ? null : svg("path", { class: `curveline ${cls}`, d: path(win, ps), stroke: `url(#${colour})` })

  // The owner's day in the reader's locale, short ("Sep 13"): five of them share a phone's width.
  const dayOf = (t: number, zone: time.Zone): string =>
    new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", timeZone: "UTC" }).format(new Date(`${time.date(zone, t * 1000)}T12:00:00Z`))

  const pct = (f: number): string => `${(f * 100).toFixed(3)}%`

  const date = (at: number, said: string, cls: string): HTMLElement =>
    el("span", { class: `curvedate ${cls}`, style: `left:${pct(at)}` }, said)

  // Thirty days in one line inside a frame from 0 to 100%, the past faded, a line and a dot at now.
  export const line = (d: Drawn, zone: time.Zone): HTMLElement => framed(d, [], zone)

  // The same frame, lower, with the line of the todo done beside the line of the todo left alone.
  export const fork = (f: CurveFork, zone: time.Zone): HTMLElement => {
    const drawn = framed(f.left, f.done, zone)
    drawn.classList.add("fork")
    return drawn
  }

  const framed = (d: Drawn, done: readonly Sample[], zone: time.Zone): HTMLElement => {
    const colour = `curvecolour${drawings++}`
    const { window: w } = d
    const h = halves(d)
    const now = d.now
    const across = (t: number): number => (t - w.from) / (w.to - w.from)
    const plot = el(
      "div",
      { class: "curveplot", role: "img", "aria-label": d.label },
      el("span", { class: "curvehalf", "aria-hidden": "true" }),
      svg(
        "svg",
        { class: "curvesvg", viewBox: `0 0 ${W} ${H}`, preserveAspectRatio: "none", "aria-hidden": "true" },
        svg("defs", null, gradient(colour)),
        stroke(w, h.past, "past", colour),
        stroke(w, h.ahead, "ahead", colour),
        stroke(w, done, "done", colour),
      ),
      el("span", { class: "curvenow", style: `left:${pct(across(now.t))}` }),
      el("span", { class: "curvedot", style: `left:${pct(across(now.t))};top:${pct(1 - now.v)};background:${fulfillment.colour(now.v)}` }),
    )
    const axis = el(
      "div",
      { class: "curveaxis", "aria-hidden": "true" },
      [1, 0.5, 0].map(v => el("span", { class: "curvetick", style: `top:${pct(1 - v)}` }, String(v * 100))),
    )
    const dates = el(
      "div",
      { class: "curvedates" },
      date(0, dayOf(w.from, zone), "start"),
      date(across(w.now - WEEK), dayOf(w.now - WEEK, zone), "week"),
      date(across(w.now), "now", "now"),
      date(across(w.now + WEEK), dayOf(w.now + WEEK, zone), "week"),
      date(1, dayOf(w.to, zone), "end"),
    )
    return el("div", { class: "curve" }, axis, el("div", { class: "curvebody" }, plot, dates))
  }
}
export default curve
