import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { REPO } from "./checkout.js";
import { type ActionRun, actionCheckout, metadata, runAction } from "./composite.js";
import { map } from "./recipes-kit.js";

/*
 * Spec 018 D45, row 018-112: `hearsay-tools/squeal/select@v0`. The tests
 * read the action's metadata as GitHub does, then run all its steps
 * (composite.ts) in a checkout of Squeal with `ci/` and `select/` from this
 * repository. A stub CLI shows the exact invocation; the real `ci/`
 * fallback shows a full plan when Squeal cannot run. The upload step puts
 * the plan into the run's artifacts, where record@v0 downloads it.
 */

const { action: ACTION, steps: STEPS } = metadata("select");
const stepNamed = (name: string) => {
  const found = STEPS.find((step) => step.name === name);
  if (found === undefined) throw new Error(`no step ${name}`);
  return found;
};
const SETUP = stepNamed("Set up Squeal");
const PLAN = stepNamed("Plan test shards");
const UPLOAD = stepNamed("Upload the plan");

const OUTPUTS = ["matrix", "shard_count", "full", "selected_count", "export_commits"];
const UPLOAD_SHA = "cf430e030ddbb5b0abf93d22962f4752f3646cd9";

/** A checkout of Squeal with `select/` beside `ci/`; `floor` 999.0 makes Squeal unable to run. */
const squealAt = (floor?: string) => actionCheckout("select", floor === undefined ? {} : { floor });

interface Planned extends ActionRun {
  /** The plan step's outputs, and what it wrote to `$GITHUB_OUTPUT`. */
  readonly planned: Readonly<Record<string, string>>;
  readonly raw: string;
}

/** Runs the action as a job would, as run attempt 5. */
function plan(
  at: ReturnType<typeof squealAt>,
  inputs: Readonly<Record<string, string>> = {},
  env: Readonly<Record<string, string>> = {},
): Planned {
  const ran = runAction("select", { at, inputs, env, event: { attempt: "5" } });
  const step = ran.steps.plan;
  return { ...ran, planned: step?.outputs ?? {}, raw: step?.written ?? "" };
}

const lines = (outputs: readonly string[]) => `${outputs.join("\n")}\n`;
const EMPTY = lines([
  "full=false",
  "selected_count=0",
  "shard_count=0",
  'matrix={"shard":[]}',
  "export_commits=abc123",
]);
const SELECTED = lines([
  "full=false",
  "selected_count=7",
  "shard_count=2",
  'matrix={"shard":[1,2]}',
  "export_commits=abc123,def456",
]);
const PLAN_JSON = '{"format":"squeal-select/1"}\n';

/** The plan output's path, under a fresh directory of the runner's temp. */
function planFile(ran: Planned): string {
  const file = ran.planned.plan as string;
  expect(dirname(dirname(file))).toBe(ran.temp);
  expect(file.endsWith("/plan.json")).toBe(true);
  return file;
}

