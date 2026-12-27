const encoder = new TextEncoder();

export const hex = (bytes: ArrayBuffer | Uint8Array): string =>
  Array.from(new Uint8Array(bytes), (byte) => byte.toString(16).padStart(2, "0")).join("");

/** A text is hashed over its UTF-8 print with no trailing newline: both the object's name and the hash of the file a third party downloads. */
export const sha256Hex = async (of: string | BufferSource): Promise<string> =>
  hex(await crypto.subtle.digest("SHA-256", typeof of === "string" ? encoder.encode(of) : of));

/** A name nothing else was given, drawn at random. */
export const fresh = (): string => hex(crypto.getRandomValues(new Uint8Array(16)));
