import { realpathSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { checkoutLines } from "./checkouts-cases.js";
import { containerLines } from "./containers-cases.js";
import { dataLines } from "./data-cases.js";
import { heldLines } from "./held-cases.js";
import { hostLine, stringify } from "./host.js";
import { HOST_CASES } from "./host-cases.js";
import { EDGE_CASES } from "./host-edges.js";
import { withoutHostProc } from "./host-proc.js";
import { lockLines } from "./locks-cases.js";
import { SETTINGS_CASES, settingsLine } from "./settings-cases.js";

/*
 * Row 032-20 (spec 032 Wave 3b): `ps-model.jsonl`, what TypeScript's `ps`
 * model stages (`src/core/ps/` measure, processes, host, reads, discover,
 * store-processes, work) give over fixture hosts and data, which
 * `rust/crates/squeal-ps` must reproduce (`tests/model.rs`). Line 1 is the
 * header; each further line is `{"kind","name","input","output"}`. Maps are
 * `{"$map":[[key,value],...]}`, sets `{"$set":[...]}`, numbers JSON has no
 * text for `{"$number":"NaN"}`. `ps-model.test.ts` regenerates the lines and
 * fails on any difference; after a deliberate change rewrite the file with
 * `pnpm exec tsx test/contracts/ps-model/generate.ts --write`.
 */

export const PS_MODEL_FILE = fileURLToPath(new URL("ps-model.jsonl", import.meta.url));

/** The lines of `ps-model.jsonl`, header first, each without its newline. */
export async function generatePsModel(): Promise<string[]> {
  // Fixtures only: a read of the host's `/proc` fails generation (`host-proc.ts`).
  const lines = await withoutHostProc(async () => [
    ...dataLines(),
    ...SETTINGS_CASES.map(settingsLine),
    ...HOST_CASES.map(hostLine),
    ...EDGE_CASES.map(hostLine),
    ...heldLines(),
    ...lockLines(),
    ...(await containerLines()),
    ...checkoutLines(),
  ]);
  return [stringify({ contract: "squeal-ps-model" }), ...lines.map((l) => JSON.stringify(l))];
}

export function psModelText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  const lines = await generatePsModel();
  if (process.argv.includes("--write")) {
    writeFileSync(PS_MODEL_FILE, psModelText(lines));
    console.log(`wrote ${lines.length - 1} cases to test/contracts/ps-model/ps-model.jsonl`);
  } else {
    process.stdout.write(psModelText(lines));
  }
}
