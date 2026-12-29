// The Inbox as the core's worker keeps it: the one store of this device, which the box and every page of this tab
// exchange letters with (Prosopon's docs/threads.md).

import { type Core, type InboxThread, inboxLeft, tapsOf } from "./core"
import base64 from "../algebra/base64"
import signer from "./signer"
import device from "../prosopon/device"
import inboxmoves from "./inboxmoves"
import type { LeftObject, OwnTap } from "../wire/generated/core"
import type { Held } from "../wire/generated/pages"
import type { Given } from "../wire/generated/prosopon"
import line from "../prosopon/line"
import seed from "../prosopon/seed"
import sources from "../prosopon/sources"
import thread from "../prosopon/thread"
import http from "../wire/http"

export namespace inboxthread {
  export const LETTERS = "/api/stores/inbox/letters"

  // What this device signs with. A browser that keeps no key only reads.
  export type Signs = { readonly type: "Signs"; readonly key: signer.Key } | { readonly type: "Reads" }
  // What a store of the Inbox does with it (`suzatary_taps::opening`).
  type Who = { readonly type: "Writes"; readonly actor: string; readonly key: string } | { readonly type: "Reads" }
  // What the box said of itself and of the person: the key it signs with, and whom a write of theirs names, null where
  // it takes none from them.
  export type Met = { readonly root: string; readonly actor: string | null }
  // What the page says to the worker: the port that its thread speaks through, and the box met.
  export type Asked = { readonly inbox: MessagePort; readonly signs: Signs } | { readonly inbox: Met }
  // What a page opens its own part of the Inbox with, beside what the device keeps.
  export type Opening = { readonly root: string; readonly store: string }

  export type T = {
    readonly serve: (asked: Asked) => void
    readonly opening: () => Promise<Opening>
    // The store, once it is open.
    readonly held: Promise<InboxThread>
    // This device's taps that the box has not answered; none before the store is open.
    readonly taps: () => readonly OwnTap[]
    // Those that are late on their way to it, or that it refused.
    readonly unsent: () => readonly Held[]
    // What this device keeps for it and cannot read; nothing before the store is open.
    readonly left: () => LeftObject[]
    // The box's stream named the Inbox, or opened and may have missed naming it.
    readonly heard: () => void
  }

  // The name of the store on this device.
  export const KEPT = "inbox"
  // The database that the library keeps it in.
  export const DB = `kept ${KEPT}`

  // The line to this device of a program that opened with what it holds: the line tells it only what comes after that.
  export const own = (kept: device.T, signs: Signs): sources.Holds<readonly Given[]> => {
    const sign: device.Signer["sign"] =
      signs.type === "Signs"
        ? async ({ says, before, after }) => base64.text(new TextEncoder().encode(before + (await signer.signed(signs.key, says)) + after))
        : () => Promise.reject(new Error("this browser keeps no key, so it signs nothing"))
    const { keep, replace, hear, held } = kept
    const told: device.T["held"] = held.type === "Barred" ? held : { ...held, things: [] }
    return line.signed({ keep, replace, hear, held: told }, { type: "Signer", key: signs.type === "Signs" ? signs.key.public : "", sign })
  }

  const who = (actor: string | null, signs: Signs): Who =>
    actor === null || signs.type === "Reads" ? { type: "Reads" } : { type: "Writes", actor, key: signs.key.public }

  export const flags = (actor: string | null, signs: Signs, { root, store }: Opening, held: device.T["held"]): string =>
    JSON.stringify({ run: seed.drawn(), who: who(actor, signs), root, store: JSON.parse(store), device: held })

  // The box's words that the Inbox moved, counted, and who waits for the next.
  type Words = { readonly said: () => number; readonly next: (then: () => void) => () => void }

  // What the box last said to a letter: that it knows this device, or that a tap waits until it does.
  type Door = "Knows" | "AwaitsTrust"
  // How soon a tap that waits for trust goes again. The box says no word when it trusts a device.
  const TRUST_MS = 15_000

  // A letter that the box has answered goes again only after a word later than its sending: a word that came while it
  // was on its way may tell of what its answer does not hold.
  // `level` is called where the box has told all it has.
  const letters = (actor: string | null, words: Words, says: (door: Door) => void, level: () => void): sources.Holds<readonly Given[]> => {
    let answered: { readonly body: string; readonly at: number; readonly door: Door } | null = null
    const word = (door: Door, signal: AbortSignal): Promise<void> =>
      new Promise(go => {
        const end = (): void => (unhear(), clearTimeout(timer))
        const comes = (): void => (end(), go())
        const unhear = words.next(comes)
        const timer = door === "Knows" ? undefined : self.setTimeout(comes, TRUST_MS)
        signal.addEventListener("abort", end)
      })
    return sources.over(async (body, signal) => {
      if (body === answered?.body && words.said() === answered.at) {
        level()
        await word(answered.door, signal)
      }
      answered = null
      const at = words.said()
      const response = await http.answered(LETTERS, actor === null ? { type: "Reads" } : { type: "Posts", body }, signal)
      if (response.ok) {
        const door = response.status === 202 ? "AwaitsTrust" : "Knows"
        answered = { body, at, door }
        says(door)
      }
      return response
    })
  }

