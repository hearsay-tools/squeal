import { chmodSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { NODE_PATH, REPO, scratch } from "./checkout.js";
import {
  type ActionName,
  type Artifacts,
  metadata,
  REPOSITORY,
  repository,
  runAction,
} from "./composite.js";
import {
  bash,
  checkReferences,
  gh,
  isMap,
  jobsOf,
  list,
  map,
  stepsOf,
  stepWith,
  strings,
  type Map as YamlMap,
} from "./recipes-kit.js";
import { parseYaml } from "./workflow-yaml.js";

/*
 * Spec 018 D45-D48 (row 018-116): the README's recipes for the select,
 * record, export and publish actions. Both workflows are parsed and their
 * references checked against the actions' metadata, and only the publish
 * job can write. The handoff between jobs runs: each job's action runs
 * from its own action.yml (composite.ts) with the `with:` the README gives
 * it, and the jobs of one workflow run share their artifacts. On a pull
 * request, select@v0 runs Squeal's real `ci select` from this repository
 * (no export: a full plan of zero named files and four shards), and each
 * matrix shard's record@v0 reads that plan; on main, record@v0's parts go
 * through export@v0 to publish@v0. Other CLI calls are a stub.
 */

const README = readFileSync(join(REPO, "README.md"), "utf8");
const HEADING = "\n## Results from CI with Squeal's actions\n";

/** The contract of each action, D45-D48: its inputs, required ones, outputs. */
const ACTIONS = {
  select: {
    inputs: ["runner", "base", "shards", "target-seconds", "max-shards"],
    required: [] as string[],
    outputs: ["matrix", "shard_count", "full", "selected_count", "export_commits"],
  },
  record: { inputs: ["command", "shard"], required: ["command"], outputs: [] as string[] },
  export: { inputs: [] as string[], required: [] as string[], outputs: [] as string[] },
  publish: { inputs: ["keep"], required: [] as string[], outputs: [] as string[] },
} as const;
type Action = keyof typeof ACTIONS & ActionName;

function workflows(): { select: YamlMap; full: YamlMap } {
  const start = README.indexOf(HEADING);
  expect(start).toBeGreaterThan(-1);
  const end = README.indexOf("\n## ", start + 1);
  const text = README.slice(start, end === -1 ? undefined : end);
  const parsed = [...text.matchAll(/^```yaml\n([\s\S]*?)^```/gm)].map((m) =>
    map(parseYaml(m[1] ?? "")),
  );
  expect(parsed).toHaveLength(2);
  const [select, full] = parsed as [YamlMap, YamlMap];
  return { select, full };
}

/** Each step that uses one of the four actions, with the action's name. */
function actionSteps(workflow: YamlMap): { job: string; action: Action; step: YamlMap }[] {
  return Object.entries(jobsOf(workflow)).flatMap(([job, value]) =>
    stepsOf(map(value)).flatMap((step) => {
      const found = /^hearsay-tools\/squeal\/(select|record|export|publish)@v0$/.exec(
        String(step.uses ?? ""),
      );
      return found ? [{ job, action: found[1] as Action, step }] : [];
    }),
  );
}

/** `needs.plan.outputs.shard_count != '0'` as GitHub evaluates it on the plan's output. */
function guardRuns(condition: string, shardCount: string | undefined): boolean {
  expect(condition).toBe("needs.plan.outputs.shard_count != '0'");
  return (shardCount ?? "") !== "0";
}

/** `text` with each `${{ x }}` replaced by `context[x]`; any other expression throws. */
function evaluate(text: string, context: Readonly<Record<string, string>>): string {
  return text.replace(/\$\{\{ (.+?) \}\}/g, (_, inner: string) => {
    const value = context[inner];
    if (value === undefined) throw new Error(`expression outside the recipe test: ${inner}`);
    return value;
  });
}

/** The `with:` the job gives `action`, evaluated in `context`. */
function given(job: YamlMap, action: Action, context: Record<string, string> = {}) {
  const step = stepWith(job, "uses", `hearsay-tools/squeal/${action}@v0`);
  const inputs = isMap(step.with) ? step.with : {};
  return Object.fromEntries(
    Object.entries(inputs).map(([key, value]) => [key, evaluate(String(value), context)]),
  );
}

/** A directory with an `npx` that prints its command line instead of installing anything. */
function npx(): string {
  const bin = scratch("npx");
  writeFileSync(join(bin, "npx"), '#!/bin/sh\necho "npx $*"\n');
  chmodSync(join(bin, "npx"), 0o755);
  return bin;
}

describe("the README's recipes with Squeal's actions", () => {
  it("are workflows GitHub can read, linked from Results from CI", () => {
    const { select, full } = workflows();
    checkReferences(jobsOf(select), true);
    checkReferences(jobsOf(full), true);
    expect(README).toContain("(#results-from-ci-with-squeals-actions)");
    // Each action gets only the inputs its contract names, and every required one.
    for (const workflow of [select, full]) {
      for (const { action, step } of actionSteps(workflow)) {
        const given = Object.keys(isMap(step.with) ? step.with : {});
        for (const key of given) expect(ACTIONS[action].inputs, action).toContain(key);
        for (const key of ACTIONS[action].required) expect(given, action).toContain(key);
      }
    }
  });

  it("selects on pull requests: the plan's outputs feed the guard, the matrix and the shards", () => {
    const { select } = workflows();
    expect(Object.keys(map(select.on))).toEqual(["pull_request"]);
    const jobs = jobsOf(select);
    const plan = map(jobs.plan);
    const step = stepWith(plan, "id", "select");
    expect(step.uses).toBe("hearsay-tools/squeal/select@v0");
    expect(map(plan.outputs)).toEqual({
      shard_count: gh("steps.select.outputs.shard_count"),
      matrix: gh("steps.select.outputs.matrix"),
    });
    expect(map(stepWith(plan, "uses", "actions/checkout@v4").with)["fetch-depth"]).toBe("0");
    const vitest = map(jobs.vitest);
    expect(vitest.needs).toBe("plan");
    expect(vitest.if).toBe("needs.plan.outputs.shard_count != '0'");
    expect(map(vitest.strategy).matrix).toBe(gh("fromJSON(needs.plan.outputs.matrix)"));
    // The shard is the matrix's number alone: record reads N from the uploaded plan.
    const record = map(stepWith(vitest, "uses", "hearsay-tools/squeal/record@v0").with);
    expect(record).toEqual({ shard: gh("matrix.shard"), command: "npx vitest run" });
    // The actions hand the plan on; the workflow moves no artifact and writes nothing.
    const all = strings(select).join("\n");
    expect(all).not.toMatch(/upload-artifact|download-artifact|squeal ci |contents: write/);
    expect(actionSteps(select).map((s) => s.action)).toEqual(["select", "record"]);
  });

  it("has a required check that passes only on success or a zero-shard plan's skipped shards", () => {
    const jobs = jobsOf(workflows().select);
    const tests = map(jobs.tests);
    expect(tests.if).toBe("always()");
    const others = Object.keys(jobs).filter((name) => name !== "tests");
    expect([...(list(tests.needs) as string[])].sort()).toEqual(others.sort());
    const [step] = stepsOf(tests);
    expect(map(step?.env)).toEqual({
      PLAN: gh("needs.plan.result"),
      VITEST: gh("needs.vitest.result"),
      SHARDS: gh("needs.plan.outputs.shard_count"),
    });
    const run = (PLAN: string, VITEST: string, SHARDS: string) =>
      bash(String(step?.run), { PLAN, VITEST, SHARDS }).status;
    expect(run("success", "success", "4")).toBe(0);
    expect(run("success", "skipped", "0")).toBe(0);
    // A skipped matrix on any other plan, or on a missing output, is a failure.
    expect(run("success", "skipped", "4")).not.toBe(0);
    expect(run("success", "skipped", "")).not.toBe(0);
    expect(run("success", "failure", "4")).not.toBe(0);
    expect(run("success", "cancelled", "4")).not.toBe(0);
    expect(run("failure", "skipped", "")).not.toBe(0);
  });

  it("hands select's plan to every matrix shard's record, which splits it by the plan's N", () => {
    const jobs = jobsOf(workflows().select);
    const plan = map(jobs.plan);
    const vitest = map(jobs.vitest);
    const artifacts: Artifacts = {};
    const event = { name: "pull_request", attempt: "2" };
    // Outside a git worktree there is no export: Squeal's real ci select plans everything.
    const selected = runAction("select", {
      at: REPOSITORY,
      inputs: given(plan, "select"),
      event,
      artifacts,
    });
    expect(selected.code, selected.stderr).toBe(0);
    const context = Object.fromEntries(
      Object.entries(selected.outputs).map(([k, v]) => [`steps.select.outputs.${k}`, v]),
    );
    const outputs = Object.fromEntries(
      Object.entries(map(plan.outputs)).map(([k, v]) => [k, evaluate(String(v), context)]),
    );
    expect(outputs).toEqual({ shard_count: "4", matrix: '{"shard":[1,2,3,4]}' });
    expect(selected.outputs).toMatchObject({ full: "true", selected_count: "0" });
    expect(guardRuns(String(vitest.if), outputs.shard_count)).toBe(true);
    expect(Object.keys(artifacts)).toEqual(["squeal-select-2"]);

    const { dir } = repository();
    // fromJSON of the plan job's output: the matrix GitHub expands into jobs.
    const matrix = evaluate(String(map(vitest.strategy).matrix), {
      "fromJSON(needs.plan.outputs.matrix)": outputs.matrix ?? "",
    });
    for (const shard of (JSON.parse(matrix) as { shard: number[] }).shard) {
      const recorded = runAction("record", {
        workspace: dir,
        inputs: given(vitest, "record", { "matrix.shard": String(shard) }),
        event,
        artifacts,
        env: { PATH: `${npx()}:${NODE_PATH}` },
      });
      expect(recorded.code, recorded.stderr).toBe(0);
      expect(recorded.stderr).not.toContain("::warning");
      expect(recorded.steps["Run the command"]?.stdout).toBe("npx vitest run\n");
      const file = join(recorded.downloads[0]?.path ?? "", "plan.json");
      expect(readFileSync(file, "utf8")).toBe(artifacts["squeal-select-2"]?.["plan.json"]);
      expect(recorded.calls).toEqual([
        [
          "ci",
          "record",
          "--out",
          recorded.steps.prepare?.outputs.parts,
          "--select",
          file,
          "--shard",
          `${shard}/4`,
          "--",
          ...["bash", "-eo", "pipefail", "-c", "npx vitest run"],
        ],
      ]);
      expect(recorded.uploads.map((u) => u.name)).toEqual([`squeal-selected-2-${shard}`]);
    }
    // Only an explicit 0 skips; a missing output runs the matrix, which then fails.
    expect(guardRuns(String(vitest.if), "0")).toBe(false);
    expect(guardRuns(String(vitest.if), undefined)).toBe(true);
  });

  it("records main in full, exports read-only and publishes from the only write-enabled job", () => {
    const { full } = workflows();
    expect(Object.keys(map(full.on))).toEqual(["push"]);
    expect(map(map(full.on).push).branches).toEqual(["main"]);
    expect(full.permissions).toEqual({ contents: "read" });
    const jobs = jobsOf(full);
    expect(actionSteps(full).map((s) => `${s.job}:${s.action}`)).toEqual([
      "test:record",
      "squeal-export:export",
      "squeal-publish:publish",
    ]);
    // Full recording: no shard, no plan.
    const record = map(stepWith(map(jobs.test), "uses", "hearsay-tools/squeal/record@v0").with);
    expect(record).toEqual({ command: "npx vitest run" });
    expect(map(jobs["squeal-export"]).needs).toBe("test");
    expect(map(jobs["squeal-publish"]).needs).toBe("squeal-export");
    const writers = Object.entries(jobs).filter(([, job]) =>
      strings(map(job).permissions).includes("write"),
    );
    expect(writers.map(([name]) => name)).toEqual(["squeal-publish"]);
    expect(map(jobs["squeal-publish"]).permissions).toEqual({ contents: "write" });
    // Export runs the project's install without credentials; publish installs nothing.
    const exported = map(jobs["squeal-export"]);
    expect(stepsOf(exported).some((s) => s.run === "npm ci")).toBe(true);
    const exportCheckout = map(stepWith(exported, "uses", "actions/checkout@v4").with);
    expect(exportCheckout["persist-credentials"]).toBe("false");
    const publish = map(jobs["squeal-publish"]);
    expect(stepsOf(publish).filter((s) => s.run !== undefined)).toEqual([]);
    const publishCheckout = map(stepWith(publish, "uses", "actions/checkout@v4").with);
    expect(publishCheckout).toEqual({ "fetch-depth": "0" });
    // No token plumbing: the publish action uses the checkout's own credentials.
    expect(strings(full).join("\n")).not.toMatch(/token|secrets\.|GIT_CONFIG|squeal ci /i);
  });

  it("hands main's full record through export to publish, in this run attempt only", () => {
    const { full } = workflows();
    const jobs = jobsOf(full);
    const { dir, head } = repository();
    const artifacts: Artifacts = {};
    const push = { name: "push", ref: "refs/heads/main", sha: head, defaultBranch: "main" };
    const event = { ...push, attempt: "3" };
    const recorded = runAction("record", {
      workspace: dir,
      inputs: given(map(jobs.test), "record"),
      event,
      artifacts,
      env: { PATH: `${npx()}:${NODE_PATH}` },
    });
    expect(recorded.code, recorded.stderr).toBe(0);
    expect(recorded.calls[0]).not.toContain("--shard");
    // An earlier attempt's export never reaches publish.
    artifacts["squeal-results-2"] = { "squeal-results.json.gz": "stale" };
    const exported = runAction("export", {
      workspace: dir,
      inputs: given(map(jobs["squeal-export"]), "export"),
      event,
      artifacts,
    });
    expect(exported.code, exported.stderr).toBe(0);
    expect(exported.uploads.map((u) => [u.name, u.files])).toEqual([
      ["squeal-results-3", { "squeal-results.json.gz": "part-1.json" }],
    ]);
    const published = runAction("publish", {
      workspace: dir,
      inputs: given(map(jobs["squeal-publish"]), "publish"),
      event,
      artifacts,
    });
    expect(published.code, published.stderr).toBe(0);
    const file = join(published.downloads[0]?.path ?? "", "squeal-results.json.gz");
    expect(published.calls).toEqual([["ci", "publish", file, "--keep", "100"]]);
    expect(readFileSync(file, "utf8")).toBe("part-1.json");
    expect(published.stderr).not.toContain("::warning");
  });
});

describe("the recipes against the actions' metadata", () => {
  it("declares every input the recipes give, the outputs they read, and no token input", () => {
    for (const action of Object.keys(ACTIONS) as Action[]) {
      const declared = metadata(action).action;
      const inputs = declared.inputs == null ? {} : map(declared.inputs);
      const outputs = declared.outputs == null ? {} : map(declared.outputs);
      expect(Object.keys(inputs).sort(), action).toEqual([...ACTIONS[action].inputs].sort());
      expect(Object.keys(outputs).sort(), action).toEqual([...ACTIONS[action].outputs].sort());
      for (const [key, value] of Object.entries(inputs)) {
        const required = map(value).required === "true" && map(value).default === undefined;
        expect({ action, key, required }).toEqual({
          action,
          key,
          required: (ACTIONS[action].required as readonly string[]).includes(key),
        });
      }
      expect(Object.keys(inputs).join(" ")).not.toMatch(/token|secret/i);
    }
  });
});
