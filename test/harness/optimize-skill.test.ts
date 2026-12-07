import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { IMPACT_USAGE } from "../../src/cli/reach.js";
import { ANTIGRAVITY_PLUGIN_DIR } from "../../src/harness/antigravity/build.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR } from "../../src/harness/codex/build.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (rows 015-137, 015-139): `/squeal:optimize`
 * and `$squeal:optimize` are the agent half of edit reach. `squeal impact` gives
 * store facts and exact counterfactual cuts; the skill checks their quality,
 * reads the code around the top candidates, verifies combined cuts through the
 * CLI, asks before any edit and never commits. One text serves every harness:
 * the Codex runtime's and the Antigravity plugin's builds copy it unchanged.
 */

const SKILL = join(PLUGIN_DIR, "skills/optimize");
const COPIES = {
  codex: join(CODEX_RUNTIME_DIR, "skills/optimize"),
  antigravity: join(ANTIGRAVITY_PLUGIN_DIR, "skills/optimize"),
};
const body = readFileSync(join(SKILL, "SKILL.md"), "utf8");

/** Every `--flag` the skill passes to `squeal impact` in a code span. */
function impactFlags(text: string): string[] {
  const runs = text.match(/`squeal impact[^`]*`/g) ?? [];
  return [...new Set(runs.flatMap((run) => run.match(/--[a-z][a-z-]*/g) ?? []))].sort();
}

const files = (dir: string) => readdirSync(dir, { recursive: true, encoding: "utf8" }).sort();

/** The text of numbered step `n`, up to the next step or the end. */
function step(n: number): string {
  const start = body.indexOf(`\n${n}. **`);
  expect(start, `step ${n}`).toBeGreaterThan(0);
  const end = body.indexOf(`\n${n + 1}. **`, start);
  return body.slice(start, end < 0 ? undefined : end);
}

describe("the optimize skill", () => {
  it.each(Object.entries(COPIES))("is the same files in the %s plugin", (_, dir) => {
    expect(files(dir)).toEqual(files(SKILL));
    for (const f of files(SKILL)) {
      expect(readFileSync(join(dir, f), "utf8"), f).toBe(readFileSync(join(SKILL, f), "utf8"));
    }
  });

  it("is named optimize, so the harnesses list it as squeal:optimize", () => {
    expect(body).toMatch(/^---\nname: optimize\ndescription: Use when [^\n]+\n---\n/);
    expect(body).toContain("/squeal:optimize");
    expect(body).toContain("$squeal:optimize");
  });

  it("finds the CLI in each harness", () => {
    expect(body).toContain(`\`"\${CLAUDE_PLUGIN_ROOT}/bin/squeal"\``);
    expect(body).toContain(
      '`node --disable-warning=ExperimentalWarning "<plugin root>/dist/cli/squeal.mjs"`, the plugin root being the directory that holds `skills/optimize/`',
    );
    expect(body).toContain("Antigravity: the command the SQUEAL messages name");
  });

  it("names only flags `squeal impact` takes (row 015-135)", () => {
    const usage = new Set(IMPACT_USAGE.match(/--[a-z][a-z-]*/g));
    const named = impactFlags(body);
    expect(named.filter((f) => !usage.has(f))).toEqual([]);
    for (const flag of ["--json", "--cut", "--without-input", "--group"]) {
      expect(named).toContain(flag);
    }
  });

  it("takes its facts from the CLI, never from ad-hoc parsing or SQLite", () => {
    expect(body).toContain("Never parse TypeScript or JavaScript with ad-hoc scripts");
    expect(body).toContain("never open SQLite directly");
  });

  it("inspects data quality first and asks before starting, warming up or enabling coverage", () => {
    const text = step(1);
    expect(text).toContain("**Inspect data quality.**");
    expect(text).toContain("`squeal impact --json`");
    for (const field of [
      "history",
      "stale",
      "coverage",
      "coverageSource",
      "window",
      "notRecorded",
      "unmeasured",
      "groups",
      "proposals",
    ]) {
      expect(text).toContain(`\`${field}\``);
    }
    expect(text).toContain("ask before `squeal start` or `squeal warmup`");
    expect(text).toContain("one full suite run, then about 10% more CPU per run");
    expect(text).toContain("ask before setting `coverage.enabled` and running `squeal warmup`");
    expect(text).toContain("label `called` as stale or unknown");
  });

  it("diagnoses structural reach apart from cuttable import coupling", () => {
    const text = step(2);
    expect(text).toContain("**Diagnose.**");
    for (const field of ["groups", "buckets", "cuts", "byEdits", "testFiles"]) {
      expect(text).toContain(`\`${field}\``);
    }
    for (const bucket of ["broad runtime readers", "`package.json`", "child processes"]) {
      expect(text).toContain(bucket);
    }
    expect(text).toContain("cuttable import coupling");
  });

  it("reads the code around candidates and verifies combined cuts through the CLI", () => {
    const text = step(3);
    for (const source of ["importer", "barrel", "testkit", "setup files", "`squeal.config.json`"]) {
      expect(text).toContain(source);
    }
    for (const judgment of [
      "1-to-1 shim",
      "fan-out barrel",
      "intentional engine testkit",
      "dynamic `import()` that Squeal still walks",
      "`runtimeFiles`",
    ]) {
      expect(text).toContain(judgment);
    }
    expect(text).toContain(
      "`squeal impact --json --cut <from>[:<to>] ... --without-input <glob> ... --group <name>=<moment> ...`",
    );
    expect(text).toContain("savings are not additive, so verify them together");
    expect(text).toContain("called vs uncalled split");
    expect(text).toContain("`../squeal/references/policy.md`");
    for (const lever of ["`checks`", "`inputs`", "`runtimeFiles`", "`coverage.exclude`"]) {
      expect(text).toContain(lever);
    }
  });

  it("recommends 2 to 4 verified options and asks, otherwise writes nothing", () => {
    const text = step(4);
    expect(text).toContain("2 to 4 ranked options");
    expect(text).toContain("code refactors and `squeal.config.json` levers");
    expect(text).toContain("CLI-verified edit seconds and share saved");
    expect(text).toContain("`AskUserQuestion`");
    expect(text).toContain("at most 4 questions, recommendation first");
    expect(text).toMatch(/`claude -p`, `codex exec`/);
    expect(text).toContain("end the turn without writing anything");
  });

  it("applies, verifies config and tests, re-measures and never commits", () => {
    const text = step(5);
    expect(text).toContain("`squeal setup --check` and `squeal checks`");
    expect(text).toContain("`squeal status --wait 60000 <changed>...`");
    expect(text).toContain("Re-run `squeal impact --json`");
    expect(text).toContain("`git diff --stat`");
    expect(text).toContain("Never commit or stage.");
  });

  it("stays plain: no em-dashes and no absolute home paths", () => {
    expect(body).not.toContain("—");
    expect(body).not.toMatch(/\/home\/|\/Users\//);
  });

  it("stays shorter than the squeal skill's own budget", () => {
    expect(Buffer.byteLength(body, "utf8")).toBeLessThan(5_000);
  });
});
