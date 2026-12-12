import { spawnSync } from "node:child_process";
import { cpSync, existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { type Checkout, checkout, NODE_PATH, REPO, scratch } from "./checkout.js";
import { parseYaml, type Yaml } from "./workflow-yaml.js";

/*
 * Spec 018 D45, row 018-112: `hearsay-tools/squeal/select@v0`. The test
 * reads the action's metadata as GitHub does, then runs its own `run:`
 * lines with the inputs GitHub would put in each step's environment, in a
 * checkout of Squeal with `ci/` and `select/` from this repository. A stub
 * CLI shows the exact invocation; the real `ci/` fallback shows a full plan
 * when Squeal cannot run. Nothing is uploaded: the upload step is checked
 * against the file the plan step names.
 */

const ACTION = parseYaml(readFileSync(join(REPO, "select/action.yml"), "utf8")) as Record<
  string,
  Yaml
>;
const map = (value: Yaml | undefined) => value as Record<string, Yaml>;
const STEPS = map(ACTION.runs).steps as Record<string, Yaml>[];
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

/** A CLI that logs its arguments, appends STUB_GITHUB_OUTPUT, writes STUB_PLAN to `--out=` and exits STUB_EXIT. */
const SELECT_STUB = `import { appendFileSync, writeFileSync } from "node:fs";
const args = process.argv.slice(2);
if (args[0] === "--version") { process.stdout.write("9.9.9\\n"); process.exit(0); }
appendFileSync(process.env.STUB_LOG, JSON.stringify(args) + "\\n");
if (process.env.STUB_GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, process.env.STUB_GITHUB_OUTPUT);
const out = args.find((arg) => arg.startsWith("--out="));
if (out && process.env.STUB_PLAN !== undefined) writeFileSync(out.slice(6), process.env.STUB_PLAN);
process.exit(Number(process.env.STUB_EXIT ?? "0"));
`;

/** A checkout of Squeal with `select/` beside `ci/`. */
function squealAt(cli: string | null = SELECT_STUB, floor?: string): Checkout {
  const at = checkout({ cli, ...(floor === undefined ? {} : { floor }) });
  cpSync(join(REPO, "select"), join(at.root, "select"), { recursive: true });
  return at;
}

/** `${{ inputs.<name> }}` as GitHub evaluates it: the given input, else its default. */
function evaluate(text: string, inputs: Readonly<Record<string, string>>): string {
  return text.replace(/\$\{\{ inputs\.([a-z-]+) \}\}/g, (_, name: string) => {
    const declared = map(ACTION.inputs)[name];
    if (declared === undefined) throw new Error(`undeclared input ${name}`);
    return inputs[name] ?? (map(declared).default as string);
  });
}

interface Planned {
  readonly code: number | null;
  readonly stdout: string;
  readonly calls: readonly string[][];
  readonly outputs: Record<string, string>;
  readonly raw: string;
  readonly temp: string;
}

/** Runs the action's setup and plan steps as a job would; the plan step's outputs. */
function plan(
  at: Checkout,
  inputs: Readonly<Record<string, string>> = {},
  env: Readonly<Record<string, string>> = {},
): Planned {
  const temp = scratch("runner-temp");
  const files = scratch("files");
  const file = (name: string) => join(files, name);
  const base = {
    PATH: NODE_PATH,
    RUNNER_TEMP: temp,
    GITHUB_ACTION_PATH: join(at.root, "select"),
    GITHUB_STEP_SUMMARY: file("summary"),
    GITHUB_PATH: file("path"),
    GITHUB_ENV: file("env"),
    STUB_LOG: file("log"),
  };
  const run = (step: Record<string, Yaml>, output: string) => {
    const stepEnv = Object.fromEntries(
      Object.entries(map(step.env ?? {})).map(([k, v]) => [k, evaluate(v as string, inputs)]),
    );
    return spawnSync("bash", ["-e", "-c", step.run as string], {
      encoding: "utf8",
      env: { ...base, GITHUB_OUTPUT: output, ...stepEnv, ...env },
    });
  };
  for (const name of ["summary", "path", "env", "log", "setup-out", "plan-out"]) {
    spawnSync("touch", [file(name)]);
  }
  expect(run(SETUP, file("setup-out")).status).toBe(0);
  const ran = run(PLAN, file("plan-out"));
  const raw = readFileSync(file("plan-out"), "utf8");
  const outputs: Record<string, string> = {};
  for (const line of raw.split("\n").filter((l) => l !== "")) {
    const at = line.indexOf("=");
    outputs[line.slice(0, at)] = line.slice(at + 1);
  }
  const calls = readFileSync(file("log"), "utf8")
    .split("\n")
    .filter((l) => l !== "")
    .map((l) => JSON.parse(l) as string[]);
  return { code: ran.status, stdout: ran.stdout, calls, outputs, raw, temp };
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
  const file = ran.outputs.plan as string;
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
    // What the upload step's `path` names is the manifest the CLI wrote.
    expect(readFileSync(file, "utf8")).toBe(PLAN_JSON);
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
    const at = squealAt(SELECT_STUB, "999.0");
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
    expect(one.outputs).toMatchObject({ full: "true", shard_count: "1", matrix: '{"shard":[1]}' });
  });

  it("fails a usage error with exit 2 and no outputs", () => {
    // The fallback refuses what the CLI refuses (ci/args.sh).
    const unable = plan(squealAt(SELECT_STUB, "999.0"), { shards: "2", "target-seconds": "300" });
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
      expect({ why, code: ran.code, raw: ran.raw }).toEqual({ why, code: 1, raw: "" });
      expect(ran.stdout).toContain("::error title=Squeal select::");
    }
  });

  it("checks out no second Squeal: the plan step names only its own commit's files", () => {
    for (const name of ["action.yml", "plan.sh"]) {
      const text = readFileSync(join(REPO, "select", name), "utf8");
      expect(text).not.toMatch(/hearsay-tools\/squeal\/ci@|npx|npm (?:i|install)|pnpm /);
    }
    expect(existsSync(join(REPO, "ci/bin/squeal"))).toBe(true);
  });
});
