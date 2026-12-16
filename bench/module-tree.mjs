// Generator, editor, notice checks and wait replay must use the same tree.
export const GROUP = 25;
export function parentOf(i) {
  const local = i % GROUP;
  return local === 0 ? null : i - local + Math.floor((local - 1) / 2);
}

/** Module i and every module that imports it, directly or not. */
export function reach(i, files) {
  const out = new Set([i]);
  const end = Math.min(i - (i % GROUP) + GROUP, files);
  for (let j = i + 1; j < end; j++) if (out.has(parentOf(j))) out.add(j);
  return out;
}