describe("select/action.yml", () => {
  it("declares D45's inputs and returns the plan step's five outputs", () => {
    const inputs = map(ACTION.inputs);
    expect(Object.keys(inputs).sort()).toEqual(
      ["base", "max-shards", "runner", "shards", "target-seconds"].sort(),
    );
    expect(map(inputs.runner).default).toBe("vitest");
    for (const name of ["base", "shards", "target-seconds", "max-shards"]) {
      expect(map(inputs[name]).default).toBe("");
    }
    const outputs = map(ACTION.outputs);
    expect(Object.keys(outputs).sort()).toEqual([...OUTPUTS].sort());
    for (const name of OUTPUTS) {
      expect(map(outputs[name]).value).toBe(`\${{ steps.plan.outputs.${name} }}`);
    }
    expect(map(ACTION.runs).using).toBe("composite");
  });

  it("sets up the sibling ci/ of the same commit and passes inputs only through the environment", () => {
    expect(STEPS.map((step) => step.name)).toEqual([
      "Set up Squeal",
      "Plan test shards",
      "Upload the plan",
    ]);
    expect(SETUP.run).toBe('sh "$GITHUB_ACTION_PATH/../ci/setup.sh" || true');
    expect(PLAN.id).toBe("plan");
    expect(PLAN.run).toBe('sh "$GITHUB_ACTION_PATH/plan.sh"');
    for (const step of [SETUP, PLAN]) {
      expect(step.shell).toBe("bash");
      expect(step.run as string).not.toContain("${{");
    }
    const plan = readFileSync(join(REPO, "select/plan.sh"), "utf8");
    expect(plan).not.toContain("${{");
    expect(plan).toContain("/../ci/bin/squeal");
  });

  it("uploads the plan step's manifest once per attempt, for one day, by pinned SHA", () => {
    expect(UPLOAD.uses).toBe(`actions/upload-artifact@${UPLOAD_SHA}`);
    expect(UPLOAD.with).toEqual({
      name: `squeal-select-\${{ github.run_attempt }}`,
      path: `\${{ steps.plan.outputs.plan }}`,
      "retention-days": "1",
      "if-no-files-found": "error",
    });
    expect(UPLOAD.if).toBeUndefined();
    expect(UPLOAD["continue-on-error"]).toBeUndefined();
  });
});

