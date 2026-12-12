import { realpathSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { stringify } from "../ci/line.js";
import { PATH_BOUNDS_CASES } from "./cases.js";

/*
 * Spec 032 D13 for row 018-111: `path-bounds.jsonl`, what TypeScript puts
 * on one command line for a list of paths. The first line is the header;
 * each further line is `{"kind","name","input","output"}`.
 * `path-bounds.test.ts` regenerates the lines and fails on any difference;
 * after a deliberate change, rewrite the file with
 * `pnpm exec tsx test/contracts/path-bounds/generate.ts --write`.
 */

export const PATH_BOUNDS_FILE = fileURLToPath(new URL("path-bounds.jsonl", import.meta.url));

/** The lines of `path-bounds.jsonl`, header first, each without its newline. */
export function generatePathBounds(): string[] {
  const header = stringify({ contract: "squeal-path-bounds", rows: ["018-111"] });
  return [header, ...PATH_BOUNDS_CASES.map(stringify)];
}

/** The file's text for `lines`. */
export function pathBoundsText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  const lines = generatePathBounds();
  if (process.argv.includes("--write")) {
    writeFileSync(PATH_BOUNDS_FILE, pathBoundsText(lines));
    console.log(`wrote ${lines.length - 1} cases to test/contracts/path-bounds/path-bounds.jsonl`);
  } else {
    process.stdout.write(pathBoundsText(lines));
  }
}
