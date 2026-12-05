import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { fixture, linkInstall, ref } from "../commit/at-keys-fixture.js";
import { SLOW } from "../scheduler/cleanup.js";
import { prove } from "./proof-kit.js";
import { inProcessCommitDaemons } from "./status-at-real-daemon.js";

/*
 * Row 023-108 (issue #282; spec 023 D4.9, D7.6, row 023-64): a test that
 * lists a folder git tracks at HEAD. The first proof runs green on the
 * commit daemon, whose run records the folder read in the file's closure.
 * The next proof reads that closure: when the commit worktree lists exactly
 * the names the commit tracks in the folder, green is the daemon's own
 * stored pass and the file is proven; with one ignored name more there,
 * green reads `needs test/fixtures/`, as before.
 */

const LISTS = ref("test/lists.test.ts");

/** Base: `value` 1. HEAD: `value` 2 and a test that lists `test/fixtures/` (two names) and expects 4. */
function folderFix() {
  const f = fixture({
    ".gitignore": "node_modules/\n*.log\n",
    "squeal.config.json": "{}\n",
    "src/plain.ts": "export const value = 1;\n",
    "test/fixtures/a.json": "{}\n",
    "test/fixtures/b.json": "{}\n",
  });
  const base = f.commit({ "src/plain.ts": "export const value = 1; // base\n" });
  f.commit({
    "src/plain.ts": "export const value = 2;\n",
    [LISTS.path]: [
      'import { readdirSync } from "node:fs";',
      'import { expect, it } from "vitest";',
      'import { value } from "../src/plain";',
      'it("lists", () => expect(readdirSync(new URL("./fixtures", import.meta.url)).length * value).toBe(4));',
      "",
    ].join("\n"),
  });
  return { f, base };
}

/** Two proofs on one commit daemon kept across them; `between` runs after the first. */
async function twice(between: (tree: AbsolutePath) => void = () => {}) {
  const { f, base } = folderFix();
  const kit = inProcessCommitDaemons({ install: linkInstall().install });
  onTestFinished(() => kit.stop());
  const options = { cacheRoot: f.cacheRoot, install: linkInstall().install, daemons: kit.daemons };
  const first = await prove(f, { files: [LISTS.path], base }, options);
  expect(first.files[0], first.why).toMatchObject({
    verdict: "proven",
    green: { end: "pass", from: "run" },
  });
  between(kit.started[0] as AbsolutePath);
  const second = await prove(f, { files: [LISTS.path], base }, options);
  expect(kit.started).toHaveLength(1);
  return second;
}

describe(
  "squeal proof on a test that lists a folder the commit tracks (row 023-108, gh-282)",
  SLOW,
  () => {
    it("reads the commit daemon's own pass and proves the file", { timeout: 240_000 }, async () => {
      const second = await twice();
      expect(second.code, second.why).toBe(0);
      expect(second.files[0], second.why).toMatchObject({
        verdict: "proven",
        red: { end: "fail", from: "store" },
        green: { end: "pass", from: "store", runs: 0 },
      });
    });

    it("reads needs test/fixtures/ when the commit worktree lists an ignored name more", {
      timeout: 240_000,
    }, async () => {
      const second = await twice((tree) => writeFileSync(join(tree, "test/fixtures/x.log"), "x\n"));
      expect(second.code, second.why).toBe(3);
      expect(second.files[0], second.why).toMatchObject({
        verdict: "not comparable",
        green: { end: "unknown", reason: "needs test/fixtures/" },
      });
    });
  },
);
