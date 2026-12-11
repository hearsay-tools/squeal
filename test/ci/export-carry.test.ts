import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { importCommand } from "../../src/cli/import.js";
import type { CliIo } from "../../src/cli/main.js";
import { type CarryInput, carryForward } from "../../src/core/ci/export-carry.js";
import { publishExport } from "../../src/core/ci/publish.js";
import type { ProjectPlan, SelectPlan } from "../../src/core/ci/select-types.js";
import {
  decodeBundle,
  type ExportedEnvironment,
  type ResultsBundle,
} from "../../src/core/store/transfer-bundle.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { EnvironmentHash } from "../../src/core/types/keys.js";
import { git } from "../shared/remote.js";
import { exportWithState, fullBundle, nextPush, treeHere } from "./carry-kit.js";
import { ci } from "./fixture.js";
import { bundleOf, environment, type SelectRepo, selectRepo, TESTS } from "./select-kit.js";

/*
 * Spec 018 D40 (row 018-93): which files `ci export --carry` takes from an
 * earlier push's export (environment hash, a project this job did not key,
 * files that ran, the plan's kept files, changed inputs, key format), the
 * zero-part export of a plan that selected nothing, and the refusals of a
 * carry export by `squeal import` and `ci publish`.
 */

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const FILES = {
  "src/a.ts": "export const a = 1;\n",
  "test/a.test.ts": "a\n",
  "test/b.test.ts": "b\n",
  "other/o.test.ts": "o\n",
};

const PUSH1: Partial<ResultsBundle> = bundleOf(
  [{ project: "unit", patterns: TESTS }, { project: "other" }],
  [
    { path: "test/a.test.ts", reads: ["src/a.ts"] },
    { path: "test/b.test.ts" },
    { project: "other", path: "other/o.test.ts" },
  ],
  {
    observedStartup: [{ project: "other", paths: ["other/setup.ts"] }],
    projectDiscovery: { vitest: ["packages/*"] },
  },
);

async function setup(changes: Record<string, string | null> = { "README.md": "r\n" }) {
  const repo = selectRepo(FILES);
  repos.push(repo);
  const push1 = await exportWithState(repo, "push1.json.gz", PUSH1);
  const head = nextPush(repo, changes);
  return { repo, push1, head, tree: await treeHere(repo.root) };
}

const unitEnv = (hash = "env-unit"): ExportedEnvironment => ({
  ...environment({ project: "unit", patterns: TESTS }),
  hash: hash as EnvironmentHash,
});

async function carried(over: Partial<CarryInput> & { readonly repo: SelectRepo }) {
  const { repo, ...rest } = over;
  const head = git(repo.root, ["rev-parse", "HEAD"]);
  return carryForward({
    root: repo.root as AbsolutePath,
    cwd: repo.dir,
    tree: await treeHere(repo.root),
    bundle: fullBundle(head, {}),
    job: { environments: [unitEnv()], observedStartup: [] },
    ran: new Set(),
    kept: null,
    carry: ["push1.json.gz"],
    ...rest,
  });
}

const paths = (bundle: ResultsBundle) => bundle.testFiles.map((f) => `${f.project}:${f.path}`);

