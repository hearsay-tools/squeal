import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { NODE_PATH, REPO, scratch } from "./checkout.js";
import {
  bash,
  checkReferences,
  gh,
  jobsOf,
  list,
  map,
  stepsOf,
  stepWith,
  strings,
  stubSqueal,
  workflows,
} from "./recipes-kit.js";

/*
 * Spec 018 D42, D38, D40 (row 018-94): the README's pull request recipes in
 * "Results from CI": selection with an empty-matrix guard and a
 * required-check aggregator, and opt-in carry-forward through a pull
 * request's cache. Each workflow is parsed and its references checked as
 * actionlint would; the scripts run under the shell GitHub gives them.
 */

describe("the README's CI recipes", () => {
  it("are workflows GitHub can read, with every reference resolved", () => {
    const { setup, select, carry, proof } = workflows();
    checkReferences(jobsOf(setup), true);
    checkReferences(jobsOf(select), true);
    // The other two change the selection recipe and show only the jobs they touch.
    checkReferences(jobsOf(carry), false);
    checkReferences(jobsOf(proof), false);
  });

  it("guards the matrix against an empty plan and reads the planner's manifest", () => {
    const jobs = jobsOf(workflows().select);
    expect(map(workflows().select.on)).toHaveProperty("pull_request");
    const plan = map(jobs.plan);
    expect(map(plan.outputs)).toMatchObject({
      shard_count: gh("steps.select.outputs.shard_count"),
      matrix: gh("steps.select.outputs.matrix"),
    });
    const select = stepWith(plan, "id", "select");
    expect(select.run).toMatch(
      /^mkdir -p "\$RUNNER_TEMP\/squeal-select"\nsqueal ci select --runner vitest .*--out "\$RUNNER_TEMP\/squeal-select\/plan\.json" --github-output\n$/,
    );
    const vitest = map(jobs.vitest);
    expect(vitest.needs).toBe("plan");
    expect(vitest.if).toBe("needs.plan.outputs.shard_count != '0'");
    expect(map(vitest.strategy).matrix).toBe(gh("fromJSON(needs.plan.outputs.matrix)"));
    const record = stepsOf(vitest).find((s) => String(s.run).startsWith("squeal ci record"));
    expect(record?.run).toMatch(
      /--select "\$RUNNER_TEMP\/squeal-select\/plan\.json" --shard \$\{\{ matrix\.shard \}\}\/\$\{\{ needs\.plan\.outputs\.shard_count \}\} .* -- npx vitest run$/,
    );
    // The plan the shards read is the one the plan job uploaded.
    const upload = stepWith(plan, "uses", "actions/upload-artifact@v4");
    const download = stepWith(vitest, "uses", "actions/download-artifact@v4");
    expect(map(download.with).name).toBe(map(upload.with).name);
    // node:test runs its whole command unless the plan says it is not full.
    const nodeSteps = stepsOf(map(jobs["node-test"]));
    expect(nodeSteps.map((s) => s.if ?? null).filter(Boolean)).toEqual([
      "steps.select.outputs.full != 'false'",
      "steps.select.outputs.full == 'false'",
    ]);
    expect(String(nodeSteps.at(-1)?.run)).toMatch(
      /^xargs -0 -r squeal ci record .* < "\$RUNNER_TEMP\/node-tests"$/,
    );
  });

  it("has an aggregator that passes only on success or an empty plan's skipped shards", () => {
    const jobs = jobsOf(workflows().select);
    const tests = map(jobs.tests);
    expect(tests.if).toBe("always()");
    const others = Object.keys(jobs).filter((name) => name !== "tests");
    expect([...(list(tests.needs) as string[])].sort()).toEqual(others.sort());
    const [step] = stepsOf(tests);
    const env = map(step?.env);
    expect(env).toEqual({
      PLAN: gh("needs.plan.result"),
      VITEST: gh("needs.vitest.result"),
      NODE_TEST: gh("needs.node-test.result"),
      SHARDS: gh("needs.plan.outputs.shard_count"),
    });
    const run = (PLAN: string, VITEST: string, NODE_TEST: string, SHARDS: string) =>
      bash(String(step?.run), { PLAN, VITEST, NODE_TEST, SHARDS }).status;
    expect(run("success", "success", "success", "3")).toBe(0);
    expect(run("success", "skipped", "success", "0")).toBe(0);
    expect(run("success", "skipped", "success", "2")).not.toBe(0);
    expect(run("success", "skipped", "success", "")).not.toBe(0);
    expect(run("success", "failure", "success", "2")).not.toBe(0);
    expect(run("success", "cancelled", "success", "2")).not.toBe(0);
    expect(run("success", "success", "failure", "2")).not.toBe(0);
    expect(run("failure", "skipped", "success", "")).not.toBe(0);
  });

  it("plans with every output key the matrix needs, from Squeal or its fallback", () => {
    const plan = map(jobsOf(workflows().select).plan);
    const line = String(stepWith(plan, "id", "select").run);
    for (const floor of [null, "999.0"]) {
      const dir = scratch("plan-step");
      const output = join(dir, "output");
      writeFileSync(output, "");
      let bin = join(REPO, "ci/bin");
      if (floor !== null) {
        // A checkout of the action whose Node floor this Node is below: the pass-through.
        const root = scratch("old-node");
        execFileSync("cp", ["-r", join(REPO, "ci"), join(root, "ci")]);
        writeFileSync(
          join(root, "package.json"),
          JSON.stringify({ engines: { node: `>=${floor}` } }),
        );
        bin = join(root, "ci/bin");
      }
      // Outside a git worktree, Squeal plans everything.
      const ran = bash(
        line,
        {
          PATH: `${bin}:${NODE_PATH}`,
          RUNNER_TEMP: dir,
          GITHUB_OUTPUT: output,
          HOME: dir,
        },
        dir,
      );
      expect({ floor, code: ran.status }).toEqual({ floor, code: 0 });
      const keys = Object.fromEntries(
        readFileSync(output, "utf8")
          .split("\n")
          .filter(Boolean)
          .map((l) => [l.slice(0, l.indexOf("=")), l.slice(l.indexOf("=") + 1)]),
      );
      expect(Object.keys(keys).sort()).toEqual(
        ["export_commits", "full", "matrix", "selected_count", "shard_count"].sort(),
      );
      expect(keys.full).toBe("true");
      const count = Number(keys.shard_count);
      expect(count).toBeGreaterThanOrEqual(1);
      expect(JSON.parse(keys.matrix ?? "")).toEqual({
        shard: Array.from({ length: count }, (_, i) => i + 1),
      });
      const manifest = JSON.parse(readFileSync(join(dir, "squeal-select/plan.json"), "utf8"));
      expect(manifest).toMatchObject({ format: "squeal-select/1", full: true });
      expect(manifest.shards).toHaveLength(count);
    }
  });

  it("carries forward through the pull request's cache, never through a results ref", () => {
    const jobs = jobsOf(workflows().carry);
    const plan = map(jobs.plan);
    const restore = stepWith(plan, "uses", "actions/cache/restore@v4");
    const save = stepWith(map(jobs["squeal-carry"]), "uses", "actions/cache/save@v4");
    const key = `squeal-pr-${gh("github.event.number")}-${gh("github.run_id")}-${gh("github.run_attempt")}`;
    expect(map(restore.with)).toEqual({
      path: `${gh("runner.temp")}/squeal-pr`,
      key,
      "restore-keys": `squeal-pr-${gh("github.event.number")}-`,
    });
    expect(map(save.with)).toEqual({ path: `${gh("runner.temp")}/squeal-pr`, key });
    expect(save.if).toBe("steps.export.outputs.saved == 'true'");
    expect(map(jobs["squeal-carry"]).if).toBe("always() && needs.plan.result == 'success'");
    expect(strings(map(jobs["squeal-carry"])).join("\n")).not.toContain("squeal ci publish");
    const upload = stepWith(map(jobs.vitest), "uses", "actions/upload-artifact@v4");
    expect(upload.if).toBe("always()");

    // The plan step names main's exports and, once there is one, the earlier push's.
    const select = stepWith(plan, "id", "select");
    const bin = stubSqueal();
    for (const earlier of [false, true]) {
      const temp = scratch("carry-plan");
      const args = join(temp, "args");
      if (earlier) {
        mkdirSync(join(temp, "squeal-pr"));
        writeFileSync(join(temp, "squeal-pr/squeal-pr-results.json.gz"), "x");
      }
      const ran = bash(String(select.run), {
        PATH: `${bin}:${NODE_PATH}`,
        RUNNER_TEMP: temp,
        STUB_ARGS: args,
        MAIN_EXPORTS: "aaa,bbb",
      });
      expect(ran.status).toBe(0);
      const carry = earlier ? ["--export", `${temp}/squeal-select/carry.json.gz`] : [];
      expect(readFileSync(args, "utf8").split("\n").slice(0, -2)).toEqual([
        ...["ci", "select", "--runner", "vitest", "--target-seconds", "300", "--max-shards", "4"],
        ...["--out", `${temp}/squeal-select/plan.json`, "--github-output"],
        ...["--export", "aaa", "--export", "bbb", ...carry],
      ]);
    }

    // The export step writes the next push's export with --select, and --carry once there is one.
    const exported = stepWith(map(jobs["squeal-carry"]), "id", "export");
    for (const earlier of [false, true]) {
      const temp = scratch("carry-export");
      const args = join(temp, "args");
      const output = join(temp, "output");
      writeFileSync(output, "");
      mkdirSync(join(temp, "squeal-select"));
      if (earlier) writeFileSync(join(temp, "squeal-select/carry.json.gz"), "x");
      const ran = bash(String(exported.run), {
        PATH: `${bin}:${NODE_PATH}`,
        RUNNER_TEMP: temp,
        STUB_ARGS: args,
        GITHUB_OUTPUT: output,
      });
      expect(ran.status).toBe(0);
      const carry = earlier ? ["--carry", `${temp}/squeal-select/carry.json.gz`] : [];
      expect(readFileSync(args, "utf8").split("\n").slice(0, -2)).toEqual([
        ...["ci", "export", "--select", `${temp}/squeal-select/plan.json`, "--with-input-hashes"],
        ...carry,
        ...[
          "--parts",
          `${temp}/squeal-parts`,
          "--out",
          `${temp}/squeal-pr/squeal-pr-results.json.gz`,
        ],
      ]);
      // The stub wrote no export: nothing to save.
      expect(readFileSync(output, "utf8")).toBe("");
    }
  });
});
