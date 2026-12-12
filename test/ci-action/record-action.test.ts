import { spawnSync } from "node:child_process";
import { cpSync, existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { type Checkout, checkout, NODE_PATH, REPO, scratch } from "./checkout.js";
import { list, map, type Map as YamlMap } from "./recipes-kit.js";
import { parseYaml } from "./workflow-yaml.js";

/*
 * Spec 018 D46 (row 018-113): `hearsay-tools/squeal/record@v0`. The tests run
 * record/action.yml's own steps in order, as GitHub runs a composite action:
 * its `if:`, `env:` and `with:` expressions resolved, its `run:` under bash,
 * the artifact actions replaced by a store of directories. The CLI is a stub
 * that logs its arguments, writes a part into `--out` and runs the command.
 */

const DOWNLOAD = "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333";
const UPLOAD = "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9";
const ACTION = map(parseYaml(readFileSync(join(REPO, "record/action.yml"), "utf8")));
const STEPS = list(map(ACTION.runs).steps).map(map);

const CLI = `import { spawnSync } from "node:child_process";
import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
const args = process.argv.slice(2);
if (args[0] === "--version") { console.log("9.9.9"); process.exit(0); }
appendFileSync(process.env.STUB_LOG, JSON.stringify(args) + "\\n");
mkdirSync(args[args.indexOf("--out") + 1], { recursive: true });
writeFileSync(args[args.indexOf("--out") + 1] + "/part-1.json", "{}");
const at = args.indexOf("--");
process.exit(spawnSync(args[at + 1], args.slice(at + 2), { stdio: "inherit" }).status ?? 1);
`;

interface Upload {
  readonly name: string;
  readonly files: readonly string[];
  readonly retention: string;
}

interface Run {
  /** The exit code of the step that failed the action, else 0. */
  readonly code: number;
  readonly stdout: string;
  readonly stderr: string;
  /** The stub CLI's argument lists. */
  readonly calls: readonly (readonly string[])[];
  readonly uploads: readonly Upload[];
  /** The `with.name` of each download asked for. */
  readonly downloads: readonly string[];
  readonly outputs: Readonly<Record<string, string>>;
}

interface Job {
  readonly at: Checkout;
  /** The job's workspace: a git repository with one commit. */
  readonly work: string;
  readonly head: string;
  /** Artifacts this run attempt uploaded earlier, by name: directories. */
  readonly artifacts: Record<string, string>;
}

function job(): Job {
  const at = checkout({ cli: CLI });
  cpSync(join(REPO, "record"), join(at.root, "record"), { recursive: true });
  const work = scratch("work");
  const git = (...args: string[]) =>
    spawnSync("git", args, { cwd: work, encoding: "utf8" }).stdout.trim();
  git("init", "-q");
  git("-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "x");
  return { at, work, head: git("rev-parse", "HEAD"), artifacts: {} };
}

/** The plan `squeal ci select --out` writes, with `count` shards at `commit`. */
function planArtifact(j: Job, count: number, commit: string | null, attempt = "7"): void {
  const dir = scratch("plan");
  const shards = Array.from({ length: count }, (_, i) => ({
    index: i + 1,
    count,
    estimatedMs: 0,
    files: [],
  }));
  const plan = { format: "squeal-select/1", to: { commit }, exports: [], full: true, shards };
  writeFileSync(join(dir, "plan.json"), JSON.stringify({ ...plan, reasons: [], projects: [] }));
  j.artifacts[`squeal-select-${attempt}`] = dir;
}

/** The `k=v` lines of workflow file `file`. */
const pairs = (file: string): Record<string, string> =>
  Object.fromEntries(
    readFileSync(file, "utf8")
      .split("\n")
      .filter((line) => line.includes("="))
      .map((line) => [line.slice(0, line.indexOf("=")), line.slice(line.indexOf("=") + 1)]),
  );

/** One run of the composite action: its expression context and what it did. */
class Composite {
  readonly steps: Record<string, Record<string, string>> = {};
  readonly env: Record<string, string> = {};
  readonly temp = scratch("runner-temp");
  failed = 0;
  stdout = "";
  stderr = "";
  readonly uploads: Upload[] = [];
  readonly downloads: string[] = [];

  constructor(
    private readonly j: Job,
    private readonly inputs: Readonly<Record<string, string>>,
    private readonly attempt: string,
    private readonly uploadFails: boolean,
  ) {}

  expr(text: string): string {
    const [head, id = "", , key = ""] = text.trim().split(".");
    if (head === "inputs") {
      return this.inputs[id] ?? String(map(map(ACTION.inputs)[id]).default ?? "");
    }
    if (text.trim() === "github.run_attempt") return this.attempt;
    if (head === "steps") return this.steps[id]?.[key] ?? "";
    throw new Error(`expression outside the tested subset: ${text}`);
  }

  resolve(text: string): string {
    return text.replace(/\$\{\{([^}]*)\}\}/g, (_, e: string) => this.expr(e));
  }

  /** Step `if:`, with GitHub's implicit `success()`; `&&` of `success()` and `x == 'v'`, `x != 'v'`. */
  runs(step: YamlMap): boolean {
    const condition = typeof step.if === "string" ? step.if : "success()";
    const all = condition.includes("success()") ? condition : `success() && ${condition}`;
    return all.split(" && ").every((part) => {
      if (part === "success()") return this.failed === 0;
      const [, left = "", op, right = ""] = /^(\S+) (==|!=) '(.*)'$/.exec(part) ?? [];
      if (op === undefined) throw new Error(`condition outside the tested subset: ${part}`);
      return (this.expr(left) === right) === (op === "==");
    });
  }

  ended(step: YamlMap, code: number): void {
    if (code !== 0 && step["continue-on-error"] !== "true") this.failed = code;
  }

  /** The artifact actions, against the job's store of directories. */
  artifact(step: YamlMap): void {
    const given = step.with === undefined ? {} : map(step.with);
    const arg = (key: string) => this.resolve(String(given[key] ?? ""));
    if (step.uses === DOWNLOAD) {
      this.downloads.push(arg("name"));
      const from = this.j.artifacts[arg("name")];
      if (from === undefined) this.ended(step, 1);
      else cpSync(from, arg("path"), { recursive: true });
      return;
    }
    expect(step.uses).toBe(UPLOAD);
    if (this.uploadFails) this.ended(step, 1);
    const path = arg("path");
    const files = existsSync(path) ? readdirSync(path) : [];
    this.uploads.push({ name: arg("name"), files, retention: arg("retention-days") });
  }

  /** A `run:` step under GitHub's bash, with the workflow files of the checkout. */
  shell(step: YamlMap, first: boolean): void {
    expect(step.shell).toBe("bash");
    const files = this.j.at.files;
    writeFileSync(join(files, "output"), "");
    const own = step.env === undefined ? {} : map(step.env);
    const stepEnv = Object.fromEntries(
      Object.entries(own).map(([k, v]) => [k, this.resolve(String(v))]),
    );
    const args = ["--noprofile", "--norc", "-eo", "pipefail", "-c", String(step.run)];
    const ran = spawnSync("bash", args, {
      cwd: this.j.work,
      encoding: "utf8",
      env: {
        PATH: NODE_PATH,
        GITHUB_ACTION_PATH: join(this.j.at.root, "record"),
        GITHUB_OUTPUT: join(files, "output"),
        GITHUB_ENV: join(files, "env"),
        GITHUB_PATH: join(files, "path"),
        GITHUB_STEP_SUMMARY: join(files, "summary.md"),
        RUNNER_TEMP: this.temp,
        STUB_LOG: join(files, "log"),
        ...this.env,
        ...stepEnv,
      },
    });
    // The setup's own line is not the command's output.
    if (!first) this.stdout += ran.stdout;
    this.stderr += ran.stderr;
    Object.assign(this.env, pairs(join(files, "env")));
    if (typeof step.id === "string") this.steps[step.id] = pairs(join(files, "output"));
    this.ended(step, ran.status ?? 1);
  }
}

/** Runs the action in `j` with `inputs`, as run attempt `attempt` (default 7). */
function record(
  j: Job,
  inputs: Record<string, string>,
  options: { attempt?: string; uploadFails?: boolean } = {},
): Run {
  const files = j.at.files;
  for (const name of ["log", "output", "env"]) writeFileSync(join(files, name), "");
  const run = new Composite(j, inputs, options.attempt ?? "7", options.uploadFails === true);
  for (const [n, step] of STEPS.entries()) {
    if (!run.runs(step)) continue;
    if (step.uses === undefined) run.shell(step, n === 0);
    else run.artifact(step);
  }
  const calls = readFileSync(join(files, "log"), "utf8")
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => JSON.parse(line) as string[]);
  const { failed: code, stdout, stderr, uploads, downloads } = run;
  return { code, stdout, stderr, calls, uploads, downloads, outputs: run.steps.prepare ?? {} };
}

