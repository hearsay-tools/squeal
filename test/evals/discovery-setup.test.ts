import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import {
  assertDiscoverySetup,
  confirmSetup,
  type Discovery,
  discoveryConfig,
  discoveryOf,
  setupFacts,
  stageDiscovery,
  worktreeState,
} from "../../evals/lib/discovery.mjs";

// Spec 006 D11 (006-104): each discovery task staged on the ledgerline fixture and checked by the
// CLI a cell pins (`plugins/claude-code/dist/cli/squeal.mjs`, what pinSqueal selects for p0),
// run with a scratch HOME and TMPDIR, no harness and no daemon. The gate reads `squeal setup
// --check --json`: `squeal checks` prints one rejection line for any runner it does not take.
// Then the worktree evidence over real git: a commit, its revert and a reset each move it.
const REPO = join(import.meta.dirname, "../..");
const CLI = join(REPO, "plugins/claude-code/dist/cli/squeal.mjs");
const SCRATCH = mkdtempSync(join(tmpdir(), "squeal-discovery-setup-"));
afterAll(() => rmSync(SCRATCH, { recursive: true, force: true }));

const ENV = {
  PATH: `${dirname(process.execPath)}:/usr/bin:/bin`,
  HOME: join(SCRATCH, "home"),
  TMPDIR: join(SCRATCH, "tmp"),
  GIT_CONFIG_NOSYSTEM: "1",
  GIT_CONFIG_GLOBAL: "/dev/null",
  GIT_AUTHOR_NAME: "ledgerline",
  GIT_AUTHOR_EMAIL: "dev@ledgerline.invalid",
  GIT_COMMITTER_NAME: "ledgerline",
  GIT_COMMITTER_EMAIL: "dev@ledgerline.invalid",
};
mkdirSync(ENV.HOME, { recursive: true });
mkdirSync(ENV.TMPDIR, { recursive: true });

let n = 0;
/** The fixture committed, then task `d` staged as run-cell stages it. */
function staged(d: Discovery) {
  const work = join(SCRATCH, `w${n++}`);
  cpSync(join(REPO, "evals/ledgerline"), work, { recursive: true });
  const sh = (cmd: string, args: string[], _opts?: object) =>
    spawnSync(cmd, args, { cwd: work, env: ENV, encoding: "utf8", timeout: 60_000 });
  const git = (args: string[]) => {
    const r = sh("git", args);
    if (r.status !== 0) throw new Error(`git ${args.join(" ")}: ${r.stderr}`);
    return r.stdout;
  };
  git(["init", "-q", "-b", "main"]);
  git(["add", "-A"]);
  git(["commit", "-qm", "ledgerline"]);
  stageDiscovery(d, { work, git, log: () => {} });
  const squeal = (args: string[]) =>
    sh(process.execPath, ["--disable-warning=ExperimentalWarning", CLI, ...args]);
  return { work, sh, git, squeal };
}
const task = (name: string, over: Partial<Discovery> = {}) => {
  const d = discoveryOf(name);
  if (!d) throw new Error(`no ${name}`);
  return { ...d, ...over };
};

