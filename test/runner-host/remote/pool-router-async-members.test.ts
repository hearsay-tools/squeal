import { describe, expect, it } from "vitest";
import { ASYNC, type AsyncRunnerMember } from "../../../src/core/runner-host/remote/pool-router.js";

describe("pool-router ASYNC members", () => {
  it("lists the twelve async RunnerAdapter members", () => {
    expect([...ASYNC].sort()).toEqual([
      "affected",
      "close",
      "closure",
      "enumerate",
      "environment",
      "globalSetups",
      "invalidate",
      "invalidateIfLive",
      "recheck",
      "releaseLane",
      "run",
      "testFiles",
    ]);
  });

  it("rejects missing or non-async RunnerAdapter members at compile time", () => {
    const complete = {
      invalidate: true,
      invalidateIfLive: true,
      recheck: true,
      affected: true,
      closure: true,
      enumerate: true,
      testFiles: true,
      globalSetups: true,
      environment: true,
      run: true,
      releaseLane: true,
      close: true,
    } satisfies Record<AsyncRunnerMember, true>;

    const missingRequired = {
      invalidate: true,
      invalidateIfLive: true,
      recheck: true,
      affected: true,
      closure: true,
      enumerate: true,
      testFiles: true,
      globalSetups: true,
      environment: true,
      run: true,
      releaseLane: true,
      // @ts-expect-error: omitting required async member `close` does not satisfy Record<AsyncRunnerMember, true>
    } satisfies Record<AsyncRunnerMember, true>;

    const missingOptional = {
      invalidate: true,
      invalidateIfLive: true,
      affected: true,
      closure: true,
      enumerate: true,
      testFiles: true,
      globalSetups: true,
      environment: true,
      run: true,
      releaseLane: true,
      close: true,
      // @ts-expect-error: omitting optional async member `recheck` does not satisfy Record<AsyncRunnerMember, true>
    } satisfies Record<AsyncRunnerMember, true>;

    const withNonAsync = {
      invalidate: true,
      invalidateIfLive: true,
      recheck: true,
      affected: true,
      closure: true,
      enumerate: true,
      testFiles: true,
      globalSetups: true,
      environment: true,
      run: true,
      releaseLane: true,
      close: true,
      // @ts-expect-error: non-async RunnerAdapter member `traits` does not satisfy Record<AsyncRunnerMember, true>
      traits: true,
    } satisfies Record<AsyncRunnerMember, true>;

    expect([complete, missingRequired, missingOptional, withNonAsync]).toHaveLength(4);
  });
});
