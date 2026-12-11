import { describe, expect, it } from "vitest";
import { DEFAULT_POLICY } from "../src/core/types/policy.js";

describe("core types", () => {
  it("exposes the policy defaults from spec 001 D11", () => {
    expect(DEFAULT_POLICY).toEqual({
      interrupt: { onRegression: true },
      stop: {
        blockOnKnownFailures: false,
        requireFullSuite: false,
        waitMs: 0,
        requireSlowSuite: false,
        slowWaitMs: 120_000,
        maxHolds: 1,
      },
      checks: [],
      testCommand: { denyWhenCurrent: false },
      baseline: { onStart: "lookup-only" },
      inputs: [],
      runtimeFiles: [],
      observe: { runtimeInputs: true },
      env: { allowlist: [] },
      runner: {
        tierSize: 4,
        backlogTierSize: 200,
        timeoutMs: 600_000,
        hostIdleMinutes: null,
        nice: 10,
      },
      nodeTest: [],
      pytest: [],
      jest: [],
      containers: {},
      vitest: { excludeProjects: [], exclude: [] },
      slow: {
        include: [],
        maxWorkers: 2,
        maxLoadPerCpu: 1,
        maxDeferMs: 600_000,
        maxParallel: 4,
        rank: "tokens",
        trigger: "continuous",
        quietMs: 3_000,
      },
      delivery: { uncoveredEdits: true },
      daemon: { idleExitMinutes: 60, unusedExitMinutes: 30 },
      store: { retentionDays: 7, maxSizeMb: null },
      // Spec 015 D1.
      // Complexity, coverage and both coverage checks default on.
      complexity: {
        enabled: true,
        threshold: 20,
        include: ["**/*.{ts,tsx,mts,cts,js,jsx,mjs,cjs,py}"],
        exclude: ["**/dist/**", "**/build/**", "**/vendor/**", "**/*.min.js"],
        maxFileBytes: 524_288,
        blocking: false,
      },
      coverage: { enabled: true, untested: true, exclude: [], children: false },
      crap: { enabled: true, threshold: 30 },
      // Spec 017 D1; its keys' own tests are test/lint/policy.test.ts.
      lint: {
        enabled: false,
        include: ["**"],
        exclude: [],
        blocking: false,
        tools: ["eslint", "oxlint"],
      },
      // Spec 020 D14; its key's own tests are test/code/gate/policy.test.ts.
      gate: { groups: null },
      // Spec 018 D41; its key's own tests are test/ci/proof-policy.test.ts.
      ci: { proof: { ignore: [] } },
      // Spec 018 D14; its key's own tests are test/shared/policy.test.ts.
      shared: { ref: null, lookAgain: { everySeconds: 30, forSeconds: 600 } },
      // Spec 018 D18; its key's own tests are test/node-pin/policy.test.ts.
      node: "project",
      // Spec 021 D9, D19 (rows 021-13, 021-23); the keys' own tests are test/runner-host/remote/policy.test.ts.
      requires: { commands: [] },
      remote: {
        allowed: true,
        needsRepository: [],
        alwaysLocal: [],
        ignoredInputs: "here",
        setup: null,
      },
    });
  });
});
