import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { countsText, nothingText, withheldLines } from "../../../src/cli/ci-export.js";
import type { CiExportCounts } from "../../../src/core/ci/export.js";
import { readRecorded } from "../../../src/core/ci/inputs.js";
import { withheldLine } from "../../../src/core/ci/withheld.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import type { ContractLine } from "./line.js";

/*
 * Row 018-110 (spec 018 D8, D9): what `ci record` reads from a recording's
 * evidence directory when its part is withheld whole, the line it prints,
 * and the texts `ci export` gives for the files of such a part.
 */

/** One evidence line as the hooks write it (`evidence.cjs`), as text. */
const line = (value: Record<string, unknown>) => `${JSON.stringify(value)}\n`;
/** A whole-run withhold of row 018-110: cause `c` and test file `f`. */
const all = (c: string | undefined, f: string | null | undefined) =>
  line({ w: [], t: [""], ...(c === undefined ? {} : { c }), ...(f === undefined ? {} : { f }) });

const CONTROL = "n\nr\re\u001b[31m\u007f\u0085 .test.ts";

/** `withheld-record`: the evidence directory's files, by name, as text. */
export const RECORD_CASES: readonly { name: string; files: Record<string, string> }[] = [
  {
    name: "not-withheld",
    files: { "1-0-1.ndjson": line({ e: { "a.ts": null }, w: ["out.txt"], t: ["tmp"] }) },
  },
  // Before row 018-110 the line said neither why nor which file.
  { name: "legacy-line", files: { "1-0-1.ndjson": line({ w: [], t: [""] }) } },
  { name: "foreign-known-file", files: { "1-0-1.ndjson": all("foreign", "b.test.ts") } },
  { name: "foreign-unknown-file", files: { "1-0-1.ndjson": all("foreign", null) } },
  { name: "unhooked-known-file", files: { "1-0-1.ndjson": all("unhooked", "w.test.ts") } },
  {
    name: "two-causes",
    files: {
      "1-0-1.ndjson": all("foreign", "b.test.ts"),
      "2-1-1.ndjson": all("unhooked", "w.test.ts"),
    },
  },
  { name: "unknown-cause", files: { "1-0-1.ndjson": all("elsewhere", "b.test.ts") } },
  { name: "empty-file-name", files: { "1-0-1.ndjson": all("foreign", "") } },
  { name: "odd-name", files: { "1-0-1.ndjson": all("foreign", "ünï cöde.test.ts") } },
  { name: "control-name", files: { "1-0-1.ndjson": all("foreign", CONTROL) } },
  {
    name: "one-file-and-unknown",
    files: { "1-0-1.ndjson": all("foreign", "b.test.ts"), "2-0-1.ndjson": all("foreign", null) },
  },
  {
    name: "four-files-and-unknown",
    files: {
      "1-0-1.ndjson": `${all("foreign", "d.test.ts")}${all("foreign", "b.test.ts")}`,
      "2-0-1.ndjson": `${all("foreign", "c.test.ts")}${all("foreign", "a.test.ts")}`,
      "3-0-1.ndjson": `${all("foreign", "b.test.ts")}${all("foreign", null)}`,
    },
  },
  // `attribution.cjs`'s records lie beside the evidence, as `.json`; only `.ndjson` is evidence.
  {
    name: "attribution-records-beside",
    files: {
      "1-0-1.ndjson": line({ e: { "a.ts": null } }),
      "who-child-123.json": JSON.stringify({ file: "b.test.ts", start: "42" }),
      "who-thread-1-2.json": `${JSON.stringify({ w: [], t: [""], c: "foreign", f: "b.test.ts" })}\n`,
    },
  },
  // Lines that are no JSON object are skipped; a time `o` is read for the hooks' time only.
  {
    name: "noise-lines",
    files: {
      "1-0-1.ndjson": `not json\n[1]\n\n${line({ w: [], t: [""], c: "foreign", f: "b.test.ts", o: 12.5 })}`,
    },
  },
];

/** `ci record`'s reading of `files` as one evidence directory, and its line. */
export function recordLine({ name, files }: (typeof RECORD_CASES)[number]): ContractLine {
  const dir = mkdtempSync(join(tmpdir(), "squeal-contract-ci-")) as AbsolutePath;
  try {
    for (const [file, text] of Object.entries(files)) writeFileSync(join(dir, file), text);
    const { touched, withheld } = readRecorded(dir);
    const said = withheld === undefined ? null : `squeal ci record: ${withheldLine(withheld)}\n`;
    return {
      kind: "withheld-record",
      name,
      input: { files },
      output: { touched, withheld: withheld ?? null, line: said },
    };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const ZERO: CiExportCounts = {
  testFiles: 0,
  results: 0,
  failed: 0,
  unkeyed: 0,
  uncertified: 0,
  withheld: 0,
  ambiguous: 0,
  inspector: 0,
  unwatched: 0,
  absolute: 0,
  nodeTestLeftOut: 0,
  endpoints: 0,
};

const ref = (path: string, project = ""): TestFileRef => ({ project, path });
const refs = (n: number) => Array.from({ length: n }, (_, i) => ref(`t${i + 1}.test.ts`));

/** `withheld-export`: the export's counts and its withheld files, in its order. */
export const EXPORT_CASES: readonly {
  name: string;
  counts: Partial<CiExportCounts>;
  withheld: readonly TestFileRef[];
}[] = [
  {
    name: "one-of-two",
    counts: { testFiles: 1, results: 2, withheld: 1 },
    withheld: [ref("b.test.ts")],
  },
  { name: "all-withheld", counts: { withheld: 2 }, withheld: [ref("a.test.ts"), ref("b.test.ts")] },
  {
    name: "beside-other-reasons",
    counts: { testFiles: 2, results: 3, failed: 1, uncertified: 1, withheld: 3, ambiguous: 1 },
    withheld: refs(3),
  },
  { name: "four", counts: { withheld: 4 }, withheld: refs(4) },
  { name: "five", counts: { withheld: 5 }, withheld: refs(5) },
  {
    name: "projects-and-names",
    counts: { testFiles: 1, results: 1, withheld: 3 },
    withheld: [ref("a.test.ts", "web"), ref(CONTROL), ref("ünï cöde.test.ts", "api")],
  },
];

/** The export file `countsText` names. */
const FILE = "/job/results.json.gz";

/** `ci export`'s texts for one export (`ci-export.ts`): what `write` prints, unprefixed. */
export function exportLine({
  name,
  counts,
  withheld,
}: (typeof EXPORT_CASES)[number]): ContractLine {
  const all = { ...ZERO, ...counts };
  return {
    kind: "withheld-export",
    name,
    input: { counts: all, withheld, file: FILE },
    output: {
      fileLines: withheldLines(withheld),
      counts: countsText(all, FILE),
      nothing: nothingText(all),
    },
  };
}
