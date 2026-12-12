import { chmodSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { type Entry, readTree as readSourceTree } from "../ps-source/tree.js";

/*
 * Row 032-20: `../ps-source/tree.ts`'s `readTree` with a file's leading
 * byte-order mark kept. Its `TextDecoder` drops one, so a manifest that
 * starts with U+FEFF, which `JSON.parse` refuses, would reach Rust as one
 * that parses; such a file is written `hex` instead.
 */

const BOM = Buffer.from([0xef, 0xbb, 0xbf]);

export function readTree(base: string): Entry[] {
  const entries = readSourceTree(base);
  // Entries that refuse their owner access are opened as `readTree` opens them, then restored.
  const closed = entries.flatMap((e) =>
    e.type !== "link" && e.mode !== undefined ? [{ path: e.path, mode: e.mode }] : [],
  );
  for (const e of closed) chmodSync(join(base, e.path), e.mode | 0o700);
  try {
    return entries.map((e) => {
      if (e.type !== "file" || e.text === undefined) return e;
      const bytes = readFileSync(join(base, e.path));
      if (!bytes.subarray(0, 3).equals(BOM)) return e;
      const { text: _text, ...rest } = e;
      return { ...rest, hex: bytes.toString("hex") };
    });
  } finally {
    for (const e of closed.reverse()) chmodSync(join(base, e.path), e.mode);
  }
}
