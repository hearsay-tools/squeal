// Throwaway probe: stat().mtimeMs against sec * 1000 + nsec / 1e6 in doubles, over a directory.
import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";
const dir = process.argv[2] ?? ".";
let files = 0, mismatches = 0;
for (const name of readdirSync(dir)) {
  const path = join(dir, name);
  const big = statSync(path, { bigint: true });
  const ms = Number(big.mtimeNs / 1_000_000_000n) * 1000 + Number(big.mtimeNs % 1_000_000_000n) / 1e6;
  files++;
  if (ms !== statSync(path).mtimeMs) mismatches++;
}
console.log(`files ${files} mismatches ${mismatches} (node ${process.version})`);
