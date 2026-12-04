import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { type CliIo, main } from "../../src/cli/main.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { isLintStoreOpenFailure, openLintStore } from "../../src/core/lint/store/open.js";
import type { LintOutcome, LintTool } from "../../src/core/types/lint.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { squealRepo } from "../harness/helpers.js";
import { closeFakeDaemons, fakeDaemon, received } from "./fake-daemon.js";

/*
 * Row 017-40 (the human, 2026-12-04, option A): `squeal run lint [--wait]`
 * runs the implicit lint check, the tools no declared lint group owns, as
 * it runs a declared lint group: 0 with no findings, 1 with findings. A
 * declared group named `lint` keeps its meaning.
 */

const saved = { ...process.env };
let runtimeDir: string;

beforeEach(() => {
  runtimeDir = mkdtempSync("/tmp/sq-");
  process.env.XDG_RUNTIME_DIR = runtimeDir;
});

afterEach(() => {
  closeFakeDaemons();
  rmSync(runtimeDir, { recursive: true, force: true });
  process.env = { ...saved };
});

/** A repository with `config` as squeal.config.json and its lint store's states. */
function repo(config: Record<string, unknown>) {
  const r = squealRepo();
  writeFileSync(join(r.root, "squeal.config.json"), JSON.stringify(config));
  const lint = { ...DEFAULT_POLICY.lint, enabled: true };
  const store = openLintStore(r.repo.commonDir, { lint }, { busyTimeoutMs: 5_000 });
  if (isLintStoreOpenFailure(store)) throw new Error(JSON.stringify(store));
  const write = (path: string, outcome: LintOutcome, tool: LintTool = "eslint") =>
    store.states.upsertMany([
      {
        worktreeId: r.worktreeId,
        check: { kind: "lint", path, tool },
        outcome,
        judged: null,
        stale: false,
        reason: null,
        changedAt: 1,
      },
    ]);
  return { ...r, write };
}

const IMPLICIT = { lint: { enabled: true, tools: ["eslint"] } };

const requested = (queued: number) => ({
  ok: true,
  type: "run-group",
  requestId: "g1",
  group: "lint",
  requested: { revision: 3, queued },
  unknown: false,
  error: null,
});

async function run(argv: string[], cwd: string) {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    stdout: (text) => {
      stdout += text;
    },
    stderr: (text) => {
      stderr += text;
    },
    cwd,
  };
  const code = await main(argv, io);
  return { code, stdout, stderr };
}

describe("squeal run lint for the implicit lint check (017-40)", () => {
  it("asks the daemon's run-group for lint and prints what it queued", async () => {
    const r = repo(IMPLICIT);
    await fakeDaemon(socketPathFor(r.worktreeId), { "run-group": [requested(2)] });
    expect(await run(["run", "lint"], r.root)).toEqual({
      code: 0,
      stdout: "Group lint requested at revision 3: 2 lint checks queued; they lint now.\n",
      stderr: "",
    });
    expect(received.filter((q) => q.type !== "ping")).toEqual([
      { type: "run-group", group: "lint" },
    ]);
  });

  it("--wait lints pending files: 1 with findings, 0 when clean", async () => {
    const r = repo(IMPLICIT);
    r.write("src/a.js", "pending");
    r.write("src/b.js", "pass");
    await fakeDaemon(socketPathFor(r.worktreeId), { "run-group": [requested(1), requested(1)] });
    setTimeout(() => r.write("src/a.js", "fail"), 300);
    const failed = await run(["run", "lint", "--wait", "10000"], r.root);
    expect(failed.code).toBe(1);
    expect(failed.stdout.split("\n")[0]).toBe(
      "Group lint completed: lint findings in 1 of 2 files; `squeal lint` lists them",
    );

    r.write("src/a.js", "pending");
    setTimeout(() => r.write("src/a.js", "pass"), 300);
    const clean = await run(["run", "lint", "--wait", "10000"], r.root);
    expect(clean.code).toBe(0);
    expect(clean.stdout.split("\n")[0]).toBe("Group lint completed: no lint findings in 2 files");
  });

  it("counts only the tools no declared lint group owns", async () => {
    const r = repo({
      lint: { enabled: true, tools: ["eslint", "oxlint"] },
      checks: [{ name: "fast-lint", lint: ["oxlint"], at: "commit" }],
    });
    r.write("src/a.js", "pass");
    r.write("src/a.js", "fail", "oxlint");
    await fakeDaemon(socketPathFor(r.worktreeId), { "run-group": [requested(0)] });
    const result = await run(["run", "lint", "--wait", "5000"], r.root);
    expect(result.code).toBe(0);
    expect(result.stdout.split("\n")[0]).toBe("Group lint completed: no lint findings in 1 file");
  });

  it("a declared group named lint keeps its meaning", async () => {
    const r = repo({
      lint: { enabled: true, tools: ["eslint", "oxlint"] },
      checks: [{ name: "lint", lint: ["oxlint"], at: "edit" }],
    });
    // eslint is the tool no declared group owns; the declared `lint` group is oxlint's alone.
    r.write("src/a.js", "fail");
    r.write("src/a.js", "pass", "oxlint");
    await fakeDaemon(socketPathFor(r.worktreeId), { "run-group": [requested(0)] });
    const result = await run(["run", "lint", "--wait", "5000"], r.root);
    expect(result.code).toBe(0);
    expect(result.stdout.split("\n")[0]).toBe("Group lint completed: no lint findings in 1 file");
  });

  it("is a usage error while lint is off, or every tool has a declared group", async () => {
    const off = repo({ lint: { enabled: false } });
    const offRun = await run(["run", "lint", "--wait"], off.root);
    expect(offRun.code).toBe(2);
    expect(offRun.stderr.split("\n")[0]).toBe(
      'squeal run: no group "lint" (lint is off: lint.enabled is false in squeal.config.json); the groups are tests and slow',
    );

    const owned = repo({
      lint: { enabled: true, tools: ["eslint"] },
      checks: [{ name: "style", lint: true, at: "commit" }],
    });
    const ownedRun = await run(["run", "lint"], owned.root);
    expect(ownedRun.code).toBe(2);
    expect(ownedRun.stderr.split("\n")[0]).toBe(
      'squeal run: no group "lint" (every tool in lint.tools belongs to a declared lint group); the groups are style, tests and slow',
    );
    expect(received.filter((q) => q.type !== "ping")).toEqual([]);
  });

  it("takes no --base", async () => {
    const r = repo(IMPLICIT);
    const result = await run(["run", "lint", "--base", "main"], r.root);
    expect(result.code).toBe(2);
    expect(result.stderr.split("\n")[0]).toBe(
      "squeal run: the implicit lint check takes no --base: squeal run lint lints every pending file of it",
    );
  });
});
