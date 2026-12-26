// A held value's chip: the placeholder the core read (`span::spans`, over `suzatary_held::held_value`), which a tap reveals.

import { el } from "./dom"
import base64 from "../algebra/base64"
import portal from "../app/portal"
import type { ProseRun } from "../wire/generated/pages"

export namespace heldvalue {
  export type Run = Extract<ProseRun, { type: "HeldNumber" | "HeldFile" }>

  // What a tap read back; `Gone` when the box no longer holds it or answered a replay, `Refused` with
  // the words of the box.
  export type Opened =
    | { type: "Shown"; value: string }
    | { type: "File"; name: string; media: string; bytes: string }
    | { type: "Gone" }
    | { type: "Refused"; why: string }

  export type Reveal = (handle: string) => Promise<Opened>

  // As the box's card names it: `SSN ending 3456`, a code, or `file w2.pdf, 48.2 KB`.
  const described = (r: Run): string =>
    r.type === "HeldFile" ? `file ${r.name}, ${r.size}` : r.digits === "" ? r.kind : `${r.kind} ending ${r.digits}`

  const dotted = (r: Run): string =>
    r.type === "HeldFile" ? `file ${r.name}, ${r.size}` : `${r.kind} ${r.digits === "" ? "••••••" : `••••${r.digits}`}`

  const WIPED = "The copy leaves the app: a wipe of this device does not delete it."

  // "Saved." is written for the app's word alone.
  const SAID: Record<portal.Answer, string> = { saved: "Saved.", dismissed: "", failed: "Not saved. Tap to try again." }

  // The file's way out of the page, which is the owner's act. The line under the button is always there, so an answer
  // moves nothing.
  const saving = (file: portal.Download, saver: portal.Saver): HTMLElement => {
    const status = el("span", { class: "heldstatus", role: "status" })
    const button = el("button", { type: "button", class: "heldshow", title: WIPED }, `Save ${file.name} to this device`)
    switch (saver.type) {
      case "Outdated":
        status.textContent = `Update the app to save ${file.name}.`
        return el("span", { class: "heldsave" }, status)
      case "Browser":
        button.addEventListener("click", () => {
          const url = URL.createObjectURL(new Blob([base64.bytes(file.base64)], { type: file.media }))
          el("a", { href: url, download: file.name }).click()
          setTimeout(() => URL.revokeObjectURL(url), 0)
          status.textContent = "Handed to your browser."
        })
        break
      case "App":
        button.addEventListener("click", () => {
          button.disabled = true
          status.textContent = "Saving…"
          const show = (answer: portal.Answer): void => {
            button.disabled = false
            status.textContent = SAID[answer]
          }
          // The call itself throws when the app cannot take the bytes.
          saver.save(file).then(show, () => show("failed"))
        })
        break
    }
    return el("span", { class: "heldsave" }, button, status)
  }

  const lastDigits = (value: string): string => {
    const digits = value.replace(/[^0-9]/g, "")
    return digits.length >= 9 ? digits.slice(-4) : ""
  }

  // Dots and the last digits, or the file's name, replaced in place on a tap and kept nowhere but this node.
  export const chip = (r: Run, reveal: Reveal): HTMLElement => {
    const label = el("span", { class: "heldlabel" }, dotted(r))
    const box = el("span", { class: "heldvalue", title: r.reach.type === "Withheld" ? `${described(r)}, withheld` : described(r) }, label)
    if (r.reach.type === "Withheld") return box
    const handle = r.reach.handle
    const button = el("button", { type: "button", class: "heldshow" }, r.type === "HeldFile" ? "Open" : "Show")
    button.addEventListener("click", () => {
      button.disabled = true
      reveal(handle).then(
        (opened) => {
          switch (opened.type) {
            case "Shown":
              label.textContent =
                r.type === "HeldNumber" && lastDigits(opened.value) === r.digits ? opened.value : `${dotted(r)} (changed since it was read; read it again)`
              break
            case "File":
              box.classList.add("filed")
              label.replaceChildren(saving({ name: opened.name, media: opened.media, base64: opened.bytes }, portal.saver()))
              break
            case "Gone":
              label.textContent = `${dotted(r)} (no longer held; ${r.type === "HeldFile" ? "read the file" : "open the message"} again)`
              break
            case "Refused":
              box.classList.add("filed")
              label.textContent = `${dotted(r)} (${opened.why})`
              break
          }
          button.remove()
        },
        () => {
          label.textContent = `${dotted(r)} (not opened; tap to try again)`
          button.disabled = false
        },
      )
    })
    box.appendChild(button)
    return box
  }
}
export default heldvalue
