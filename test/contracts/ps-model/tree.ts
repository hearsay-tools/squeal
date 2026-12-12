import { chmodSync, lstatSync, readdirSync, readFileSync, readlinkSync } from "node:fs";
import { join } from "node:path";
import type { Entry } from "../ps-source/tree.js";

/*
 * Row 032-20: `../ps-source/tree.ts`'s `readTree`, with two differences.
 * A file's leading byte-order mark is kept: a `TextDecoder` drops one, so a
 * manifest that starts with U+FEFF, which `JSON.parse` refuses, would reach
 * Rust as one that parses; such a file is written `hex` instead. And a
 * name may be any well-formed UTF-8 without control characters, not ASCII
 * only: the checkout cases name folders `é` two ways (review wave-3b B3).
 */

const BOM = Buffer.from([0xef, 0xbb, 0xbf]);
const utf8 = new TextDecoder("utf-8", { fatal: true });

/** `bytes` as UTF-8 text, or hex when they are none or start with a byte-order mark. */
function textOrHex(bytes: Buffer): { text: string } | { hex: string } {
  if (bytes.subarray(0, 3).equals(BOM)) return { hex: bytes.toString("hex") };
  try {
    return { text: utf8.decode(bytes) };
  } catch {
    return { hex: bytes.toString("hex") };
  }
}

/** Runs `read` with the owner's read and search bits set, then restores the mode. */
function withAccess<T>(path: string, mode: number, read: () => T): T {
  const unreadable = (mode & 0o400) === 0;
  if (unreadable) chmodSync(path, mode | 0o700);
  try {
    return read();
  } finally {
    if (unreadable) chmodSync(path, mode);
  }
}

/** Every entry under `root`, parents first, names in byte order. */
export function readTree(root: string, at = ""): Entry[] {
  const dir = join(root, at);
  const mode = lstatSync(dir).mode & 0o7777;
  const names = withAccess(dir, mode, () => readdirSync(dir, { encoding: "buffer" }));
  const entries: Entry[] = [];
  for (const bytes of names.sort(Buffer.compare)) {
    const name = utf8.decode(bytes);
    if ([...name].some((c) => c < " " || c === "\x7f"))
      throw new Error(`fixture name with a control character: ${JSON.stringify(name)}`);
    const rel = at === "" ? name : `${at}/${name}`;
    const path = join(root, rel);
    const stat = lstatSync(path);
    const own = stat.mode & 0o7777;
    const kept = (own & 0o400) === 0 ? { mode: own } : {};
    if (stat.isSymbolicLink()) {
      const t = textOrHex(readlinkSync(path, { encoding: "buffer" }));
      entries.push({ path: rel, type: "link", ...("text" in t ? { target: t.text } : t) });
    } else if (stat.isDirectory()) {
      entries.push({ path: rel, type: "dir", ...kept });
      entries.push(...withAccess(path, own, () => readTree(root, rel)));
    } else {
      const t = textOrHex(withAccess(path, own, () => readFileSync(path)));
      entries.push({ path: rel, type: "file", ...t, ...kept });
    }
  }
  return entries;
}