  // A new device opens with what the box tells, however long that takes.
  const told = async (): Promise<string> => {
    for (;;) {
      const response = await http.answered(LETTERS, { type: "Reads" }, AbortSignal.timeout(60_000)).catch(() => null)
      if (response?.ok === true) return response.text()
      await new Promise<void>(go => void sources.online(0, () => go()))
    }
  }

  // The thread's program, saying `moved` after each word that changed what a reading of the Inbox reads.
  const watched = (program: InboxThread, moved: () => void): thread.Threaded => {
    let read = program.version()
    const after = <A>(said: A): A => {
      if (program.version() !== read) {
        read = program.version()
        moved()
      }
      return said
    }
    return {
      input: json => after(program.input(json)),
      reply: (json, bytes) => after(program.reply(json, bytes)),
      asked: handle => program.asked(handle),
      subs: () => program.subs(),
      effects: () => program.effects(),
    }
  }

  // Sends out what a page held for Undo and left, once its time is over: called after each word that changed what is
  // held.
  const lapsing = (program: InboxThread, kept: device.T): (() => void) => {
    let timer = 0
    const lapse = (): void => {
      clearTimeout(timer)
      const now = Date.now()
      const replaces: readonly device.Replace[] = JSON.parse(program.lapsed(now))
      void kept.replace(replaces)
      const next = program.next_lapse(now)
      if (next !== undefined) timer = self.setTimeout(lapse, next)
    }
    lapse()
    return lapse
  }

  const unsent = ({ name, standing }: OwnTap, door: Door): Held[] => {
    switch (standing.type) {
      case "Kept":
      case "Taken":
        return []
      case "Sending":
        return [{ store: { type: "Inbox" }, name, standing: { type: door === "Knows" ? "Sending" : "AwaitingTrust" } }]
      case "Refused":
        return [{ store: { type: "Inbox" }, name, standing }]
    }
  }

  // What an Inbox tells: that it `moved`, and what the person is to know of an answer kept by an older build, which `vouch`
  // speaks for where it trusts another device.
  export type Tells = { readonly moved: () => void; readonly say: (why: string) => void; readonly vouch: inboxmoves.Vouch }

  export const of = (core: Core, { moved, say, vouch }: Tells): T => {
    const hearers = new Set<() => void>()
    let said = 0
    const words: Words = { said: () => said, next: then => (hearers.add(then), () => void hearers.delete(then)) }
    let opened: (opening: Opening) => void = () => {}
    let holds: (program: InboxThread) => void = () => {}
    let taps: () => readonly OwnTap[] = () => []
    let left: () => LeftObject[] = () => []
    let door: Door = "Knows"
    const opening = new Promise<Opening>(ok => (opened = ok))
    const held = new Promise<InboxThread>(ok => (holds = ok))
    let meets: (met: Met) => void = () => {}
    const met = new Promise<Met>(ok => (meets = ok))
    const open = async (signs: Signs): Promise<thread.Kept<readonly Given[]>> => {
      const before = await device.open(KEPT, thread.restart)
      const kept = (await inboxmoves.log(core, before, say)) ? await device.open(KEPT, thread.restart) : before
      const { root, actor } = await met
      const by = { root, store: core.inbox_kept(JSON.stringify(kept.held)) ?? (await told()) }
      let unread: LeftObject[] | undefined
      left = () => (unread ??= inboxLeft(core, JSON.stringify(kept.held)))
      const program = new core.InboxThread(flags(actor, signs, by, kept.held))
      const moves = who(actor, signs).type === "Reads" ? inboxmoves.NONE : await inboxmoves.answers(program, kept, vouch, say)
      void moves.over.then(() => opened(by))
      holds(program)
      taps = () => tapsOf(program)
      const device_ = own(kept, signs)
      const says = (now: Door): void => {
        if (now === "AwaitsTrust") opened(by)
        if (now === door) return
        door = now
        moved()
      }
      const box = letters(actor, words, says, moves.level)
      const lapse = lapsing(program, kept)
      return { program: watched(program, () => (moves.moved(), lapse(), moved())), holds: holder => (holder === "Device" ? device_ : box) }
    }
    return {
      serve: asked => ("signs" in asked ? thread.serve(open(asked.signs), asked.inbox) : meets(asked.inbox)),
      opening: () => opening,
      held,
      taps: () => taps(),
      left: () => left(),
      unsent: () => taps().flatMap(tap => unsent(tap, door)),
      heard: () => {
        said += 1
        for (const then of [...hearers]) then()
      },
    }
  }
}
export default inboxthread
