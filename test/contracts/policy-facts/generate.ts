import { mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { policyFacts } from "../status-states/facts.js";
import { CASES, type FactsCase } from "./cases.js";
import { rootFiles, writeRootFiles } from "./root-files.js";

/*
 * Row 032-15 (spec 032 Wave 2c): `facts.jsonl`, one line per case,
 * `{"kind":"facts","name","input":{"files","refs"},"output"}`: the files at
 * the case's root (`root-files.ts`) and the test files asked about, and what
 * `policyFacts` (`../status-states/facts.ts`, the real functions) gives.
 * `squeal-states`' `tests/policy_facts.rs` must give the same through
 * `PolicyView`. `policy-facts.test.ts` fails when the file drifts:
 * `pnpm exec tsx test/contracts/policy-facts/generate.ts --write`.
 */

export const FACTS_FILE = fileURLToPath(new URL("facts.jsonl", import.meta.url));

export function generateFactsContract(): string {
  return `${CASES.map(caseLine).join("\n")}\n`;
}

function caseLine(entry: FactsCase): string {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "squeal-policy-facts-")));
  try {
    const text =
      entry.configText ?? (entry.config === undefined ? undefined : JSON.stringify(entry.config));
    if (text !== undefined) writeFileSync(join(root, "squeal.config.json"), text);
    writeRootFiles(root, entry.files ?? {});
    const input = { files: rootFiles(root), refs: entry.refs };
    const output = policyFacts(root, entry.refs);
    const line = JSON.stringify({ kind: "facts", name: entry.name, input, output });
    if (line.includes(root)) throw new Error(`a scratch path is left in ${entry.name}`);
    return line;
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const text = generateFactsContract();
  if (process.argv.includes("--write")) writeFileSync(FACTS_FILE, text);
  else process.stdout.write(text);
}
