const encoder = new TextEncoder();

/** Over the UTF-8 print with no trailing newline: both the object's name and the hash of the file a third party downloads. */
export async function sha256Hex(literal: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", encoder.encode(literal));
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}