describe("ci export --carry (018 D40)", () => {
  it("carries unchanged passes, this job's environment where it keyed the project, the earlier one where not", async () => {
    const { repo } = await setup();
    const result = await carried({ repo });
    expect(result.lines).toEqual([]);
    expect(paths(result.bundle)).toEqual([
      "other:other/o.test.ts",
      "unit:test/a.test.ts",
      "unit:test/b.test.ts",
    ]);
    expect(result.bundle.results.map((r) => r.testPath)).toEqual([
      "other/o.test.ts",
      "test/a.test.ts",
      "test/b.test.ts",
    ]);
    expect(result.bundle.environments.map((e) => [e.project, e.hash])).toEqual([
      ["other", "env-other"],
      ["unit", "env-unit"],
    ]);
    expect(result.bundle.observedStartup).toEqual([
      { project: "other", paths: ["other/setup.ts"] },
    ]);
    expect(result.bundle.projectDiscovery).toEqual({ vitest: ["packages/*"] });
  });

  it("carries nothing of a project this job keyed in another environment", async () => {
    const { repo } = await setup();
    const result = await carried({
      repo,
      job: { environments: [unitEnv("env-new")], observedStartup: [] },
    });
    expect(paths(result.bundle)).toEqual(["other:other/o.test.ts"]);
    expect(result.lines).toEqual(["not carried: 2 test files keyed in another environment"]);
  });

  it("never carries a file that ran here, passed or failed, nor one the plan did not keep", async () => {
    const { repo } = await setup();
    const ran = await carried({ repo, ran: new Set(["test/a.test.ts", "other/o.test.ts"]) });
    expect(paths(ran.bundle)).toEqual(["unit:test/b.test.ts"]);
    const kept = new Map([["unit", new Set(["test/a.test.ts"])]]);
    const planned = await carried({ repo, kept });
    expect(paths(planned.bundle)).toEqual(["unit:test/a.test.ts"]);
  });

  it("carries no file whose inputs changed since, push 1's commit gone", async () => {
    const { repo } = await setup({ "src/a.ts": "export const a = 2;\n" });
    const result = await carried({ repo });
    expect(paths(result.bundle)).toEqual(["other:other/o.test.ts", "unit:test/b.test.ts"]);
    expect(result.lines).toEqual(["not carried: 1 test file whose inputs changed"]);
  });

  it("carries nothing from an export of another key format, or past a global trigger", async () => {
    const { repo } = await setup({ "pnpm-lock.yaml": "x\n" });
    const triggered = await carried({ repo });
    expect(triggered.bundle.testFiles).toEqual([]);
    expect(triggered.lines).toEqual([
      "--carry push1.json.gz: global-trigger: pnpm-lock.yaml; carried nothing from it",
    ]);
    const old = fullBundle(git(repo.root, ["rev-parse", "HEAD"]), PUSH1);
    repo.exportFile("old.json.gz", old.header.commit as string, {
      ...PUSH1,
      header: { ...old.header, keyFormat: 1 },
    });
    const other = await carried({ repo, carry: ["old.json.gz"] });
    expect(other.lines[0]).toMatch(
      /^--carry old\.json\.gz: key format 1; this Squeal keys with \d+; carried nothing from it$/,
    );
  });
});

const plan = (
  projects: readonly Partial<ProjectPlan>[],
  shards: SelectPlan["shards"] = [],
): SelectPlan => ({
  format: "squeal-select/1",
  to: { commit: null },
  exports: [],
  full: false,
  reasons: [],
  projects: projects.map((p) => ({
    project: "unit",
    runner: "vitest",
    full: false,
    reasons: [],
    selected: [],
    kept: [],
    keptCount: 0,
    unknownDurations: 0,
    ...p,
  })),
  shards,
});

async function exportCli(repo: SelectRepo, args: readonly string[]) {
  return ci(["export", ...args], repo.root, { ...process.env, GITHUB_ACTIONS: undefined });
}