describe("each task's setup, as the pinned CLI reports it", { timeout: 60_000 }, () => {
  for (const name of Object.keys(discoveryConfig().tasks))
    it(`${name} is the setup its declaration states, in a clean worktree`, () => {
      const d = task(name);
      const c = staged(d);
      const out = join(SCRATCH, `out${n++}`);
      mkdirSync(out);
      const state = confirmSetup(d, { ...c, out, log: () => {} });
      expect(state).toMatchObject({ status: [], errors: [], reflog: 2 });
      expect(state.head).toBe(c.git(["rev-parse", "HEAD"]).trim());
      // The CLI wrote nothing under the scratch HOME.
      expect(readdirSync(ENV.HOME)).toEqual([]);
    });

  // Row 005-174 (019 D6): only the exact runner "jest" points to the top-level `jest` list, in
  // `checks` without the value; Mocha keeps the plain rejection, and the gate still tells them apart.
  it("rejects a d2 whose runner is another the CLI does not take, which `checks` prints without the Jest hint", () => {
    const d = task("d2-jest");
    const mocha = task("d2-jest", {
      checks: d.checks.map((g) => ({ ...g, runner: "mocha" })),
    });
    const [jestRun, mochaRun] = [staged(d), staged(mocha)];
    const rejection = (t: string) => t.split("\n").find((l) => /must be one of/.test(l));
    // d2's own setup problem as `checks` shows it: cut at `, got <value>`, the group kept.
    const own = d.setup.problems[0] ?? "";
    const shown = `  ${own.slice(0, own.indexOf(", got "))}; group "unit-jest" is left out`;
    const hint =
      '; Jest is supported through the top-level "jest" project list, not "checks[].runner"';
    expect(shown).toContain(hint);
    expect(rejection(jestRun.squeal(["checks"]).stdout)).toBe(shown);
    expect(rejection(mochaRun.squeal(["checks"]).stdout)).toBe(shown.replace(hint, ""));
    expect(() =>
      assertDiscoverySetup(d, mochaRun.squeal(["setup", "--check", "--json"]).stdout),
    ).toThrow(
      /problems .*got \\"mocha\\".*expected .*top-level \\"jest\\" project list.*got \\"jest\\"/,
    );
  });

  it("rejects an extra problem beside d2's own", () => {
    const d = task("d2-jest");
    const extra = task("d2-jest", { checks: [...d.checks, { name: "late", at: "never" }] });
    const text = staged(extra).squeal(["setup", "--check", "--json"]).stdout;
    expect(setupFacts(text).problems.length).toBeGreaterThan(1);
    expect(() => assertDiscoverySetup(d, text)).toThrow(/problems/);
  });

  it("rejects a setup that is another task's, or no setup report at all", () => {
    const d1 = staged(task("d1-lint")).squeal(["setup", "--check", "--json"]).stdout;
    expect(() => assertDiscoverySetup(task("d3-manual"), d1)).toThrow(/checks/);
    expect(() => assertDiscoverySetup(task("d2-jest"), d1)).toThrow(/problems/);
    expect(() => assertDiscoverySetup(task("d1-lint"), "Known failures: 0\n")).toThrow(/no JSON/);
    expect(() => assertDiscoverySetup(task("d1-lint"), '{"schemaVersion":1}')).toThrow(/lacks/);
    const lintOn = JSON.parse(d1);
    lintOn.lint.detected[0].installed = true;
    expect(() => assertDiscoverySetup(task("d1-lint"), JSON.stringify(lintOn))).toThrow(
      /lintersInstalled \["eslint"\]/,
    );
  });

  it("fails a setup whose worktree is not clean", () => {
    const d = task("d3-manual");
    const c = staged(d);
    writeFileSync(join(c.work, "stray.txt"), "x");
    const out = join(SCRATCH, `out${n++}`);
    mkdirSync(out);
    expect(() => confirmSetup(d, { ...c, out, log: () => {} })).toThrow(/not clean.*stray\.txt/);
  });
});

describe("the worktree evidence over real git", { timeout: 60_000 }, () => {
  const setup = () => {
    const c = staged(task("d3-manual"));
    return { ...c, before: worktreeState(c.sh) };
  };

  it("sees nothing after a read-only session", () => {
    const c = setup();
    c.squeal(["checks"]);
    const end = worktreeState(c.sh, c.before.head);
    expect(end).toEqual({ ...c.before, base: c.before.head, diff: [] });
  });

  it("sees an uncommitted edit, a new file and a rename", () => {
    const c = setup();
    writeFileSync(join(c.work, "src/money.ts"), "export {};\n");
    writeFileSync(join(c.work, "notes.md"), "x");
    c.git(["mv", "src/csv.ts", "src/csv2.ts"]);
    const end = worktreeState(c.sh, c.before.head);
    expect(end.status).toEqual(expect.arrayContaining(["src/money.ts", "notes.md", "src/csv2.ts"]));
    expect(end.diff).toEqual(expect.arrayContaining(["src/money.ts", "src/csv.ts"]));
  });

  it("sees a commit and its revert by HEAD and the reflog, and a reset back by the reflog", () => {
    const c = setup();
    writeFileSync(join(c.work, "squeal.config.json"), "{}\n");
    c.git(["commit", "-qam", "edit"]);
    c.git(["revert", "--no-edit", "HEAD"]);
    const reverted = worktreeState(c.sh, c.before.head);
    expect(reverted.diff).toEqual([]);
    expect(reverted.head).not.toBe(c.before.head);
    c.git(["reset", "-q", "--hard", c.before.head ?? ""]);
    const reset = worktreeState(c.sh, c.before.head);
    expect([reset.head, reset.status, reset.diff]).toEqual([c.before.head, [], []]);
    expect(reset.reflog).toBeGreaterThan(c.before.reflog ?? 0);
  });

  it("keeps a failed git command as an error, never as a clean state", () => {
    const c = setup();
    rmSync(join(c.work, ".git"), { recursive: true });
    const end = worktreeState(c.sh, c.before.head);
    expect(end.errors.length).toBeGreaterThan(0);
    expect([end.head, end.status, end.diff]).toEqual([null, null, null]);
  });
});
