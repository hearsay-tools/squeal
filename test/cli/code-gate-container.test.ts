import {
  accessSync,
  constants,
  existsSync,
  mkdtempSync,
  readdirSync,
  realpathSync,
  rmSync,
  symlinkSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { GateReport } from "../../src/core/code/gate/report.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { FixtureRepo } from "../daemon/helpers.js";
import { git } from "../hash/git-repo.js";
import { edit, ownHomeAndTmp, repo, SLOW } from "./code-gate-fixture.js";
import { hasRecord, keepPolicy, keysNow, runIdsAt } from "./code-gate-keep-kit.js";
import { DOUBLED, NODE_BASE, runMoments } from "./code-gate-moments-kit.js";

/*
 * Spec 020 and 027 D4/D7 (row 020-75, step 31a): reproduces what
 * `squeal code --base` does today for a `nodeTest` entry that names a
 * container target: it runs the file on this machine, keeps it at the
 * host's key, and reads neither consent nor docker.
 */

const CONTAINER_POLICY = {
  nodeTest: [{ name: "unit", include: ["test/*.test.mjs"], container: "backend" }],
  containers: { backend: { image: "example:latest" } },
};

const CONTAINER_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": `${JSON.stringify(CONTAINER_POLICY)}\n`,
};

const CONTAINER_KEEP_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": keepPolicy("lookup-only", CONTAINER_POLICY),
};

const MATH_TEST: TestFileRef = { project: "unit", path: "test/math.test.mjs" };

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

function containerBranch(files: Readonly<Record<string, string>> = CONTAINER_BASE): string {
  const root = repo(files);
  git(root, ["checkout", "-q", "-b", "feature"]);
  edit(root, { "src/math.mjs": DOUBLED });
  git(root, ["add", "-A"]);
  git(root, ["commit", "-qm", "feature"]);
  return root;
}

/**
 * Adapts a `code-gate-fixture` repository root to the `FixtureRepo` shape
 * that `code-gate-keep-kit` (`keysNow`, `hasRecord`, `runIdsAt`) expects.
 */
function fixtureView(root: string, env: NodeJS.ProcessEnv = {}): FixtureRepo {
  const realRoot = realpathSync(root);
  return {
    root: realRoot,
    commonDir: realpathSync(join(realRoot, ".git")),
    worktreeId: worktreeIdFor(realRoot),
    runtimeDir: "",
    socketPath: "",
    env,
    cleanup: () => {},
  };
}

function findExecutable(name: string): string {
  for (const dir of (process.env.PATH ?? "").split(delimiter)) {
    if (dir === "") continue;
    const candidate = join(dir, name);
    try {
      accessSync(candidate, constants.X_OK);
      return candidate;
    } catch {
      // Not executable in this PATH entry.
    }
  }
  throw new Error(`could not locate ${name} on PATH`);
}

/** A temp `PATH` directory holding symlinks to `git` and `node`, with no `docker`. */
function pathWithoutDocker(): string {
  const bin = mkdtempSync(join(tmpdir(), "squeal-gate-nodocker-"));
  cleanups.push(() => rmSync(bin, { recursive: true, force: true }));
  symlinkSync(findExecutable("git"), join(bin, "git"));
  symlinkSync(process.execPath, join(bin, "node"));
  return bin;
}

/**
 * Isolates `HOME`, `XDG_CONFIG_HOME` (both an empty temp dir), `TMPDIR`, and
 * `PATH` (no `docker`) in `process.env` until `afterEach`, returning the env
 * to pass through `runMoments`.
 */
function isolatedDockerlessEnv(): NodeJS.ProcessEnv {
  const emptyConfig = mkdtempSync(join(tmpdir(), "squeal-gate-noconsent-"));
  const temp = mkdtempSync(join(tmpdir(), "squeal-gate-tmp-"));
  const bin = pathWithoutDocker();
  const saved = {
    HOME: process.env.HOME,
    XDG_CONFIG_HOME: process.env.XDG_CONFIG_HOME,
    TMPDIR: process.env.TMPDIR,
    PATH: process.env.PATH,
  };
  process.env.HOME = emptyConfig;
  process.env.XDG_CONFIG_HOME = emptyConfig;
  process.env.TMPDIR = temp;
  process.env.PATH = bin;
  cleanups.push(() => {
    for (const [key, value] of Object.entries(saved)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
    rmSync(emptyConfig, { recursive: true, force: true });
    rmSync(temp, { recursive: true, force: true });
  });
  return { HOME: emptyConfig, XDG_CONFIG_HOME: emptyConfig, TMPDIR: temp, PATH: bin };
}

describe("squeal code --base with a container node:test entry (row 020-75)", () => {
  it("today: a container entry's test file runs on this machine", SLOW, async () => {
    ownHomeAndTmp();
    const root = containerBranch();

    const ran = await runMoments(root, ["--base", "main", "--json"]);

    expect(ran.code).toBe(0);
    expect(ran.log).toContain("open node:test:unit");
    expect(ran.log).toContain("run test/math.test.mjs");
    const report = JSON.parse(ran.stdout) as GateReport;
    expect(report.verdict).toBe("pass");
    expect(report.runs).toHaveLength(1);
    const [nodeRun] = report.runs;
    expect(nodeRun?.runner).toBe("node-test");
    expect(nodeRun?.selected).toEqual(["test/math.test.mjs"]);
    expect(nodeRun?.completed).toEqual(["test/math.test.mjs"]);
    expect(nodeRun?.notFinished).toEqual([]);
    expect(nodeRun?.failed).toEqual([]);
    expect(nodeRun?.from).toBeUndefined();
  });

  it("today: it is kept at the host's key", SLOW, async () => {
    ownHomeAndTmp();
    const root = containerBranch(CONTAINER_KEEP_BASE);

    const ran = await runMoments(root, ["--base", "main", "--json"]);

    expect(ran.code).toBe(0);
    const view = fixtureView(root);
    const [key] = await keysNow(view, [MATH_TEST]);
    expect(key).toBeTruthy();
    expect(hasRecord(view, key as CheckKey)).toBe(true);
    const ids = runIdsAt(view, key as CheckKey);
    expect(ids).toHaveLength(1);
    expect(ids[0]).toMatch(/^gate-/);
  });

  it("today: no consent file and no docker are read", SLOW, async () => {
    const root = containerBranch();
    const env = isolatedDockerlessEnv();

    expect(readdirSync(env.HOME as string)).toEqual([]);
    expect(existsSync(join(env.PATH as string, "docker"))).toBe(false);

    const ran = await runMoments(root, ["--base", "main", "--json"], { env });

    expect(ran.code).toBe(0);
    expect(ran.log).toContain("open node:test:unit");
    expect(ran.log).toContain("run test/math.test.mjs");
    const report = JSON.parse(ran.stdout) as GateReport;
    expect(report.verdict).toBe("pass");
  });
});
