import {
  chmodSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";

/*
 * Row 032-18: a fixture tree as data, so the Rust test rebuilds the very
 * tree TypeScript read. Each entry is a directory, a file (its bytes as
 * `text` when they are UTF-8, else `hex`) or a symbolic link (its target,
 * `hex` when not UTF-8). `mode` is kept only where it refuses the owner a
 * read (`0` for another user's `environ` or `fd`); Rust applies it last.
 */

export type Entry =
  | { readonly path: string; readonly type: "dir"; readonly mode?: number }
  | {
      readonly path: string;
      readonly type: "file";
      readonly text?: string;
      readonly hex?: string;
      readonly mode?: number;
    }
  | {
      readonly path: string;
      readonly type: "link";
      readonly target?: string;
      readonly hex?: string;
    };

const utf8 = new TextDecoder("utf-8", { fatal: true });

function textOrHex(bytes: Buffer): { text: string } | { hex: string } {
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
  for (const name of names.sort(Buffer.compare)) {
    const rel = at === "" ? name.toString("latin1") : `${at}/${name.toString("latin1")}`;
    if (!/^[\x20-\x7e]+$/.test(rel)) throw new Error(`fixture path not ASCII: ${rel}`);
    const path = join(root, rel);
    const stat = lstatSync(path);
    const own = stat.mode & 0o7777;
    const kept = (own & 0o400) === 0 ? { mode: own } : {};
    if (stat.isSymbolicLink()) {
      const target = readlinkSync(path, { encoding: "buffer" });
      const t = textOrHex(target);
      entries.push({ path: rel, type: "link", ...("text" in t ? { target: t.text } : t) });
    } else if (stat.isDirectory()) {
      entries.push({ path: rel, type: "dir", ...kept });
      entries.push(...withAccess(path, own, () => readTree(root, rel)));
    } else {
      const bytes = withAccess(path, own, () => readFileSync(path));
      entries.push({ path: rel, type: "file", ...textOrHex(bytes), ...kept });
    }
  }
  return entries;
}

/** Writes `entries` under `root`, as the Rust test does: modes last, deepest first. */
export function writeEntries(root: string, entries: readonly Entry[]): void {
  for (const e of entries) {
    const path = join(root, e.path);
    if (e.type === "dir") mkdirSync(path, { recursive: true });
    else if (e.type === "file")
      writeFileSync(path, e.hex === undefined ? (e.text ?? "") : Buffer.from(e.hex, "hex"));
    else symlinkSync(e.hex === undefined ? (e.target ?? "") : Buffer.from(e.hex, "hex"), path);
  }
  for (const e of [...entries].reverse())
    if (e.type !== "link" && e.mode !== undefined) chmodSync(join(root, e.path), e.mode);
}

/** Gives the owner every bit back under `root`, so it can be removed. */
export function removeTree(root: string): void {
  const open = (dir: string): void => {
    chmodSync(dir, 0o700);
    for (const name of readdirSync(dir)) {
      const path = join(dir, name);
      const stat = lstatSync(path);
      if (stat.isDirectory()) open(path);
      else if (!stat.isSymbolicLink()) chmodSync(path, 0o600);
    }
  };
  try {
    open(root);
  } catch {
    // Already gone.
  }
  rmSync(root, { recursive: true, force: true });
}

/** `JSON.stringify` with the numbers JSON has no text for tagged: `{"$number":"NaN"}`, `-0`, ±`Infinity`. */
export function stringify(value: unknown): string {
  return JSON.stringify(value, (_key, v: unknown) =>
    typeof v === "number" && (!Number.isFinite(v) || Object.is(v, -0))
      ? { $number: Object.is(v, -0) ? "-0" : String(v) }
      : v,
  );
}
