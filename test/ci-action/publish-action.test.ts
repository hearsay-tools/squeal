import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { describe, expect, it } from "vitest";
import { checkout, NODE_PATH, REPO, scratch } from "./checkout.js";
import { parseYaml, type Yaml } from "./workflow-yaml.js";

/*
 * Spec 018 D48 with D45 (row 018-115): `hearsay-tools/squeal/publish@v0`
 * run step by step as GitHub runs a composite action, from its own
 * metadata, in a checkout of Squeal whose CLI is a stub (checkout.ts), so
 * nothing is pushed. The download step is a stub that serves the artifacts
 * a test names. Only the expressions the action uses are evaluated; any
 * other throws, so the test cannot pass an expression it does not read.
 */

type Map = { readonly [key: string]: Yaml };
const map = (v: Yaml | undefined): Map => {
  if (typeof v !== "object" || v === null || Array.isArray(v)) throw new Error("not a mapping");
  return v;
};

const ACTION = map(parseYaml(readFileSync(join(REPO, "publish/action.yml"), "utf8")));
const STEPS = (map(ACTION.runs).steps as Yaml[]).map(map);
const DOWNLOAD = "actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333";
const EXPORT = "squeal-results.json.gz";

interface Event {
  readonly name: string;
  readonly ref?: string;
  readonly sha?: string;
  readonly defaultBranch?: string;
  readonly mergeGroupHead?: string;
  readonly attempt?: string;
}

interface Run {
  readonly code: number | null;
  readonly stderr: string;
  readonly summary: string;
  /** The stub CLI's `ci` calls (setup's `--version` left out). */
  readonly calls: readonly (readonly string[])[];
  /** The artifact names the download step asked for, with the directory it named. */
  readonly downloads: readonly { readonly name: string; readonly path: string }[];
  /** Which steps ran, by name. */
  readonly ran: readonly string[];
}

/** A git checkout with one commit; returns its directory and commit. */
function repository(message = "head"): { dir: string; head: string } {
  const dir = scratch("publish-workspace");
  const git = (...args: string[]) =>
    spawnSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", ...args], {
      cwd: dir,
      encoding: "utf8",
      env: { PATH: NODE_PATH, HOME: dir },
    }).stdout.trim();
  git("init", "-q");
  git("commit", "-q", "--allow-empty", "-m", message);
  return { dir, head: git("rev-parse", "HEAD") };
}

type Steps = Record<string, { outputs: Record<string, string>; outcome: string }>;

/** The expressions publish/action.yml uses, read as GitHub reads them; any other throws. */
function evaluator(event: Event, inputs: Record<string, string>, steps: Steps) {
  const context = (path: string): string => {
    const [head, ...rest] = path.split(".");
    if (head === "inputs" && rest.length === 1) return inputs[rest[0] as string] ?? "";
    if (head === "steps" && rest.length === 3 && rest[1] === "outputs")
      return steps[rest[0] as string]?.outputs[rest[2] as string] ?? "";
    if (head === "steps" && rest.length === 2 && rest[1] === "outcome")
      return steps[rest[0] as string]?.outcome ?? "";
    const github: Record<string, string> = {
      "github.sha": event.sha ?? "",
      "github.event.repository.default_branch": event.defaultBranch ?? "",
      "github.event.merge_group.head_sha": event.mergeGroupHead ?? "",
    };
    if (path in github) return github[path] as string;
    throw new Error(`unread expression ${path}`);
  };
  const expr = (text: string): string =>
    text
      .split(" || ")
      .map((part) => context(part.trim()))
      .find((value) => value !== "") ?? "";
  const value = (text: Yaml | undefined): string => {
    if (typeof text !== "string") throw new Error("not a string");
    return text.replace(/\$\{\{ (.+?) \}\}/g, (_, inner: string) => expr(inner));
  };
  const condition = (text: Yaml | undefined): boolean => {
    if (text === undefined) return true;
    const match = /^(\S+) == '([^']*)'$/.exec(String(text));
    if (match === null) throw new Error(`unread condition ${String(text)}`);
    return context(match[1] as string) === match[2];
  };

  return { value, condition };
}

/** The stub download: writes `files` into `want.path`, or fails when there are none. */
function serve(want: { path: string }, files: Record<string, string> | undefined): string {
  if (files === undefined) return "failure";
  mkdirSync(want.path, { recursive: true });
  for (const [file, body] of Object.entries(files)) writeFileSync(join(want.path, file), body);
  return "success";
}

