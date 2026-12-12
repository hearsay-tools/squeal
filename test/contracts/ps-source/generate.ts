import { realpathSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { CHILD_VARIABLE } from "../../../src/core/daemon/escaped.js";
import { TICKS_PER_SECOND } from "../../../src/core/daemon/terminate.js";
import { DARWIN_CASES, darwinLine, PS_COMMAND } from "./darwin-cases.js";
import { PROC_CASES, procLine } from "./proc-cases.js";
import { stringify } from "./tree.js";

/*
 * Row 032-18 (spec 032 Wave 3): `ps-source.jsonl`, what TypeScript's
 * `PsSource` implementations give over fixed `/proc` trees and recorded
 * command outputs, which `rust/crates/squeal-ps` must reproduce. The first
 * line is the header; each further line is `{"kind","name","input","output"}`.
 * Numbers JSON has no text for are `{"$number":"NaN"}` (also `-0`,
 * `Infinity`, `-Infinity`). `ps-source.test.ts` regenerates the lines and
 * fails on any difference; after a deliberate change, rewrite the file with
 * `pnpm exec tsx test/contracts/ps-source/generate.ts --write`.
 */

export const PS_SOURCE_FILE = fileURLToPath(new URL("ps-source.jsonl", import.meta.url));

function header(): string {
  return stringify({
    contract: "squeal-ps-source",
    constants: { TICKS_PER_SECOND, CHILD_VARIABLE, PS_COMMAND },
  });
}

/** The lines of `ps-source.jsonl`, header first, each without its newline. */
export function generatePsSource(): string[] {
  const lines = [...PROC_CASES.map(procLine), ...DARWIN_CASES.map(darwinLine)];
  return [header(), ...lines.map(stringify)];
}

/** The file's text for `lines`. */
export function psSourceText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  const lines = generatePsSource();
  if (process.argv.includes("--write")) {
    writeFileSync(PS_SOURCE_FILE, psSourceText(lines));
    console.log(`wrote ${lines.length - 1} cases to test/contracts/ps-source/ps-source.jsonl`);
  } else {
    process.stdout.write(psSourceText(lines));
  }
}
