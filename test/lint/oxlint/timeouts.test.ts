import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { LintFile, LintRunReport } from "../../../src/core/lint/pass/provider.js";
import type { RelativePath } from "../../../src/core/types/common.js";
import { project, provider } from "./helpers.js";

/*
 * Row 017-41 (gh-140; the human, 2026-12-06: "Retry once, never turn off",
 * "Both tools"): a guard timeout is not one of D9's 3 failures in 10
 * minutes. A part's files read a timed-out `unknown` the pass retries; a
 * `--debug files` run that times out is run once more before `inputs`
 * throws. A crash or a bad exit still counts.
 */

const SLEEP = "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 60000);";

/**
 * A plugin whose rule `h/r` exits when the file says HAZARD_EXIT and sleeps
 * when it says HAZARD_BLOCK; on load it sleeps once for each count left in
 * the file `hang`.
 */
const PLUGIN = {
  "h.mjs": [
    `import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";`,
    `if (existsSync("hang")) {`,
    `  const n = Number(readFileSync("hang", "utf8"));`,
    `  if (n <= 1) rmSync("hang"); else writeFileSync("hang", String(n - 1));`,
    `  ${SLEEP}`,
    `}`,
    `export default { meta: { name: "h" }, rules: { r: { create(context) {`,
    `  const text = context.sourceCode.text;`,
    `  if (text.includes("HAZARD_EXIT")) process.exit(7);`,
    `  if (text.includes("HAZARD_BLOCK")) { ${SLEEP} }`,
    `  return {};`,
    `} } } };`,
  ].join("\n"),
  ".oxlintrc.json": JSON.stringify({ jsPlugins: ["./h.mjs"], rules: { "h/r": "error" } }),
  "src/ok.js": "export const ok = 1;\n",
  "src/block.js": "// HAZARD_BLOCK\nexport const b = 1;\n",
  "src/exit.js": "// HAZARD_EXIT\nexport const e = 1;\n",
};

const file = (path: string): LintFile => ({
  path: path as RelativePath,
  text: PLUGIN[path as keyof typeof PLUGIN],
});
const TIMED_OUT = { unknown: "timed out after 1 s", timedOut: true };

describe("oxlint's guard timeouts (row 017-41)", { timeout: 60_000 }, () => {
  it("a sleeping plugin's part ends at the guard every time and never turns oxlint off", async () => {
    const lint = provider(project(PLUGIN), { guardMs: 1_000, now: () => 0 });
    await lint.open();
    for (const _ of [1, 2, 3, 4]) {
      const { results } = (await lint.lint([file("src/block.js")])) as LintRunReport;
      expect(results.get("src/block.js" as RelativePath)).toEqual(TIMED_OUT);
    }
    const { results } = (await lint.lint([file("src/ok.js")])) as LintRunReport;
    expect(results.get("src/ok.js" as RelativePath)).toEqual({ findings: [] });
  });

  it("timeouts do not count beside crashes: the third bad exit still turns it off", async () => {
    const lint = provider(project(PLUGIN), { guardMs: 1_000, now: () => 0 });
    await lint.open();
    for (const path of ["src/exit.js", "src/block.js", "src/exit.js", "src/block.js"]) {
      expect(await lint.lint([file(path)])).toHaveProperty("results");
    }
    expect(await lint.lint([file("src/exit.js")])).toEqual({
      off: "the oxlint run failed 3 times; oxlint exited with code 7",
    });
  });

  it("a `--debug files` run that times out once is run again; twice, `inputs` throws and oxlint stays on", async () => {
    const root = project(PLUGIN);
    const lint = provider(root, { guardMs: 1_000, now: () => 0 });
    await lint.open();
    writeFileSync(join(root, "hang"), "1");
    expect([...(await lint.inputs(["src/ok.js" as RelativePath])).keys()]).toEqual(["src/ok.js"]);
    expect(existsSync(join(root, "hang"))).toBe(false);

    // A fresh project: the first one's memo now takes a new `.js` file as linted unasked.
    const twice = project(PLUGIN);
    const cold = provider(twice, { guardMs: 1_000, now: () => 0 });
    await cold.open();
    writeFileSync(join(twice, "hang"), "2");
    await expect(cold.inputs(["src/ok.js" as RelativePath])).rejects.toThrow("timed out after 1 s");
    expect(await cold.refresh("none")).toHaveProperty("declaration");
    expect([...(await cold.inputs(["src/ok.js" as RelativePath])).keys()]).toEqual(["src/ok.js"]);
  });
});
