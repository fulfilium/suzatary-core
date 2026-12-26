// What a test names an object by, made with node's own hash, so that a name the app computes is checked against another program's.

import { createHash } from "node:crypto"

import signer from "../src/stores/signer"
import type { StoredObject } from "../src/wire/generated/wire"
import { hex } from "../src/prodrome/hash"

export const sha256 = (text: string): string => createHash("sha256").update(text, "utf8").digest("hex")

/** An object, named by its own print. */
export const named = (literal: string): StoredObject => ({ hash: sha256(literal), literal })

/** A key as a device makes one: its private half never leaves WebCrypto. */
export const device = async (): Promise<signer.Key> => {
  const pair = (await crypto.subtle.generateKey({ name: "Ed25519" }, false, ["sign", "verify"])) as CryptoKeyPair
  return { public: hex(await crypto.subtle.exportKey("raw", pair.publicKey)), key: pair.privateKey }
}
