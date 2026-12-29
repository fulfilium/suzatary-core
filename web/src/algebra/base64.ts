// Bytes and the base64 string that spells them, as the box and the page hand files to each other.

export namespace base64 {
  export const bytes = (text: string): Uint8Array<ArrayBuffer> => {
    const raw = atob(text)
    const data = new Uint8Array(raw.length)
    for (let i = 0; i < raw.length; i++) data[i] = raw.charCodeAt(i)
    return data
  }

  export const text = (data: Uint8Array): string => btoa(Array.from(data, byte => String.fromCharCode(byte)).join(""))
}
export default base64
