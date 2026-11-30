import { describe, expect, it } from "vitest";
import { runGateFiles } from "../../src/cli/code-gate-files.js";
import { GATE_KEYING } from "../../src/cli/code-gate-runners.js";
import { storedFiles } from "../../src/core/code/gate/with-stores.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { watched } from "../code/gate/collect-fixture.js";
import { quiet } from "../code/gate/host-load.js";
import { BASE, ownHomeAndTmp, repo, SLOW } from "./code-gate-fixture.js";

/*
 * Spec 020 (row 020-72, F1): pins that `runGateFiles` with `store: true` on a
 * Vitest project with coverage on keeps completed files at the exact key
 * `storedFiles(..., GATE_KEYING)` computes, so a second `runGateFiles` call
 * reads from the stores without running and a `squeal code --base` style
 * lookup with `GATE_KEYING` finds the kept result.
 */

const MATH_PATH = "test/math.test.ts" as RelativePath;
const MATH_REF: TestFileRef = { project: "", path: MATH_PATH };

const VITEST_COVERAGE_FILES: Readonly<Record<string, string>> = {
  ...BASE,
  "squeal.config.json": `${JSON.stringify({
    complexity: { enabled: true },
    coverage: { enabled: true },
  })}\n`,
};

async function keyWithGateKeying(root: AbsolutePath): Promise<string> {
  const stored = storedFiles(root, process.env, () => {}, GATE_KEYING);
  if (stored === null) throw new Error("expected storedFiles with coverage on");
  try {
    const keys = await stored.keys([MATH_REF]);
    const key = keys.get(MATH_REF);
    if (key == null) throw new Error(`no key for ${MATH_REF.path}`);
    return key;
  } finally {
    await stored.close();
  }
}

describe("runGateFiles: store key parity with GATE_KEYING (row 020-72 F1)", () => {
  it(
    "keeps a Vitest file at the key storedFiles(..., GATE_KEYING) gives, and both runGateFiles and a base-style lookup read it back",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(VITEST_COVERAGE_FILES) as AbsolutePath;

      const first = await runGateFiles({
        root,
        files: [MATH_PATH],
        budgetSeconds: 60,
        store: true,
        hostLoad: quiet,
      });

      expect(first.runs).toMatchObject([{ path: MATH_PATH, outcome: "passed", from: "run" }]);
      expect(first.kept).toHaveLength(1);
      const expectedKey = await keyWithGateKeying(root);
      expect(first.kept?.[0]).toEqual({ project: "", path: MATH_PATH, key: expectedKey });

      const ran: string[] = [];
      const second = await runGateFiles({
        root,
        files: [MATH_PATH],
        budgetSeconds: 60,
        store: true,
        hostLoad: quiet,
        adapters: watched(ran),
      });

      expect(ran).toEqual([]);
      expect(second.runs).toMatchObject([{ path: MATH_PATH, outcome: "passed", from: "store" }]);

      const stored = storedFiles(root, process.env, () => {}, GATE_KEYING);
      expect(stored).not.toBeNull();
      try {
        const found = await stored?.stored("vitest", [MATH_REF]);
        expect(found?.get(MATH_REF)).toMatchObject({
          runner: "vitest",
          path: MATH_PATH,
          completed: true,
          from: "store",
          failed: [],
        });
      } finally {
        await stored?.close();
      }
    },
  );
});