describe("ci export --carry --select with no part (018 D40)", () => {
  it("refuses a part that does not read beside a plan that selected nothing, and writes nothing (review 0.1.789 B1)", async () => {
    const { repo, push1 } = await setup();
    const planFile = join(repo.dir, "plan.json");
    writeFileSync(planFile, JSON.stringify(plan([{ kept: ["test/a.test.ts", "test/b.test.ts"] }])));
    const parts = join(repo.dir, "parts");
    mkdirSync(parts);
    writeFileSync(join(parts, "squeal-part-bad.json"), "{");
    const out = join(repo.dir, "push2.json.gz");
    const args = ["--carry", push1, "--select", planFile, "--out", out];
    const bad = await exportCli(repo, [...args, "--parts", parts]);
    expect(bad.code, bad.said).toBe(2);
    expect(bad.said).toContain("squeal-part-bad.json");
    expect(bad.said).not.toContain("carried");
    expect(existsSync(out)).toBe(false);
    const missing = await exportCli(repo, [...args, "--parts", join(repo.dir, "gone")]);
    expect(missing.code, missing.said).toBe(2);
    expect(missing.said).toContain("no directory");
    expect(existsSync(out)).toBe(false);
  });

  it("writes a carry export of the kept files and carryState, and import and publish refuse it", async () => {
    const { repo, push1, head } = await setup();
    const planFile = join(repo.dir, "plan.json");
    writeFileSync(planFile, JSON.stringify(plan([{ kept: ["test/a.test.ts"] }])));
    const out = join(repo.dir, "push2.json.gz");
    const run = await exportCli(repo, ["--carry", push1, "--select", planFile, "--out", out]);
    expect(run.code, run.said).toBe(0);
    expect(run.said).toContain("carried 1 test file from --carry");
    const bundle = decodeBundle(readFileSync(out));
    if (typeof bundle === "string") throw new Error(bundle);
    expect(bundle.header).toMatchObject({ commit: head, carry: true });
    expect(paths(bundle)).toEqual(["unit:test/a.test.ts"]);
    expect(bundle.environments.map((e) => e.project)).toEqual(["unit"]);
    expect(bundle.carryState?.blobs["src/a.ts"]).toBe(
      git(repo.root, ["rev-parse", "HEAD:src/a.ts"]),
    );

    let said = "";
    const io: CliIo = {
      stdout: (t) => (said += t),
      stderr: (t) => (said += t),
      cwd: repo.root,
      env: {},
    };
    expect(await importCommand([out], io)).toBe(1);
    expect(said).toContain("it is a carry export");
    expect(said).toContain("has no option to");
    const bytes = readFileSync(out);
    const published = await publishExport({
      root: repo.root as AbsolutePath,
      bytes,
      remote: "origin",
      prefix: "refs/squeal",
      keep: 100,
    });
    expect(published).toEqual({
      refused: "the export is a carry export (ci export --carry or --select)",
    });
  });

  it("writes the export when nothing is carried", async () => {
    const { repo, push1 } = await setup({ "pnpm-lock.yaml": "x\n" });
    const planFile = join(repo.dir, "plan.json");
    writeFileSync(planFile, JSON.stringify(plan([{ kept: ["test/a.test.ts"] }])));
    const out = join(repo.dir, "push2.json.gz");
    const run = await exportCli(repo, ["--carry", push1, "--select", planFile, "--out", out]);
    expect(run.code, run.said).toBe(0);
    const bundle = decodeBundle(readFileSync(out));
    expect(typeof bundle !== "string" && bundle.testFiles).toEqual([]);
  });

  it("refuses without parts when the plan selected files, a part of another shard count, an unreadable plan", async () => {
    const { repo, push1 } = await setup();
    const planFile = join(repo.dir, "plan.json");
    const shard = {
      index: 1,
      count: 1,
      estimatedMs: 1,
      files: [{ project: "unit", path: "test/b.test.ts" }],
    };
    writeFileSync(
      planFile,
      JSON.stringify(
        plan(
          [{ selected: [{ path: "test/b.test.ts", reason: "closure", estimatedMs: 1 }] }],
          [shard],
        ),
      ),
    );
    const noParts = await exportCli(repo, ["--carry", push1, "--select", planFile]);
    expect(noParts.code).toBe(1);
    expect(noParts.said).toContain(
      "no --parts, and the --select plan selected files to run; wrote nothing",
    );
    writeFileSync(planFile, "{}");
    const bad = await exportCli(repo, ["--carry", push1, "--select", planFile]);
    expect(bad.code).toBe(1);
    expect(bad.said).toContain(
      "the manifest's format is undefined, not squeal-select/1; wrote nothing",
    );
  });

  it.each([
    [["--carry"], "--carry names no export"],
    [["--select"], "--select names no manifest"],
    [["--carry", "x.json.gz"], "no --parts"],
    [["--select", "p.json"], "no --parts"],
  ])("exits 2 on %j", async (args, text) => {
    const { repo } = await setup();
    const run = await exportCli(repo, args);
    expect(run.code).toBe(2);
    expect(run.said).toContain(text);
    expect(run.said).toContain("[--carry <export>...] [--select <manifest>] [--with-input-hashes]");
  });
});
