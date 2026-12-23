// Which of a file's scenes a run holds. A slice `k/n` keeps every n-th scene the file registers, counting from the
// k-th; several apply one after another, a lane's and then a shard's, so the cells of any such division hold every
// scene once, a scene added later too.

/** Asked once per registered scene, in order: whether this run holds it. */
export function dealer(slices: string): () => boolean {
  const levels = slices
    .split(" ")
    .filter((s) => s !== "")
    .map((slice) => {
      const [, k = 0, n = 0] = /^([1-9]\d*)\/([1-9]\d*)$/.exec(slice)?.map(Number) ?? [];
      if (k < 1 || k > n) throw new Error(`SUZATARY_E2E_SLICE: a slice is k/n with 1 <= k <= n, not '${slice}'`);
      return { k, n, seen: 0 };
    });
  // `every` stops at the first level that drops a scene, so a later level counts only what the one before kept.
  return () => levels.every((level) => level.seen++ % level.n === level.k - 1);
}
