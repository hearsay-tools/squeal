import { realpathSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { endChildLine } from "./end-child-cases.js";
import { GIT_NAMES_CASES, gitNamesLine } from "./git-names-cases.js";
import { type ContractLine, stringify } from "./line.js";
import { EXPORT_CASES, exportLine, RECORD_CASES, recordLine } from "./withheld-cases.js";

/*
 * Spec 032 D13 for rows 018-108, 018-109 and 018-110: `ci.jsonl`, what
 * TypeScript's `ci` code gives over fixed inputs that the CLI parity
 * harness cannot build (an evidence directory, a repository with names no
 * UTF-8 reads, a child that fails to start). The first line is the header;
 * each further line is `{"kind","name","input","output"}`. `ci.test.ts`
 * regenerates the lines and fails on any difference; after a deliberate
 * change, rewrite the file with
 * `pnpm exec tsx test/contracts/ci/generate.ts --write`.
 */

export const CI_FILE = fileURLToPath(new URL("ci.jsonl", import.meta.url));

function header(): string {
  return stringify({ contract: "squeal-ci", rows: ["018-108", "018-109", "018-110"] });
}

/** The lines of `ci.jsonl`, header first, each without its newline. */
export async function generateCi(): Promise<string[]> {
  const lines: ContractLine[] = [
    ...RECORD_CASES.map(recordLine),
    ...EXPORT_CASES.map(exportLine),
    ...(process.platform === "linux" ? await Promise.all(GIT_NAMES_CASES.map(gitNamesLine)) : []),
    await endChildLine(),
  ];
  return [header(), ...lines.map(stringify)];
}

/** The file's text for `lines`. */
export function ciText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  const lines = await generateCi();
  if (process.argv.includes("--write")) {
    writeFileSync(CI_FILE, ciText(lines));
    console.log(`wrote ${lines.length - 1} cases to test/contracts/ci/ci.jsonl`);
  } else {
    process.stdout.write(ciText(lines));
  }
}
