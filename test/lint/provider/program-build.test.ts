import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { LintRunReport } from "../../../src/core/lint/pass/provider.js";
import { cli, FIXTURES, onDisk, project, provider, read, workerScript, write } from "./helpers.js";

/*
 * Row 017-18 (`lessons.md` L4): D3's per-file guard starts after the worker
 * built TypeScript's program, and the build has the start budget. The
 * guard is 1 s here for D3's 5 s, and the build sleeps 2 s in
 * `slow-program-worker.ts`: longer than the guard, with no CPU load.
 *
 * Row 011-437: the tests count builds through `SLOW_PROGRAM_BUILDS` instead
 * of timing calls, and the provider's clock moves past its 10-minute
 * failure window at each failure, so a load-slowed ESLint load in `open`
 * or `refresh` is retried and never turns the provider off before the call
 * a test asserts.
 */

const GUARD_MS = 1_000;
const START_MS = 15_000;
const PAST_WINDOW_MS = 11 * 60_000;

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** The typed fixture, its TypeScript files also under the hazard rule. */
function typed(): string {
  const root = project("project");
  cpSync(join(FIXTURES, "hazard/eslint/hazard.js"), join(root, "eslint/hazard.js"));
  const config = read(root, "eslint.config.js");
  const end = config.lastIndexOf("];");
  write(
    root,
    "eslint.config.js",
    `import hazard from "./eslint/hazard.js";\n${config.slice(0, end)}` +
      `  { files: ["**/*.ts"], plugins: { hazard }, rules: { "hazard/act": "error" } },\n];\n`,
  );
  return root;
}

async function slow(root: string, startMs = START_MS, buildMs?: number) {
  const dir = mkdtempSync(join(tmpdir(), "squeal-lint-builds-"));
  dirs.push(dir);
  const log = join(dir, "builds");
  let clock = 0;
  const eslint = provider(root, {
    script: workerScript("test/lint/provider/slow-program-worker.ts"),
    guardMs: GUARD_MS,
    loadGuardMs: startMs,
    env: {
      SLOW_PROGRAM_BUILDS: log,
      ...(buildMs === undefined ? {} : { SLOW_PROGRAM_MS: String(buildMs) }),
    },
    // Read once per thread failure: no two failures share the window.
    now: () => (clock += PAST_WINDOW_MS),
  });
  expect(await eslint.open()).toHaveProperty("tool", "eslint");
  expect(await eslint.refresh("none")).toHaveProperty("closure");
  /** The program builds the worker started so far. */
  const builds = () => (existsSync(log) ? readFileSync(log, "utf8").split("\n").length - 1 : 0);
  return { eslint, builds };
}

describe("a cold typed worker (row 017-18)", () => {
  it("whose program takes longer than the guard to build gives the CLI's result", async () => {
    const root = typed();
    const { eslint, builds } = await slow(root);
    expect(builds()).toBe(0);
    const alone = (await eslint.lint(onDisk(root, ["src/t.ts"]))) as LintRunReport;
    // The build was in this call, and it sleeps longer than the guard.
    expect(builds()).toBe(1);
    const files = ["src/t.ts", "src/u.ts"];
    const expected = cli(root, files);
    expect(alone.results).toEqual(new Map([["src/t.ts", expected.get("src/t.ts")]]));
    const both = (await eslint.lint(onDisk(root, files))) as LintRunReport;
    expect(both.results).toEqual(expected);
  }, 60_000);

  it("whose first lint blocks after the build times out at the guard, not the start budget", async () => {
    const root = typed();
    const { eslint, builds } = await slow(root);
    const blocked = { path: "src/t.ts", text: `// HAZARD_BLOCK\n${read(root, "src/t.ts")}` };
    const report = (await eslint.lint([blocked])) as LintRunReport;
    // The guard's reason, 1 s and no build named: the start budget would read 15 s.
    expect(report.results).toEqual(
      new Map([["src/t.ts", { unknown: "timed out after 1 s", timedOut: true }]]),
    );
    expect(builds()).toBe(1);
    // A new worker lints the next call, its program built again.
    const next = (await eslint.lint(onDisk(root, ["src/t.ts"]))) as LintRunReport;
    expect(next.results).toEqual(new Map([["src/t.ts", cli(root, ["src/t.ts"]).get("src/t.ts")]]));
    expect(builds()).toBe(2);
  }, 60_000);

  it("whose build outlasts the start budget reads unknown, the reason naming the build", async () => {
    const root = typed();
    /*
     * Row 011-493 (CI shard 3/6, 2026-12-06): since row 017-41 a start that
     * times out is not tried again, and the start budget also guards ESLint's
     * own load. Under CI load that load took more than 1.5 s, so the call read
     * "timed out after 1.5 s" with no build named. The budget is 6 s, which
     * the load fits in, and the build sleeps 9 s, longer than the budget.
     */
    const { eslint, builds } = await slow(root, 6_000, 9_000);
    const report = (await eslint.lint(onDisk(root, ["src/t.ts"]))) as LintRunReport;
    expect(report.results).toEqual(
      new Map([
        [
          "src/t.ts",
          {
            unknown: "timed out after 6 s building TypeScript's program for src/t.ts",
            timedOut: true,
          },
        ],
      ]),
    );
    expect(builds()).toBe(1);
  }, 60_000);
});
