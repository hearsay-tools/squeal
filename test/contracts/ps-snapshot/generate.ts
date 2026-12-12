import { realpathSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { stringify } from "../ps-model/host.js";
import { withoutHostProc } from "../ps-model/host-proc.js";
import { CODEX_CASES } from "./cases-codex.js";
import { COMMAND_CASES } from "./cases-command.js";
import { EDGE_CASES } from "./cases-edges.js";
import { FLAG_CASES } from "./cases-flags.js";
import { PLACES_CASES } from "./cases-places.js";
import { PROCESS_CASES } from "./cases-processes.js";
import { SNAPSHOT_CASES } from "./cases-snapshot.js";
import { WINDOW_CASES } from "./cases-window.js";
import { type SnapshotCase, snapshotLine } from "./host.js";

/*
 * Row 032-23 (spec 032 Wave 3c): `ps-snapshot.jsonl`, what TypeScript's
 * `psCommand` (`src/cli/ps.ts`) prints and exits with over fixture hosts,
 * which the Rust `squeal ps` must reproduce byte for byte. Line 1 is the
 * header; each further line is `{"name","input","output"}` (README.md).
 * `ps-snapshot.test.ts` regenerates the lines and fails on any difference;
 * after a deliberate change rewrite the file with
 * `pnpm exec tsx test/contracts/ps-snapshot/generate.ts --write`.
 */

export const PS_SNAPSHOT_FILE = fileURLToPath(new URL("ps-snapshot.jsonl", import.meta.url));

export const CASES: readonly SnapshotCase[] = [
  ...COMMAND_CASES,
  ...SNAPSHOT_CASES,
  ...WINDOW_CASES,
  ...FLAG_CASES,
  ...PROCESS_CASES,
  ...EDGE_CASES,
  ...CODEX_CASES,
  ...PLACES_CASES,
];

/** The lines of `ps-snapshot.jsonl`, header first, each without its newline. */
export async function generatePsSnapshot(): Promise<string[]> {
  const names = new Set<string>();
  for (const c of CASES) {
    if (names.has(c.name)) throw new Error(`two cases named ${c.name}`);
    names.add(c.name);
  }
  // Fixtures only: a read of the host's `/proc` fails generation (`../ps-model/host-proc.ts`).
  const lines = await withoutHostProc(async () => {
    const out: object[] = [];
    for (const c of CASES) out.push(await snapshotLine(c));
    return out;
  });
  return [stringify({ contract: "squeal-ps-snapshot" }), ...lines.map((l) => JSON.stringify(l))];
}

export function psSnapshotText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  const lines = await generatePsSnapshot();
  if (process.argv.includes("--write")) {
    writeFileSync(PS_SNAPSHOT_FILE, psSnapshotText(lines));
    console.log(`wrote ${lines.length - 1} cases to test/contracts/ps-snapshot/ps-snapshot.jsonl`);
  } else {
    process.stdout.write(psSnapshotText(lines));
  }
}
