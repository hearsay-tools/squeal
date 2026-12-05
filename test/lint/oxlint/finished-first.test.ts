import { existsSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { LintFile, LintRunReport } from "../../../src/core/lint/pass/provider.js";
import { runInGroup } from "../../../src/core/lint/provider/oxlint/spawn.js";
import type { RelativePath } from "../../../src/core/types/common.js";
import { project, provider } from "./helpers.js";

/*
 * Row 017-41 (gh-140, `research/issue-140-diagnosis.md` Q2, Q4): the guard
 * is a timer on the daemon's thread. When that thread stalls past it, the
 * timer runs before the child's exit is read; a child that already ended
 * keeps its result ("Finished-first", the human, 2026-12-06). The stall here
 * is `Atomics.wait`: the thread sleeps, no CPU load is made.
 */

/** This thread asleep for `ms`, as a daemon whose main thread is held. */
const stall = (ms: number) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);

async function until(done: () => boolean, ms = 20_000): Promise<void> {
  const end = Date.now() + ms;
  while (!done()) {
    if (Date.now() > end) throw new Error("waited too long");
    await new Promise((r) => setTimeout(r, 10));
  }
}

const NODE = process.execPath;

describe("runInGroup's guard across a stalled thread (row 017-41)", () => {
  it("a child that ended while the thread slept past the guard keeps its exit and output", async () => {
    const run = runInGroup(NODE, ["-e", "process.stdout.write('whole report')"], {
      cwd: process.cwd(),
      env: process.env,
      guardMs: 300,
    });
    // The child starts and ends (about 50 ms) while this thread sleeps far past 300 ms.
    stall(2_000);
    expect(await run).toMatchObject({ code: 0, stdout: "whole report", timedOut: false });
  });

  it("a child that really hangs still ends at the guard, its group killed", async () => {
    const started = Date.now();
    const run = await runInGroup(NODE, ["-e", "setTimeout(() => {}, 60_000)"], {
      cwd: process.cwd(),
      env: process.env,
      guardMs: 300,
    });
    expect(run).toMatchObject({ timedOut: true, signal: "SIGKILL" });
    expect(Date.now() - started).toBeLessThan(10_000);
  });
});

/** A plugin that marks its load in `started`, and reports each `debugger` statement. */
const PLUGIN = {
  "mark.mjs": [
    `import { writeFileSync } from "node:fs";`,
    `writeFileSync("started", "");`,
    `export default { meta: { name: "mark" }, rules: { d: { create(context) {`,
    `  return { DebuggerStatement(node) { context.report({ node, message: "no debugger" }); } };`,
    `} } } };`,
  ].join("\n"),
  ".oxlintrc.json": JSON.stringify({ jsPlugins: ["./mark.mjs"], rules: { "mark/d": "error" } }),
  "src/a.js": "export const a = 1;\n",
  "src/b.js": "debugger;\nexport const b = 1;\n",
};

const A = "src/a.js" as RelativePath;
const B = "src/b.js" as RelativePath;

describe("the oxlint provider across a stalled thread (row 017-41)", { timeout: 60_000 }, () => {
  it("a part that ended before its guard was read keeps its pass and its finding", async () => {
    const root = project(PLUGIN);
    const lint = provider(root, { guardMs: 1_000, now: () => 0 });
    expect(await lint.open()).toMatchObject({ tool: "oxlint" });
    const files: LintFile[] = [A, B].map((path) => ({
      path,
      text: readFileSync(join(root, path), "utf8"),
    }));
    for (const _ of [1, 2, 3]) {
      rmSync(join(root, "started"), { force: true });
      const report = lint.lint(files);
      // The child runs: hold this thread past the guard while it ends.
      await until(() => existsSync(join(root, "started")));
      stall(4_000);
      const { results } = (await report) as LintRunReport;
      expect(results.get(A)).toEqual({ findings: [] });
      expect(results.get(B)).toMatchObject({
        findings: expect.arrayContaining([
          expect.objectContaining({ rule: "mark(d)", message: "no debugger", line: 1 }),
        ]),
      });
    }
  });
});
