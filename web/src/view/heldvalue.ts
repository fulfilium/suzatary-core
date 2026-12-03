// A held value's chip: the placeholder the core read (`span::spans`, over `suzatary_held::held_value`), which a tap reveals.

import { el } from "./dom"
import type { ProseRun } from "../wire/generated/pages"

export namespace heldvalue {
  export type Run = Extract<ProseRun, { type: "HeldNumber" | "HeldFile" }>

  // What a tap read back; `Gone` when the box no longer holds it or answered a replay.
  export type Opened = { type: "Shown"; value: string } | { type: "File"; name: string; media: string; bytes: string } | { type: "Gone" }

  export type Reveal = (handle: string) => Promise<Opened>

  // As the box's card names it: `SSN ending 3456`, a code, or `file w2.pdf, 48.2 KB`.
  const described = (r: Run): string =>
    r.type === "HeldFile" ? `file ${r.name}, ${r.size}` : r.digits === "" ? r.kind : `${r.kind} ending ${r.digits}`

  const dotted = (r: Run): string =>
    r.type === "HeldFile" ? `file ${r.name}, ${r.size}` : `${r.kind} ${r.digits === "" ? "••••••" : `••••${r.digits}`}`

  // The file as a link named as the box read it, its object URL revoked once used; saving is the owner's act, and the
  // portal, which handles no download, saves nothing.
  const fileLink = (name: string, media: string, bytes: string): HTMLElement => {
    const raw = atob(bytes)
    const data = new Uint8Array(raw.length)
    for (let i = 0; i < raw.length; i++) data[i] = raw.charCodeAt(i)
    const url = URL.createObjectURL(new Blob([data], { type: media }))
    const link = el(
      "a",
      { href: url, download: name, class: "heldfile", title: "The copy leaves the app: a wipe of this device does not delete it." },
      `Save ${name} to this device`,
    )
    link.addEventListener("click", () => {
      setTimeout(() => {
        URL.revokeObjectURL(url)
        link.replaceWith(document.createTextNode(`${name} (saved)`))
      }, 0)
    })
    return link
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
              label.replaceChildren(fileLink(opened.name, opened.media, opened.bytes))
              break
            case "Gone":
              label.textContent = `${dotted(r)} (no longer held; ${r.type === "HeldFile" ? "read the file" : "open the message"} again)`
              break
          }
          button.remove()
        },
        () => {
          button.disabled = false
        },
      )
    })
    box.appendChild(button)
    return box
  }
}
export default heldvalue