/**
 * Runs the action for `event` with `inputs`, in `workspace`. `artifacts`
 * maps an artifact's name to its files; the stub download serves those.
 */
function publish(options: {
  event: Event;
  workspace: string;
  inputs?: Record<string, string>;
  artifacts?: Record<string, Record<string, string>>;
  env?: Record<string, string>;
}): Run {
  const at = checkout();
  cpSync(join(REPO, "publish"), join(at.root, "publish"), { recursive: true });
  const temp = scratch("publish-runner-temp");
  const { event } = options;
  const inputs: Record<string, string> = { keep: "100", ...options.inputs };
  const steps: Steps = {};
  const { value, condition } = evaluator(event, inputs, steps);

  const files = at.files;
  const read = (name: string) => readFileSync(join(files, name), "utf8");
  const extra: Record<string, string> = {};
  const downloads: { name: string; path: string }[] = [];
  const ran: string[] = [];
  let stderr = "";
  for (const step of STEPS) {
    if (!condition(step.if)) continue;
    const name = String(step.name);
    ran.push(name);
    const id = typeof step.id === "string" ? step.id : name;
    if (step.uses !== undefined) {
      expect(step.uses).toBe(DOWNLOAD);
      const w = map(step.with);
      const want = { name: value(w.name), path: value(w.path) };
      downloads.push(want);
      const outcome = serve(want, options.artifacts?.[want.name]);
      steps[id] = { outputs: {}, outcome };
      if (outcome === "failure" && step["continue-on-error"] !== "true") break;
      continue;
    }
    writeFileSync(join(files, "output"), "");
    const env: Record<string, string> = {};
    for (const [key, text] of Object.entries(step.env === undefined ? {} : map(step.env)))
      env[key] = value(text);
    const path = read("path").split("\n").filter(Boolean).reverse().join(":");
    const result = spawnSync(
      "bash",
      ["--noprofile", "--norc", "-eo", "pipefail", "-c", String(step.run)],
      {
        cwd: options.workspace,
        encoding: "utf8",
        env: {
          PATH: path === "" ? NODE_PATH : `${path}:${NODE_PATH}`,
          GITHUB_ACTION_PATH: join(at.root, "publish"),
          GITHUB_EVENT_NAME: event.name,
          GITHUB_REF: event.ref ?? "",
          GITHUB_SHA: event.sha ?? "",
          GITHUB_RUN_ATTEMPT: event.attempt ?? "1",
          RUNNER_TEMP: temp,
          GITHUB_STEP_SUMMARY: join(files, "summary.md"),
          GITHUB_PATH: join(files, "path"),
          GITHUB_ENV: join(files, "env"),
          GITHUB_OUTPUT: join(files, "output"),
          STUB_LOG: join(files, "log"),
          ...extra,
          ...options.env,
          ...env,
        },
      },
    );
    stderr += result.stderr;
    const outputs: Record<string, string> = {};
    for (const line of read("output").split("\n").filter(Boolean)) {
      const at = line.indexOf("=");
      outputs[line.slice(0, at)] = line.slice(at + 1);
    }
    for (const line of read("env").split("\n").filter(Boolean)) {
      const at = line.indexOf("=");
      extra[line.slice(0, at)] = line.slice(at + 1);
    }
    steps[id] = { outputs, outcome: result.status === 0 ? "success" : "failure" };
    if (result.status !== 0) {
      return {
        code: result.status,
        stderr,
        summary: read("summary.md"),
        calls: calls(),
        downloads,
        ran,
      };
    }
  }
  return { code: 0, stderr, summary: read("summary.md"), calls: calls(), downloads, ran };

  function calls() {
    return read("log")
      .split("\n")
      .filter(Boolean)
      .map((line) => JSON.parse(line) as string[])
      .filter((args) => args[0] === "ci");
  }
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

  it("keeps the CLI's refusal a warning, fails a usage error, and fails a keep that is not a number before anything", () => {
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

    const keep = publish({
      event: { name: "pull_request" },
      workspace: dir,
      inputs: { keep: "ten" },
      artifacts,
    });
    expect(keep).toMatchObject({ code: 2, downloads: [], calls: [] });
    expect(keep.stderr).toContain('keep must be a whole number, not "ten"');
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
