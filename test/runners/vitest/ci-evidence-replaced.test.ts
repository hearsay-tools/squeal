import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { NamedPart } from "../../../src/core/ci/export-check.js";
import { readRecorded } from "../../../src/core/ci/inputs.js";
import { PART_FORMAT, type Part } from "../../../src/core/ci/parts.js";
import { FileReuse, type Holder } from "../../../src/core/ci/reuse.js";
import type { AtCommit } from "../../../src/core/ci/reuse-endpoints.js";
import { blob, EVIDENCE, part, REF } from "../../code/gate/parts-kit.js";
import { fill, run, temp } from "./ci-evidence-kit.js";

/*
 * Row 018-107, review 0.1.803 B1 (spec 018 D9, D31, D33): a path another
 * file took between the hook's `lstat` and its open was read with content
 * the evidence never hashed. The read cancels the path as a write does,
 * whether or not an earlier read hashed it, so neither that hash nor the
 * command's end hashes certify it.
 *
 * The replacement is made at a known moment: a preload loaded before the
 * hooks wraps `fs.openSync`, which the hooks capture as their own, and
 * renames the replacement over the path at the hook's own open (its flags)
 * once armed. The script then puts the first file back with functions the
 * hooks never wrapped, so no hooked write marks the path.
 */

const DATA = "data/x.txt";
const OLD = "x\n";

const SHIM = `const fs = require("node:fs");
const { openSync, renameSync } = fs;
const flags = fs.constants.O_RDONLY | fs.constants.O_NOFOLLOW | fs.constants.O_NONBLOCK;
fs.openSync = function (path, how, ...rest) {
  if (globalThis.__arm && how === flags && String(path).endsWith("data/x.txt")) {
    globalThis.__arm = false;
    renameSync("data/x.txt", "data/x.orig");
    renameSync("data/y.txt", "data/x.txt");
  }
  return openSync.call(this, path, how, ...rest);
};
globalThis.__restore = () => {
  renameSync("data/x.txt", "data/y.txt");
  renameSync("data/x.orig", "data/x.txt");
};
`;

const SCRIPT = `import { readFileSync } from "node:fs";
if (process.argv[2] === "twice") readFileSync("data/x.txt", "utf8");
globalThis.__arm = true;
const read = readFileSync("data/x.txt", "utf8");
globalThis.__restore();
console.log(JSON.stringify({ armed: globalThis.__arm, read }));
`;

/** The script recorded, reading the path once or twice: its output and what it recorded. */
function recorded(reads: "once" | "twice") {
  const root = join(temp(), "root");
  fill(root, {
    "shim.cjs": SHIM,
    "script.mjs": SCRIPT,
    [DATA]: OLD,
    "data/y.txt": "y\n",
  });
  const evidence = temp();
  const out = run(root, { evidence }, ["--require", "./shim.cjs", "script.mjs", reads]);
  return { out: JSON.parse(out.trim()) as { armed: boolean }, recorded: readRecorded(evidence) };
}

const COMMIT = "c0ffee";
const TREE: AtCommit = (path) => (path.endsWith("/") ? null : (EVIDENCE[path] ?? null));
const { [DATA]: _data, ...CLOSURE_READ } = EVIDENCE;

/** `FileReuse`'s verdict on `DATA` for a part of this recording, at the commit's content. */
async function exported(rec: ReturnType<typeof readRecorded>) {
  const base = part();
  const p: Part = {
    ...base,
    format: PART_FORMAT,
    header: { ...base.header, commit: COMMIT },
    evidence: { ...CLOSURE_READ, ...rec.evidence },
    stable: {},
    touched: rec.touched,
  };
  const named: NamedPart[] = [{ file: "part-0.json", part: p }];
  const reuse = new FileReuse(named, { atCommit: async (c) => (c === COMMIT ? TREE : null) });
  const owner = reuse.owner(REF);
  if (owner === null || "reason" in owner) throw new Error(JSON.stringify(owner));
  const inputs = ["src/a.ts", "test/a.test.ts", DATA];
  return reuse.evidence(owner as Holder, inputs, (path) => TREE(path));
}

describe("a path replaced between the hook's stat and open (review 0.1.803 B1)", () => {
  it.each(["once", "twice"] as const)("read %s, is touched and never certified", async (reads) => {
    const { out, recorded: rec } = recorded(reads);
    // The replacement happened at the hook's open.
    expect(out.armed).toBe(false);
    expect(blob(OLD)).toBe(EVIDENCE[DATA]);
    expect(Object.keys(rec.evidence)).not.toContain(DATA);
    expect(rec.touched).toContain(DATA);
    const refused = await exported(rec);
    expect(refused?.uncertified).toContain(DATA);
  });
});
