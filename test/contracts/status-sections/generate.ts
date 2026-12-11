import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import type { CaseGroup, GoldenCase } from "./case.js";
import { importsGroup } from "./imports-cases.js";
import { lintGroup } from "./lint-cases.js";
import { sectionsGroup } from "./sections-cases.js";

/*
 * Row 032-14 (spec 032, Wave 2b): the golden files of the snapshot's
 * store sections that are neither the states' (row 032-13) nor presence
 * (row 032-12), each generated from the real TypeScript functions.
 * `sections.test.ts` regenerates them and fails on any difference; after a
 * deliberate change rewrite them with
 * `pnpm exec tsx test/contracts/status-sections/generate.ts --write`
 * (`--only <group>` writes one group).
 */

export const GROUPS: readonly CaseGroup[] = [sectionsGroup, importsGroup, lintGroup];

export const fileOf = (group: string): string =>
  fileURLToPath(new URL(`${group}.jsonl`, import.meta.url));

/** The header line of a group's file. */
function header(group: CaseGroup): string {
  return JSON.stringify({ contract: "status-sections", group: group.group, kinds: group.kinds });
}

/** A group's file text: its header, then one line per case. */
export async function groupText(group: CaseGroup): Promise<string> {
  const cases: readonly GoldenCase[] = await group.cases();
  const seen = new Set<string>();
  for (const c of cases) {
    if (!group.kinds.includes(c.kind)) throw new Error(`${group.group}: unlisted kind ${c.kind}`);
    const id = `${c.kind}/${c.name}`;
    if (seen.has(id)) throw new Error(`${group.group}: two cases named ${id}`);
    seen.add(id);
  }
  const lines = [
    header(group),
    ...cases.map((c) =>
      JSON.stringify({ kind: c.kind, name: c.name, input: c.input, output: c.output }),
    ),
  ];
  return `${lines.join("\n")}\n`;
}

export function storedText(group: CaseGroup): string {
  return readFileSync(fileOf(group.group), "utf8");
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const only = process.argv.indexOf("--only");
  const wanted = only === -1 ? null : process.argv[only + 1];
  for (const group of GROUPS) {
    if (wanted !== null && group.group !== wanted) continue;
    const text = await groupText(group);
    if (process.argv.includes("--write")) writeFileSync(fileOf(group.group), text);
    else process.stdout.write(text);
  }
}