/** What `ci record` ran after `--`, for `command`. */
const wrapped = (command: string) => ["--", "bash", "-eo", "pipefail", "-c", command];

describe("the record action's metadata", () => {
  it("passes inputs through the environment, pins the artifact actions and runs ../ci", () => {
    for (const step of STEPS) {
      if (typeof step.run === "string") expect(step.run).not.toContain("${{");
    }
    expect(STEPS[0]?.run).toBe('sh "$GITHUB_ACTION_PATH/../ci/setup.sh" || true');
    const uses = STEPS.map((s) => s.uses).filter((u) => u !== undefined);
    expect(uses).toEqual([DOWNLOAD, UPLOAD]);
    for (const step of STEPS.filter((s) => s.uses !== undefined))
      expect(step["continue-on-error"]).toBe("true");
    expect(map(map(ACTION.inputs).command).required).toBe("true");
  });
});

describe("the record action", () => {
  const command = `printf '%s|' "a b" 'c"d' && echo`;

  it("runs the full command once, quoted as one argument, and uploads its parts", () => {
    const j = job();
    const run = record(j, { command });
    expect(run).toMatchObject({ code: 0, stdout: 'a b|c"d|\n', downloads: [] });
    expect(run.calls).toEqual([["ci", "record", "--out", run.outputs.parts, ...wrapped(command)]]);
    expect(run.outputs.parts).toMatch(/\/squeal-record-[^/]+\/parts$/);
    expect(run.uploads).toEqual([
      { name: "squeal-parts-7-1", files: ["part-1.json"], retention: "1" },
    ]);
    // Each invocation has a fresh directory.
    expect(record(j, { command }).outputs.parts).not.toBe(run.outputs.parts);
  });

  it("keeps the command's exit code and pipefail, and uploads nothing for a failure", () => {
    const j = job();
    expect(record(j, { command: "exit 3" })).toMatchObject({ code: 3, uploads: [] });
    const piped = record(j, { command: "false | true; echo after" });
    expect(piped).toMatchObject({ stdout: "", uploads: [] });
    expect(piped.code).not.toBe(0);
  });

  it("stays green when the upload of a passing command fails", () => {
    const run = record(job(), { command: "true" }, { uploadFails: true });
    expect(run.code).toBe(0);
  });

  it("labels a command that splits itself with i/N, without a plan", () => {
    const run = record(job(), { command: "true", shard: "2/3" });
    expect(run).toMatchObject({ code: 0, downloads: [] });
    expect(run.calls).toEqual([
      ["ci", "record", "--out", run.outputs.parts, "--shard", "2/3", ...wrapped("true")],
    ]);
    expect(run.uploads.map((u) => u.name)).toEqual(["squeal-parts-7-2"]);
  });

  it("runs shard i of this run attempt's plan, at this commit, with N from the plan", () => {
    const j = job();
    planArtifact(j, 3, j.head);
    const run = record(j, { command: "true", shard: "2" });
    expect(run).toMatchObject({ code: 0, downloads: ["squeal-select-7"], stderr: "" });
    const plan = join(run.outputs.plan as string, "plan.json");
    expect(run.calls).toEqual([
      [
        "ci",
        "record",
        "--out",
        run.outputs.parts,
        "--select",
        plan,
        "--shard",
        "2/3",
        ...wrapped("true"),
      ],
    ]);
    expect(run.uploads.map((u) => u.name)).toEqual(["squeal-selected-7-2"]);
    // D42's fallback plan names no commit: it is this run's full plan, split by D39.
    const fallback = job();
    planArtifact(fallback, 4, null);
    expect(record(fallback, { command: "true", shard: "1" }).calls[0]).toContain("1/4");
  });

  it.each([
    ["lost", (j: Job) => planArtifact(j, 3, j.head, "6"), "no readable plan"],
    [
      "unreadable",
      (j: Job) => {
        planArtifact(j, 3, j.head);
        writeFileSync(join(j.artifacts["squeal-select-7"] as string, "plan.json"), "{");
      },
      "no readable plan",
    ],
    ["stale", (j: Job) => planArtifact(j, 3, "0".repeat(40)), `for commit ${"0".repeat(40)}`],
  ])("warns and runs the whole command unfiltered when the plan is %s", (_, make, why) => {
    const j = job();
    make(j);
    const run = record(j, { command: "echo ran; exit 4", shard: "2" });
    expect(run).toMatchObject({ code: 4, stdout: "ran\n", uploads: [] });
    expect(run.stderr).toContain(`::warning title=Squeal::`);
    expect(run.stderr).toContain(why);
    expect(run.calls).toEqual([
      ["ci", "record", "--out", run.outputs.parts, ...wrapped("echo ran; exit 4")],
    ]);
    // A passing fallback still uploads as selected parts, never export's input.
    expect(record(j, { command: "true", shard: "2" }).uploads.map((u) => u.name)).toEqual([
      "squeal-selected-7-2",
    ]);
  });

  it.each(["0", "01", "x", "1/0", "3/2", "1/2/3", "/2", "2/", " 1", "-1"])(
    "rejects shard %j before the command runs",
    (shard) => {
      const run = record(job(), { command: "echo ran", shard });
      expect(run).toMatchObject({ code: 2, stdout: "", calls: [], uploads: [] });
      expect(run.stderr).toContain("::error title=Squeal::");
    },
  );

  it("rejects a shard past the plan's count, and an empty command", () => {
    const j = job();
    planArtifact(j, 3, j.head);
    const past = record(j, { command: "echo ran", shard: "4" });
    expect(past).toMatchObject({ code: 2, stdout: "", calls: [], uploads: [] });
    expect(past.stderr).toContain("has 3 shards");
    expect(record(j, { command: "" })).toMatchObject({ code: 2, calls: [] });
  });
});
