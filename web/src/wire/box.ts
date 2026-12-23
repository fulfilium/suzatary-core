// How this application speaks to its box over `http.ts`: the headers an act carries, what a status means, and the
// signature of a request. Told to `http.speak` once, before a context's first request.

import type http from "./http"
import kv from "../app/kv"

const hex = (bytes: ArrayBuffer): string => Array.from(new Uint8Array(bytes), b => b.toString(16).padStart(2, "0")).join("")

const sha256 = async (body: http.Body): Promise<string> => hex(await crypto.subtle.digest("SHA-256", typeof body === "string" ? new TextEncoder().encode(body) : body))
const nonce = (): string => hex(crypto.getRandomValues(new Uint8Array(16)).buffer)

// A custom header forces a CORS preflight the box never answers, so only a page the box served can act (`gate::check_csrf`).
export const ACT_HEADER = "X-Suzatary-Act"

// The write contract this build keeps: a page reloads when the box's `gate::CLIENT_MIN` passes this number.
export const CLIENT_HEADER = "X-Suzatary-Client"
export const CLIENT = 35

// `serve::holding`: the writes a read asks about, and those of them its answer's state holds.
export const WROTE_HEADER = "X-Suzatary-Wrote"
export const HOLDS_HEADER = "X-Suzatary-Holds"

// A box that has moved past this build's contract: it performed nothing, and the page offers the new build (`newbuild`).
export const OUTDATED = 426
// The box's answer to a request a revoked key signed (`refusal::Status::Wipe`).
export const GONE = 410
export const NOT_SENT = "Not sent: this version of the app is older than the box's. Reload to the new version, then send it again."

// A request's name, `suzatary_signatures::signatures::request_name`: what it asks, when, a nonce, with which body, and who asks.
// The box never records the nonce, so a body cannot be guessed back from a record.
export const requestName = async (method: string, target: string, at: string, nonce: string, body: http.Body, key: string): Promise<string> =>
  sha256(`suzatary request\n${method} ${target}\n${at}\n${nonce}\n${await sha256(body)}\n${key}`)

export const dialect: http.Dialect = {
  act: { [ACT_HEADER]: "1", [CLIENT_HEADER]: String(CLIENT) },
  wrote: WROTE_HEADER,
  holds: HOLDS_HEADER,
  meaning: status => (status === GONE ? "Revoked" : status === OUTDATED ? "Outdated" : "Ordinary"),
  outdated: NOT_SENT,
  // Stamped now, so the box answers a resend of this very request from its record, and two asks made apart are two.
  signature: async (by, r) => {
    const at = new Date().toISOString()
    const drawn = nonce()
    const name = await requestName(r.method, r.path, at, drawn, r.body, by.key)
    return {
      headers: { "X-Suzatary-At": at, "X-Suzatary-Nonce": drawn, "X-Suzatary-Key": by.key, "X-Suzatary-Signature": await by.sign(name) },
      name,
      at,
    }
  },
  own: resource => resource.includes("/api/"),
  tracing: () => kv.local.get("suzatary.debug.requests") === "1",
}