describe("select's plan step", () => {
  it("runs ci select with the default flags and returns its outputs verbatim", () => {
    const at = squealAt();
    const ran = plan(at, {}, { STUB_GITHUB_OUTPUT: SELECTED, STUB_PLAN: PLAN_JSON });
    expect(ran.code).toBe(0);
    const file = planFile(ran);
    expect(ran.calls).toEqual([
      ["ci", "select", "--runner=vitest", "--github-output", `--out=${file}`],
    ]);
    expect(ran.raw).toBe(`${SELECTED}plan=${file}\n`);
    // The upload step uploads the manifest the CLI wrote, by this attempt.
    expect(readFileSync(file, "utf8")).toBe(PLAN_JSON);
    expect(ran.uploads).toEqual([
      expect.objectContaining({ name: "squeal-select-5", files: { "plan.json": PLAN_JSON } }),
    ]);
    // The action's outputs are the plan step's five, without `plan`.
    expect(ran.outputs).toEqual({
      matrix: '{"shard":[1,2]}',
      shard_count: "2",
      full: "false",
      selected_count: "7",
      export_commits: "abc123,def456",
    });
  });

  it("passes base, fixed and dynamic sharding as the CLI's flags, in a fresh directory each time", () => {
    const at = squealAt();
    const env = { STUB_GITHUB_OUTPUT: SELECTED, STUB_PLAN: PLAN_JSON };
    const fixed = plan(at, { shards: "4", base: "origin/main", runner: "vitest" }, env);
    const dynamic = plan(at, { "target-seconds": "300", "max-shards": "4" }, env);
    expect([fixed.code, dynamic.code]).toEqual([0, 0]);
    expect(fixed.calls[0]).toEqual([
      "ci",
      "select",
      "--runner=vitest",
      "--base=origin/main",
      "--shards=4",
      "--github-output",
      `--out=${planFile(fixed)}`,
    ]);
    expect(dynamic.calls.at(-1)).toEqual([
      "ci",
      "select",
      "--runner=vitest",
      "--target-seconds=300",
      "--max-shards=4",
      "--github-output",
      `--out=${planFile(dynamic)}`,
    ]);
    expect(planFile(fixed)).not.toBe(planFile(dynamic));
  });

  it("returns an explicit empty plan as zero shards", () => {
    const ran = plan(squealAt(), {}, { STUB_GITHUB_OUTPUT: EMPTY, STUB_PLAN: PLAN_JSON });
    expect(ran.code).toBe(0);
    expect(ran.raw).toBe(`${EMPTY}plan=${planFile(ran)}\n`);
  });

  it("returns the fallback's full plan with no named files and a nonzero matrix", () => {
    // Squeal cannot run here: ci/bin/squeal's own fallback plans (D42).
    const at = squealAt("999.0");
    const ran = plan(at, { "target-seconds": "300", "max-shards": "4" });
    expect(ran.code).toBe(0);
    expect(ran.calls).toEqual([]);
    const file = planFile(ran);
    expect(ran.raw).toBe(
      `${lines([
        "full=true",
        "selected_count=0",
        "shard_count=4",
        'matrix={"shard":[1,2,3,4]}',
        "export_commits=",
      ])}plan=${file}\n`,
    );
    const manifest = JSON.parse(readFileSync(file, "utf8")) as { full: boolean; shards: unknown[] };
    expect(manifest.full).toBe(true);
    expect(manifest.shards).toHaveLength(4);
    // With no sharding input, a full plan is one shard, never zero.
    const one = plan(at);
    expect(one.planned).toMatchObject({ full: "true", shard_count: "1", matrix: '{"shard":[1]}' });
  });

  it("fails a usage error with exit 2 and no outputs", () => {
    // The fallback refuses what the CLI refuses (ci/args.sh).
    const unable = plan(squealAt("999.0"), { shards: "2", "target-seconds": "300" });
    expect(unable.code).toBe(2);
    expect(unable.raw).toBe("");
    const stubbed = plan(squealAt(), { shards: "x" }, { STUB_EXIT: "2", STUB_GITHUB_OUTPUT: "" });
    expect(stubbed.code).toBe(2);
    expect(stubbed.raw).toBe("");
  });

  it("never turns missing or broken outputs into an empty plan", () => {
    const at = squealAt();
    const broken: readonly [string, string, string | undefined][] = [
      ["no outputs", "", PLAN_JSON],
      ["no shard_count", SELECTED.replace("shard_count=2\n", ""), PLAN_JSON],
      ["a twice-written key", `${SELECTED}full=true\n`, PLAN_JSON],
      ["a full plan of zero shards", EMPTY.replace("full=false", "full=true"), PLAN_JSON],
      ["an empty matrix for two shards", SELECTED.replace("[1,2]", ""), PLAN_JSON],
      ["a shard count that is not a number", SELECTED.replace("=2\n", "=\n"), PLAN_JSON],
      ["no manifest", SELECTED, undefined],
    ];
    for (const [why, outputs, manifest] of broken) {
      const ran = plan(
        at,
        {},
        {
          STUB_GITHUB_OUTPUT: outputs,
          ...(manifest === undefined ? {} : { STUB_PLAN: manifest }),
        },
      );
      expect({ why, code: ran.code, raw: ran.raw, uploads: ran.uploads }).toEqual({
        why,
        code: 1,
        raw: "",
        uploads: [],
      });
      expect(ran.steps.plan?.stdout).toContain("::error title=Squeal select::");
    }
  });

  it("refuses a matrix that does not list shard_count shards", () => {
    const short = SELECTED.replace("[1,2]", "[1]");
    const ran = plan(squealAt(), {}, { STUB_GITHUB_OUTPUT: short, STUB_PLAN: PLAN_JSON });
    expect({ code: ran.code, raw: ran.raw, uploads: ran.uploads }).toEqual({
      code: 1,
      raw: "",
      uploads: [],
    });
    expect(ran.steps.plan?.stdout).toContain("::error title=Squeal select::");
  });

  it("checks out no second Squeal: the plan step names only its own commit's files", () => {
    for (const name of ["action.yml", "plan.sh"]) {
      const text = readFileSync(join(REPO, "select", name), "utf8");
      expect(text).not.toMatch(/hearsay-tools\/squeal\/ci@|npx|npm (?:i|install)|pnpm /);
    }
    expect(existsSync(join(REPO, "ci/bin/squeal"))).toBe(true);
  });
});
