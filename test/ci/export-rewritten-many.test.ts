import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { type CiExport, ciExport } from "../../src/core/ci/export.js";
import { type Part, readPart } from "../../src/core/ci/parts.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import type { ResultsBundle } from "../../src/core/store/transfer-bundle.js";
import { createVitestAdapter } from "../../src/runners/vitest/index.js";
import { openRepoStore } from "../scheduler/repo.js";
import { headerOf, policyOf, SQUEAL } from "./export-harness.js";
import { cloneOf, committed, recordVitest, scratch } from "./fixture.js";

/*
 * Row 018-108: `ci export` of squeal#370's CI run 48922438488 failed with
 * `spawn E2BIG`: its parts named 172,820 rewritten paths (18.8 MB), and
 * Squeal passed them all to one `git ls-files`. The same parts with more
 * than 2 MB of rewritten paths added, none of them a file git tracks,
 * export what the parts alone export.
 */

const FIXTURE = {
  "package.json": JSON.stringify({ name: "ci-rewritten-many", private: true, type: "module" }),
  "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["test/*.test.ts"] } });\n`,
  ".gitignore": "node_modules/\nout/\n",
  "src/upper.ts": "export const upper = (text: string) => text.toUpperCase();\n",
  "data/x.txt": "x\n",
  "test/upper.test.ts": `import { expect, it } from "vitest";\nimport { upper } from "../src/upper.ts";\nit("upper", () => expect(upper("a")).toBe("A"));\n`,
  // A scratch file the run writes and reads back: a rewritten path git does not track.
  "test/scratch.test.ts": `import { mkdirSync, readFileSync, writeFileSync } from "node:fs";\nimport { expect, it } from "vitest";\nit("scratch", () => {\n  mkdirSync("out", { recursive: true });\n  writeFileSync("out/run.txt", readFileSync("data/x.txt"));\n  expect(readFileSync("out/run.txt", "utf8")).toBe("x\\n");\n});\n`,
};

/** 2.4 MB of paths below `out/`, none of them a file. */
const MANY = Array.from({ length: 24_000 }, (_, i) => `out/${"n".repeat(90)}-${i}.txt`);

/** Copies the parts in `from` into `to`, each file's `rewritten` grown by `MANY`. */
function grown(from: string, to: string): void {
  mkdirSync(to);
  for (const name of readdirSync(from)) {
    const part = JSON.parse(readFileSync(join(from, name), "utf8")) as Part;
    const testFiles = part.testFiles.map((file) =>
      file.observed === undefined
        ? file
        : {
            ...file,
            observed: {
              ...file.observed,
              rewritten: [...(file.observed.rewritten ?? []), ...MANY],
            },
          },
    );
    writeFileSync(join(to, name), JSON.stringify({ ...part, testFiles }));
  }
}

async function exported(origin: string, out: string, name: string): Promise<ResultsBundle> {
  const root = cloneOf(origin, name);
  const parts = readdirSync(out).map((file) => {
    const part = readPart(join(out, file));
    if (typeof part === "string") throw new Error(part);
    return { file, part };
  });
  const job: CiExport = await ciExport({
    root,
    worktreeId: worktreeIdFor(root),
    store: openRepoStore(join(scratch("ci-export-store"), "common")),
    runners: async () => [await createVitestAdapter({ root, observe: () => true })],
    policy: policyOf({}),
    squealVersion: SQUEAL,
    env: process.env,
    parts,
    header: await headerOf(root),
    now: Date.now,
  });
  if (!("bundle" in job)) throw new Error(job.refused.text);
  return job.bundle;
}

describe("ci export of parts with more rewritten paths than one command line holds (row 018-108)", () => {
  it("exports what the same parts with few paths export", { timeout: 300_000 }, async () => {
    const origin = committed(scratch("ci-rewritten-many"), FIXTURE);
    const base = dirname(origin);
    const out = join(base, "parts");
    const recorded = await recordVitest(cloneOf(origin, "ci"), out);
    expect(recorded.code, recorded.said).toBe(0);
    const many = join(base, "parts-many");
    grown(out, many);
    expect(Buffer.byteLength(MANY.join("\0"))).toBeGreaterThan(2 * 1024 * 1024);

    const few = await exported(origin, out, "export-few");
    const large = await exported(origin, many, "export-many");

    const files = (bundle: ResultsBundle) => bundle.testFiles.map((f) => f.path).sort();
    expect(files(few)).toEqual(["test/scratch.test.ts", "test/upper.test.ts"]);
    const { createdAt: _a, ...fewRest } = few.header;
    const { createdAt: _b, ...largeRest } = large.header;
    expect(largeRest).toEqual(fewRest);
    expect({ ...large, header: null }).toEqual({ ...few, header: null });
  });
});
