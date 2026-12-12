import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";
import { REPO, scratch } from "./checkout.js";
import {
  type Artifacts,
  DOWNLOAD,
  type Event,
  metadata,
  repository,
  runAction,
} from "./composite.js";
import { map } from "./recipes-kit.js";

/*
 * Spec 018 D48 with D45 (row 018-115): `hearsay-tools/squeal/publish@v0`
 * run step by step as GitHub runs a composite action (composite.ts), from
 * its own metadata, in a checkout of Squeal whose CLI is a stub, so nothing
 * is pushed. The download serves the artifacts a test names. Only the
 * expressions the action uses are evaluated; any other throws, so the test
 * cannot pass an expression it does not read.
 */

const { action: ACTION, steps: STEPS } = metadata("publish");
const EXPORT = "squeal-results.json.gz";

/** Runs the action for `event` with `inputs`, in `workspace`, with the run's `artifacts`. */
function publish(options: {
  event: Event;
  workspace: string;
  inputs?: Record<string, string>;
  artifacts?: Artifacts;
  env?: Record<string, string>;
}) {
  const { event, workspace, inputs, artifacts = {}, env } = options;
  return runAction("publish", {
    event,
    workspace,
    artifacts: { ...artifacts },
    ...(inputs ? { inputs } : {}),
    ...(env ? { env } : {}),
  });
}

const PUBLISHED_NOTHING = /::warning title=Squeal::Squeal publish: .*; published nothing\.\n/;

describe("publish@v0's metadata (D45, D48)", () => {
  it("takes only keep, defaulting to 100, has no outputs and names no credential", () => {
    expect(Object.keys(map(ACTION.inputs))).toEqual(["keep"]);
    expect(map(map(ACTION.inputs).keep).default).toBe("100");
    expect(ACTION.outputs).toBeUndefined();
    const text = readFileSync(join(REPO, "publish/action.yml"), "utf8");
    expect(text).not.toMatch(/token|secret|password|credential\.helper|GIT_CONFIG/i);
  });

  it("guards first, uses the sibling ci/ and pins the download by SHA, with no upload or install", () => {
    expect(STEPS[0]?.id).toBe("guard");
    expect(STEPS.filter((s) => s.uses !== undefined).map((s) => s.uses)).toEqual([DOWNLOAD]);
    expect(STEPS.map((s) => s.run).filter(Boolean)).toEqual([
      'sh "$GITHUB_ACTION_PATH/guard.sh"',
      'sh "$GITHUB_ACTION_PATH/../ci/setup.sh" || true',
      'sh "$GITHUB_ACTION_PATH/run.sh"',
    ]);
    for (const step of STEPS.slice(1))
      expect(step.if).toBe("steps.guard.outputs.publish == 'true'");
    // Inputs reach scripts only through the environment.
    for (const step of STEPS) expect(String(step.run ?? "")).not.toContain("${{");
  });
});

