// Throwaway probe: does Node's `mtimeMs`/`ctimeMs` (stored in file_hashes as REAL) equal
// sec*1000 + nsec/1e6 computed in f64 from the integer timespec, as a Rust port would compute it?
import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";
const root = process.argv[2];
let n = 0, same = 0, alt = 0; const bad = [];
for (const name of readdirSync(root, { recursive: true })) {
  const p = join(root, name); const s = statSync(p); const b = statSync(p, { bigint: true });
  for (const [ms, ns] of [[s.mtimeMs, b.mtimeNs], [s.ctimeMs, b.ctimeNs]]) {
    n++;
    const sec = Number(ns / 1_000_000_000n), nsec = Number(ns % 1_000_000_000n);
    const a = sec * 1000 + nsec / 1e6;          // Node's msFromTimeSpec form
    const c = Number(ns) / 1e6;                   // a tempting alternative
    if (a === ms) same++; else if (bad.length < 3) bad.push([name, ms, a]);
    if (c === ms) alt++;
  }
  if (n > 6000) break;
}
console.log(`timestamps=${n} equal to sec*1000+nsec/1e6: ${same}; equal to totalNs/1e6: ${alt}; mismatches sample=${JSON.stringify(bad)}`);
