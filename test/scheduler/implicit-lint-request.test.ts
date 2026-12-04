import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { isLintStoreOpenFailure, openLintStore } from "../../src/core/lint/store/open.js";
import type { LintTool } from "../../src/core/types/lint.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { type CatchUpFile, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";

/*
 * Row 017-40 (the human, 2026-12-04, option A; coordinator 4cd06d61,
 * request 1c6ccce6): the scheduler's `requestGroup("lint")` takes the
 * implicit lint check, the tools no declared lint group owns, and counts
 * its waiting checks, as for a declared lint group. A declared group named
 * `lint` keeps its meaning; with lint off there is no `lint` to run.
 */

const A = "test/a.test.ts";
const FILES: CatchUpFile[] = [{ path: A, ms: 10, imports: ["src/a.ts"] }];
const X = "src/x.js";
const Y = "src/y.js";

const policyWith = (lint: Partial<Policy["lint"]>, checks: Policy["checks"] = []): Policy => ({
  ...DEFAULT_POLICY,
  ...RUN_MISSING,
  lint: { ...DEFAULT_POLICY.lint, ...lint },
  checks,
});

/** A started scheduler under `policy`, whose lint store has `pending` checks waiting. */
async function started(policy: Policy, pending: readonly [string, LintTool][]) {
  const repo = catchUpRepo(FILES, [X, Y]);
  const side = catchUpSide(repo, repo.main, { files: FILES, hostSlots: 4, policy });
  await side.scheduler.start();
  await side.quiet();
  const store = openLintStore(
    join(repo.main, ".git"),
    { lint: { ...policy.lint, enabled: true } },
    { busyTimeoutMs: 5_000 },
  );
  if (isLintStoreOpenFailure(store)) throw new Error(JSON.stringify(store));
  store.states.upsertMany(
    pending.map(([path, tool]) => ({
      worktreeId: side.worktreeId,
      check: { kind: "lint", path, tool },
      outcome: "pending" as const,
      judged: null,
      stale: false,
      reason: null,
      changedAt: 1,
    })),
  );
  store.close();
  return side;
}

describe("requestGroup for the implicit lint check (017-40)", () => {
  it("counts the waiting checks of the tools no declared group owns", async () => {
    const policy = policyWith({ enabled: true, tools: ["eslint", "oxlint"] }, [
      { name: "fast", lint: ["oxlint"], at: "commit" },
    ]);
    const side = await started(policy, [
      [X, "eslint"],
      [Y, "eslint"],
      [X, "oxlint"],
    ]);
    expect(await side.scheduler.requestGroup("lint")).toMatchObject({ queued: 2 });
  });

  it("a declared group named lint keeps its meaning", async () => {
    const policy = policyWith({ enabled: true, tools: ["eslint", "oxlint"] }, [
      { name: "lint", lint: ["oxlint"], at: "commit" },
    ]);
    const side = await started(policy, [
      [X, "eslint"],
      [Y, "eslint"],
      [X, "oxlint"],
    ]);
    expect(await side.scheduler.requestGroup("lint")).toMatchObject({ queued: 1 });
  });

  it("has no lint group while lint is off", async () => {
    const side = await started(policyWith({ enabled: false, tools: ["eslint"] }), [[X, "eslint"]]);
    expect(await side.scheduler.requestGroup("lint")).toBeNull();
  });
});
