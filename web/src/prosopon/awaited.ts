// The content a host holds for the blocks of its programs, by key. A block asks for its key and is told when the host has
// the content, now or once a join brings it: a block placed before its content exists shows its plain text until then.

export namespace awaited {
  export type Copy = readonly [key: string, content: string]
  export type T = {
    // The content this host holds for `key`, now or once a join keeps it; it settles only if there is some.
    readonly held: (key: string) => Promise<string | null>
    // Told once the host keeps these copies.
    readonly join: (copies: readonly Copy[]) => void
  }

  // `read` is the host's own store. It waits for a join before it reads, so a join that lands while the read is on its way
  // is heard too; whichever answers first wins.
  export const over = (read: (key: string) => Promise<string | null>): T => {
    const waiting = new Map<string, ((content: string) => void)[]>()
    return {
      held: key =>
        new Promise<string>(answer => {
          waiting.set(key, [...(waiting.get(key) ?? []), answer])
          void read(key).then(
            content => {
              if (content === null) return
              const rest = (waiting.get(key) ?? []).filter(f => f !== answer)
              if (rest.length === 0) waiting.delete(key)
              else waiting.set(key, rest)
              answer(content)
            },
            () => {},
          )
        }),
      join: copies => {
        for (const [key, content] of copies) {
          const answers = waiting.get(key)
          if (answers === undefined) continue
          waiting.delete(key)
          answers.forEach(answer => answer(content))
        }
      },
    }
  }

  // A host whose content lives in its memory alone.
  export const kept = (): T => {
    const held = new Map<string, string>()
    const told = over(key => Promise.resolve(held.get(key) ?? null))
    return { held: told.held, join: copies => (copies.forEach(([key, content]) => held.set(key, content)), told.join(copies)) }
  }
}
export default awaited