describe("publish@v0 run (D48)", () => {
  it("publishes this attempt's export from a fresh directory on a push to the default branch, forwarding keep", () => {
    const { dir, head } = repository();
    const push = {
      name: "push",
      ref: "refs/heads/trunk",
      sha: head,
      defaultBranch: "trunk",
      attempt: "3",
    };
    const run = publish({
      event: push,
      workspace: dir,
      inputs: { keep: "7" },
      artifacts: {
        "squeal-results-3": { [EXPORT]: "gz" },
        "squeal-results-2": { [EXPORT]: "old" },
      },
    });
    expect(run).toMatchObject({ code: 0, summary: "" });
    expect(run.downloads.map((d) => d.name)).toEqual(["squeal-results-3"]);
    const path = run.downloads[0]?.path as string;
    expect(relative(join(path, ".."), path)).toMatch(/^squeal-publish-/);
    expect(run.calls).toEqual([["ci", "publish", join(path, EXPORT), "--keep", "7"]]);
    expect(run.stderr).not.toContain("::warning");
    // A second invocation gets its own directory.
    const again = publish({
      event: push,
      workspace: dir,
      artifacts: { "squeal-results-3": { [EXPORT]: "gz" } },
    });
    expect(again.calls).toEqual([
      ["ci", "publish", join(again.downloads[0]?.path as string, EXPORT), "--keep", "100"],
    ]);
  });

  it("publishes in a merge group checked out at its head_sha", () => {
    const { dir, head } = repository();
    const run = publish({
      event: {
        name: "merge_group",
        ref: "refs/heads/gh-readonly-queue/main/pr-1",
        sha: "",
        mergeGroupHead: head,
      },
      workspace: dir,
      artifacts: { "squeal-results-1": { [EXPORT]: "gz" } },
    });
    expect(run.code).toBe(0);
    expect(run.calls).toHaveLength(1);
  });

  it.each([
    ["a pull request", { name: "pull_request", ref: "refs/pull/1/merge" }],
    ["pull_request_target", { name: "pull_request_target", ref: "refs/heads/main" }],
    ["a push to another branch", { name: "push", ref: "refs/heads/feature" }],
    ["a tag push", { name: "push", ref: "refs/tags/v1" }],
    [
      "a push that names no default branch",
      { name: "push", ref: "refs/heads/main", defaultBranch: "" },
    ],
    ["a dispatch on the default branch", { name: "workflow_dispatch", ref: "refs/heads/main" }],
  ])("refuses %s before downloading, with a warning and exit 0", (_, event) => {
    const { dir, head } = repository();
    const run = publish({
      event: { defaultBranch: "main", sha: head, ...event },
      workspace: dir,
      artifacts: { "squeal-results-1": { [EXPORT]: "gz" } },
    });
    expect(run.code).toBe(0);
    expect(run.ran).toEqual(["Check the event and the checkout"]);
    expect(run.downloads).toEqual([]);
    expect(run.calls).toEqual([]);
    expect(run.stderr).toMatch(PUBLISHED_NOTHING);
    expect(run.summary).toMatch(/published nothing\./);
  });

  it("refuses a checkout of another commit, or none, before downloading", () => {
    const { dir } = repository();
    const other = repository("other").head;
    const wrong = publish({
      event: { name: "push", ref: "refs/heads/main", defaultBranch: "main", sha: other },
      workspace: dir,
      artifacts: { "squeal-results-1": { [EXPORT]: "gz" } },
    });
    expect(wrong).toMatchObject({ code: 0, downloads: [], calls: [] });
    expect(wrong.stderr).toContain(`not at the event's commit ${other}; published nothing.`);
    const none = publish({
      event: { name: "push", ref: "refs/heads/main", defaultBranch: "main", sha: other },
      workspace: scratch("publish-no-checkout"),
    });
    expect(none).toMatchObject({ code: 0, downloads: [], calls: [] });
    expect(none.stderr).toMatch(PUBLISHED_NOTHING);
  });

  it("warns and calls no publish when this attempt's export is missing or holds no export file", () => {
    const { dir, head } = repository();
    const push = {
      name: "push",
      ref: "refs/heads/main",
      sha: head,
      defaultBranch: "main",
      attempt: "2",
    };
    for (const artifacts of [
      {},
      { "squeal-results-1": { [EXPORT]: "stale" } },
      { "squeal-results-2": { "other.json": "x" } },
    ]) {
      const run = publish({ event: push, workspace: dir, artifacts });
      expect(run.code).toBe(0);
      expect(run.downloads.map((d) => d.name)).toEqual(["squeal-results-2"]);
      expect(run.calls).toEqual([]);
      expect(run.stderr).toMatch(PUBLISHED_NOTHING);
      expect(run.stderr).toContain("no export squeal-results-2");
    }
  });

  it("keeps the CLI's refusal a warning and fails a usage error", () => {
    const { dir, head } = repository();
    const push = { name: "push", ref: "refs/heads/main", sha: head, defaultBranch: "main" };
    const artifacts = { "squeal-results-1": { [EXPORT]: "gz" } };
    const refused = publish({
      event: push,
      workspace: dir,
      artifacts,
      env: { STUB_EXIT: "1", STUB_ERR: "squeal ci publish: no remote; published nothing\n" },
    });
    expect(refused.code).toBe(0);
    expect(refused.calls).toHaveLength(1);
    expect(refused.stderr).toContain(
      "squeal ci publish failed (exit 1): squeal ci publish: no remote; published nothing.",
    );
    expect(refused.stderr).not.toMatch(/::notice|Published/);

    const usage = publish({ event: push, workspace: dir, artifacts, env: { STUB_EXIT: "2" } });
    expect(usage.code).toBe(2);
  });

  it.each(["ten", "0", "01", "-1", ""])("rejects keep=%j before any download", (keep) => {
    const run = publish({
      workspace: repository().dir,
      event: { name: "pull_request" },
      inputs: { keep },
    });
    expect(run).toMatchObject({ code: 2, downloads: [], calls: [] });
    expect(run.stderr).toContain("keep must be a positive integer without leading zeros");
  });

  it("warns and publishes nothing when Squeal cannot run here", () => {
    const { dir, head } = repository();
    const run = publish({
      event: { name: "push", ref: "refs/heads/main", sha: head, defaultBranch: "main" },
      workspace: dir,
      artifacts: { "squeal-results-1": { [EXPORT]: "gz" } },
      env: { SQUEAL_CI_SETUP_FAILED: "broken bundle" },
    });
    expect(run).toMatchObject({ code: 0, calls: [] });
    expect(run.stderr).toContain("squeal ci publish did nothing.");
    expect(existsSync(run.downloads[0]?.path as string)).toBe(true);
    expect(readdirSync(run.downloads[0]?.path as string)).toEqual([EXPORT]);
  });
});
