// Memory readings of one Linux process from /proc, with its anonymous memory
// split by where it came from. No dependencies beyond Node.
//
// The split reads the mapping's address and name only (checked by
// classify-check.mjs on the sandbox's Node, see README):
//   v8          anonymous, below 0x400000000000: V8 places its pages (old,
//               new, large-object space) at random hints it masks into that
//               range, every isolate of the process; and anonymous executable
//               mappings anywhere (V8's code range)
//   wasm        anonymous, above it, followed by over 1 GiB of inaccessible
//               reservation: a WebAssembly memory (V8 reserves GiBs of guard
//               pages behind it; web-tree-sitter's)
//   glibcMain   [heap]: glibc's main malloc arena (brk), the main thread's malloc
//   glibcArena  other anonymous mappings above it whose start is aligned to
//               64 MiB: a per-thread glibc malloc arena heap (worker threads,
//               libuv's pool, SQLite there); adjacent heaps merge into one mapping
//   nativeMmap  other anonymous mappings above it: malloc chunks large enough
//               to get their own mmap (large Node Buffers among them), thread
//               stacks, other native mmaps
//   file        file-backed mappings: the node binary, shared libraries
//   other       the rest ([stack], [vdso], anon_inode:..., shared memory)
import { readFileSync } from "node:fs";

const KIB = 1024;
const V8_TOP = 0x400000000000n;
const ARENA_ALIGN = 64n * 1024n * 1024n;
const WASM_RESERVED = 1024n * 1024n * 1024n;
export const CLASSES = ["v8", "wasm", "glibcMain", "glibcArena", "nativeMmap", "file", "other"];

/**
 * The class of one mapping, from its start address, permissions, name and
 * `reserved`: its size plus the inaccessible (`---p`) anonymous mappings right after it.
 */
export function classify(start, perms, name, reserved = 0n) {
  if (name === "[heap]") return "glibcMain";
  const anon = name === "" || name.startsWith("[anon");
  if (!anon) return name.startsWith("/") ? "file" : "other";
  if (start < V8_TOP || perms.includes("x")) return "v8";
  if (reserved >= WASM_RESERVED && perms.startsWith("rw")) return "wasm";
  return start % ARENA_ALIGN === 0n ? "glibcArena" : "nativeMmap";
}

/** Every mapping of `/proc/<pid>/smaps`, sizes in bytes; [] when the process is gone. */
export function smaps(pid) {
  let text;
  try {
    text = readFileSync(`/proc/${pid}/smaps`, "utf8");
  } catch {
    return [];
  }
  const maps = [];
  let cur = null;
  for (const line of text.split("\n")) {
    const head = /^([0-9a-f]+)-([0-9a-f]+) (\S+) \S+ \S+ \S+\s*(.*)$/.exec(line);
    if (head) {
      const start = BigInt(`0x${head[1]}`);
      const end = BigInt(`0x${head[2]}`);
      const name = head[4].trim();
      cur = {
        start: head[1],
        startN: start,
        endN: end,
        size: Number(end - start),
        perms: head[3],
        name,
        cls: null,
        rss: 0,
        pss: 0,
        anon: 0,
        swap: 0,
      };
      maps.push(cur);
      continue;
    }
    const f = /^(Rss|Pss|Anonymous|Swap):\s+(\d+) kB/.exec(line);
    if (f && cur) cur[{ Rss: "rss", Pss: "pss", Anonymous: "anon", Swap: "swap" }[f[1]]] = Number(f[2]) * KIB;
  }
  for (const [i, m] of maps.entries()) {
    let reserved = m.endN - m.startN;
    for (let j = i + 1; j < maps.length; j++) {
      const n = maps[j];
      if (n.startN !== maps[j - 1].endN || n.perms !== "---p" || n.name !== "") break;
      reserved += n.endN - n.startN;
    }
    m.cls = classify(m.startN, m.perms, m.name, reserved);
  }
  for (const m of maps) {
    delete m.startN;
    delete m.endN;
  }
  return maps;
}

/** `Key: N kB` lines of a /proc file as bytes, `Threads:` and other bare numbers as numbers. */
function kv(path, keys) {
  const out = {};
  let text = "";
  try {
    text = readFileSync(path, "utf8");
  } catch {
    return null;
  }
  for (const key of keys) {
    const m = new RegExp(`^${key}:\\s+(\\d+)( kB)?`, "m").exec(text);
    out[key] = m ? Number(m[1]) * (m[2] ? KIB : 1) : null;
  }
  return out;
}

/**
 * One reading of `pid`: `/proc/<pid>/smaps_rollup` and `status` totals, the
 * smaps split by class (rss, pss, anon per class), and the anonymous mappings
 * over `bigBytes` by size. Null when the process is gone.
 */
export function reading(pid, { bigBytes = 1024 * KIB, top = 40 } = {}) {
  const rollup = kv(`/proc/${pid}/smaps_rollup`, [
    "Rss",
    "Pss",
    "Pss_Anon",
    "Pss_File",
    "Pss_Shmem",
    "Anonymous",
    "Swap",
  ]);
  const status = kv(`/proc/${pid}/status`, [
    "VmRSS",
    "VmHWM",
    "RssAnon",
    "RssFile",
    "RssShmem",
    "VmSwap",
    "Threads",
  ]);
  if (!rollup || !status) return null;
  const maps = smaps(pid);
  const byClass = Object.fromEntries(CLASSES.map((c) => [c, { rss: 0, pss: 0, anon: 0, maps: 0 }]));
  for (const m of maps) {
    const c = byClass[m.cls];
    c.rss += m.rss;
    c.pss += m.pss;
    c.anon += m.anon;
    c.maps += 1;
  }
  const big = maps
    .filter((m) => m.anon > bigBytes || (m.name === "[heap]" && m.anon > 0))
    .sort((a, b) => b.anon - a.anon)
    .slice(0, top)
    .map(({ start, size, perms, name, cls, rss, anon }) => ({ start, size, perms, name, cls, rss, anon }));
  return { pid, at: Date.now(), rollup, status, byClass, big };
}

/** PSS and RSS only, cheap enough for a series (smaps_rollup). */
export function quick(pid) {
  const r = kv(`/proc/${pid}/smaps_rollup`, ["Rss", "Pss", "Anonymous"]);
  return r ? { pss: r.Pss, rss: r.Rss, anon: r.Anonymous } : null;
}

export const mib = (bytes) => (bytes === null || bytes === undefined ? null : bytes / (KIB * KIB));
