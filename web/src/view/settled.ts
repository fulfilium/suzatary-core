// The host of `components::Settle`: a pie on screen whose share changes settles to the new one over `--motion-settle`,
// asking a frame only while it moves. A pie drawn for the first time, or while the views module is not here, rests.

import loaded from "../pages/loaded"
import type { Settle, SettleEvent, SettleQuestion } from "../wire/generated/components"
import type { PieKind, PieMotion } from "../wire/generated/pages"
import pie from "./pie"

export namespace settled {
  type Machine = InstanceType<typeof import("../pages/views.js").Settling>
  type Moving = { readonly machine: Machine; frame: number }
  type Held = { readonly kind: PieKind; share: number; moving: Moving | null }

  const held = new WeakMap<SVGSVGElement, Held>()

  export const watch = (el: SVGSVGElement, share: number, kind: PieKind): void => void held.set(el, { kind, share, moving: null })

  // The token is a time in the stylesheet, `0s` with reduced motion.
  const over = (): number => {
    const t = getComputedStyle(document.documentElement).getPropertyValue("--motion-settle").trim()
    return t.endsWith("ms") ? parseFloat(t) : parseFloat(t) * 1000
  }

  const send = (m: Machine, e: SettleEvent): Settle | undefined => {
    const next = m.step(JSON.stringify(e))
    return next === undefined ? undefined : JSON.parse(next)
  }

  const shown = (m: Machine, at: number): number => JSON.parse(m.ask(JSON.stringify({ type: "Shown", at } satisfies SettleQuestion)))

  // At rest at `share`, as a pie that was drawn there.
  const rested = (glue: NonNullable<ReturnType<typeof loaded.peek>>, share: number): Machine => {
    const m = new glue.Settling()
    send(m, { type: "Rest", to: share })
    return m
  }

  const end = (el: SVGSVGElement, h: Held, machine: Machine): void => {
    if (h.moving !== null) cancelAnimationFrame(h.moving.frame)
    h.moving = null
    machine.free()
    pie.set(el, h.share)
  }

  const run = (el: SVGSVGElement, h: Held, machine: Machine): void => {
    const tick = (t: number): void => {
      const at = Math.round(t)
      const arrived = send(machine, { type: "Frame", at })
      if (arrived !== undefined) return end(el, h, machine)
      pie.set(el, shown(machine, at))
      h.moving = { machine, frame: requestAnimationFrame(tick) }
    }
    h.moving = { machine, frame: requestAnimationFrame(tick) }
  }

  // Whether the node is a pie of this kind that the host watches; else the page draws it again.
  export const retarget = (el: Node, share: number, kind: PieKind, motion: PieMotion, said: string): boolean => {
    const h = el instanceof SVGSVGElement ? held.get(el) : undefined
    if (!(el instanceof SVGSVGElement) || h === undefined || h.kind.type !== kind.type) return false
    if (h.share === share) return true
    el.setAttribute("aria-label", said)
    const from = h.share
    h.share = share
    const glue = loaded.peek()
    if (glue === null || motion.type === "Follows") return (pie.set(el, share), true)
    const was = h.moving
    const machine = was?.machine ?? rested(glue, from)
    const next = send(machine, { type: "Set", to: share, at: Math.round(performance.now()), over: over() })
    if (next === undefined ? was === null : next.type === "Resting") end(el, h, machine)
    else if (was === null) run(el, h, machine)
    return true
  }

  export const release = (el: Node): void => {
    const h = el instanceof SVGSVGElement ? held.get(el) : undefined
    if (h?.moving != null && el instanceof SVGSVGElement) end(el, h, h.moving.machine)
  }
}
export default settled
