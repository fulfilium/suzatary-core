// The Inbox as the core's worker keeps it: the one store of this device, which the box and every page of this tab
// exchange letters with (Prosopon's docs/threads.md).

import { type Core, type InboxThread, inboxLeft, tapsOf } from "./core"
import device from "../prosopon/device"
import inboxmoves from "./inboxmoves"
import inboxstore from "./inboxstore"
import type { LeftObject, OwnTap } from "../wire/generated/core"
import type { Held } from "../wire/generated/pages"
import type { Given } from "../wire/generated/prosopon"
import sources from "../prosopon/sources"
import thread from "../prosopon/thread"
import http from "../wire/http"

export namespace inboxthread {
  export const LETTERS = "/api/stores/inbox/letters"

  // What the page says to the worker: the port that its thread speaks through, and the box met.
  export type Asked = { readonly inbox: MessagePort; readonly signs: inboxstore.Signs } | { readonly inbox: inboxstore.Met }
  export type T = {
    readonly serve: (asked: Asked) => void
    readonly opening: () => Promise<inboxstore.Opening>
    // The store, once it is open.
    readonly held: Promise<InboxThread>
    // For a page: it fails in the box's words while the box refuses a new device.
    readonly drawn: () => Promise<InboxThread>
    // This device's taps that the box has not answered; none before the store is open.
    readonly taps: () => readonly OwnTap[]
    // Resolves once the open store holds what the pages kept before the call; at once while it is not open yet.
    readonly caughtUp: () => Promise<void>
    // Those that are late on their way to it, or that it refused.
    readonly unsent: () => readonly Held[]
    // What this device keeps for it and cannot read; nothing before the store is open.
    readonly left: () => LeftObject[]
    // The box's stream named the Inbox, or opened and may have missed naming it.
    readonly heard: () => void
  }

  // The box's words that the Inbox moved, counted, and who waits for the next.
  type Words = { readonly said: () => number; readonly next: (then: () => void) => () => void }

  // What the box last said to a letter: that it knows this device, or that a tap waits until it does.
  type Door = "Knows" | "AwaitsTrust"
  // How soon a tap that waits for trust goes again. The box says no word when it trusts a device.
  const TRUST_MS = 15_000
  // How long an exchange of letters may take, its answer included. The first answer holds the whole Inbox.
  const EXCHANGE_MS = 60_000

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
      const response = await http.answered(LETTERS, actor === null ? { type: "Reads" } : { type: "Posts", body }, AbortSignal.any([signal, AbortSignal.timeout(EXCHANGE_MS)]))
      if (response.ok) {
        const door = response.status === 202 ? "AwaitsTrust" : "Knows"
        answered = { body, at, door }
        says(door)
      }
      return response
    })
  }

  // A new device opens with what the box tells, however long that takes.
  const told = async (refused: (words: string) => void): Promise<string> => {
    for (;;) {
      const response = await http.answered(LETTERS, { type: "Reads" }, AbortSignal.timeout(EXCHANGE_MS)).catch(() => null)
      if (response?.ok === true) return response.text()
      if (response !== null) refused(await response.text())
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
    let opened: (opening: inboxstore.Opening) => void = () => {}
    let holds: (program: InboxThread) => void = () => {}
    let taps: () => readonly OwnTap[] = () => []
    let caughtUp = (): Promise<void> => Promise.resolve()
    let left: () => LeftObject[] = () => []
    let door: Door = "Knows"
    const opening = new Promise<inboxstore.Opening>(ok => (opened = ok))
    const held = new Promise<InboxThread>(ok => (holds = ok))
    let refused = ""
    let refuse: () => void = () => {}
    const refusal = new Promise<void>(ok => (refuse = ok))
    let meets: (met: inboxstore.Met) => void = () => {}
    const met = new Promise<inboxstore.Met>(ok => (meets = ok))
    const open = async (signs: inboxstore.Signs): Promise<thread.Kept<readonly Given[]>> => {
      const before = await device.open(inboxstore.KEPT, thread.restart)
      const kept = (await inboxmoves.log(core, before, say)) ? await device.open(inboxstore.KEPT, thread.restart) : before
      const { root, actor } = await met
      // New words are asked again.
      const hears = (now: string): void => {
        if (now === refused) return
        refused = now
        refuse()
        moved()
      }
      const by = { root, store: core.inbox_kept(JSON.stringify(kept.held)) ?? (await told(hears)) }
      let unread: LeftObject[] | undefined
      left = () => (unread ??= inboxLeft(core, JSON.stringify(kept.held)))
      const program = new core.InboxThread(inboxstore.flags(actor, signs, by, kept.held))
      const moves = inboxstore.who(actor, signs).type === "Reads" ? inboxmoves.NONE : await inboxmoves.answers(program, kept, vouch, say)
      void moves.over.then(() => opened(by))
      holds(program)
      if (refused !== "") moved()
      taps = () => tapsOf(program)
      caughtUp = kept.caughtUp
      const device_ = inboxstore.own(kept, signs)
      const says = (now: Door): void => {
        if (now === "AwaitsTrust") opened(by)
        if (now === door) return
        door = now
        moved()
      }
      const box = inboxstore.listening(letters(actor, words, says, moves.level))
      const lapse = lapsing(program, kept)
      return { program: watched(program, () => (moves.moved(), lapse(), moved())), holds: holder => (holder === "Device" ? device_ : box) }
    }
    return {
      serve: asked => ("signs" in asked ? thread.serve(open(asked.signs), asked.inbox) : meets(asked.inbox)),
      opening: () => opening,
      held,
      // The open store wins: of two settled, a race takes the first.
      drawn: () => Promise.race([held, refusal.then(() => Promise.reject(new Error(refused)))]),
      taps: () => taps(),
      caughtUp: () => caughtUp(),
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
