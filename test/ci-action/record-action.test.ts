import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
  type Artifacts,
  actionCheckout,
  DOWNLOAD,
  metadata,
  repository,
  runAction,
  UPLOAD,
} from "./composite.js";
import { map } from "./recipes-kit.js";

/*
 * Spec 018 D46 (row 018-113): `hearsay-tools/squeal/record@v0`. The tests run
 * record/action.yml's own steps in order, as GitHub runs a composite action
 * (composite.ts): its `if:`, `env:` and `with:` expressions resolved, its
 * `run:` under bash, the artifact actions replaced by the run's store of
 * artifacts. The CLI is a stub that logs its arguments, writes a part into
 * `--out` and runs the command.
 */

const { action: ACTION, steps: STEPS } = metadata("record");

interface Job {
  readonly at: ReturnType<typeof actionCheckout>;
  /** The job's workspace: a git repository with one commit. */
  readonly work: string;
  readonly head: string;
  /** Artifacts this run attempt uploaded earlier. */
  readonly artifacts: Artifacts;
}

function job(): Job {
  const { dir, head } = repository();
  return { at: actionCheckout("record"), work: dir, head, artifacts: {} };
}

/** The plan `squeal ci select --out` writes, with `count` shards at `commit`. */
function planArtifact(j: Job, count: number, commit: string | null, attempt = "7"): void {
  const shards = Array.from({ length: count }, (_, i) => ({
    index: i + 1,
    count,
    estimatedMs: 0,
    files: [],
  }));
  const plan = { format: "squeal-select/1", to: { commit }, exports: [], full: true, shards };
  j.artifacts[`squeal-select-${attempt}`] = {
    "plan.json": JSON.stringify({ ...plan, reasons: [], projects: [] }),
  };
}

/** Runs the action in `j` with `inputs`, as run attempt `attempt` (default 7). */
function record(
  j: Job,
  inputs: Record<string, string>,
  options: { attempt?: string; uploadFails?: boolean; download?: "fail" | "partial" } = {},
) {
  const { attempt = "7", ...faults } = options;
  // A copy: each call is a job of its own run, so names never collide.
  const artifacts = { ...j.artifacts };
  const run = runAction("record", {
    at: j.at,
    workspace: j.work,
    inputs,
    event: { attempt },
    artifacts,
    ...faults,
  });
  return {
    code: run.code,
    stdout: run.steps["Run the command"]?.stdout ?? "",
    stderr: run.stderr,
    calls: run.calls,
    uploads: run.uploads.map((u) => ({
      name: u.name,
      files: Object.keys(u.files),
      retention: u.with["retention-days"],
    })),
    downloads: run.downloads.map((d) => d.name),
    outputs: run.steps.prepare?.outputs ?? {},
  };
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
    expect(run.downloads).toEqual([]);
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

  const atHead = (j: Job) => planArtifact(j, 3, j.head);
  it.each<[string, (j: Job) => void, string, { download?: "fail" | "partial" }?]>([
    ["lost", (j: Job) => planArtifact(j, 3, j.head, "6"), "no readable plan"],
    ["not downloaded", atHead, "no readable plan", { download: "fail" }],
    // A failed download's leftover file is no plan: the download's outcome decides.
    ["left behind by a failed download", atHead, "no readable plan", { download: "partial" }],
    [
      "unreadable",
      (j: Job) => {
        planArtifact(j, 3, j.head);
        j.artifacts["squeal-select-7"] = { "plan.json": "{" };
      },
      "no readable plan",
    ],
    ["stale", (j: Job) => planArtifact(j, 3, "0".repeat(40)), `for commit ${"0".repeat(40)}`],
  ])("warns and runs the whole command unfiltered when the plan is %s", (_, make, why, faults) => {
    const j = job();
    make(j);
    const run = record(j, { command: "echo ran; exit 4", shard: "2" }, faults);
    expect(run).toMatchObject({ code: 4, stdout: "ran\n", uploads: [] });
    expect(run.stderr).toContain(`::warning title=Squeal::`);
    expect(run.stderr).toContain(why);
    expect(run.calls).toEqual([
      ["ci", "record", "--out", run.outputs.parts, ...wrapped("echo ran; exit 4")],
    ]);
    // A passing fallback still uploads as selected parts, never export's input.
    expect(record(j, { command: "true", shard: "2" }, faults).uploads.map((u) => u.name)).toEqual([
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
