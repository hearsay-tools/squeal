import { describe, expect, it } from "vitest";
import { createAndAdoptRemote } from "../../../src/core/daemon/runner-assembly/remote.js";
import { healsOnRecovery, storedNotRun } from "../../../src/core/not-run.js";
import { createDaemonRemote } from "../../../src/core/runner-host/remote/daemon-lane.js";
import { recordVerifiedMachine } from "../../../src/core/runner-host/remote/machine-record.js";
import { RunnerGate } from "../../../src/core/scheduler/runner-gate.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { createFakeHost, createFakeRemote } from "./host.js";

/*
 * Row 018-106 (spec 021 D11; review 0.1.800 B1): the daemon's remote wiring
 * asks the scheduler, at each call, for a file's declared inputs as the key
 * of the run it names holds them, which a remote run proves with its
 * closure; nothing before the scheduler is made. The scheduler side is
 * `test/runner-host/remote/declared-selection.test.ts`.
 */

const IMPORTS = { createDaemonRemote, healsOnRecovery, recordVerifiedMachine, storedNotRun };
const A: TestFileRef = { project: "", path: "test/ci-action/a.test.ts" };

describe("the daemon's remote wiring and declared inputs (row 018-106)", () => {
  it("asks the scheduler by the run's id at each call, nothing before it exists", () => {
    const asked: string[] = [];
    let scheduler: {
      declaredInputs: (ref: TestFileRef, runId: string) => readonly string[] | null;
    } | null = null;
    const harness = createFakeHost({ overrides: { scheduler: (() => scheduler) as never } });
    const fake = createFakeRemote();
    createAndAdoptRemote(
      harness.host,
      new RunnerGate(() => DEFAULT_POLICY),
      () => {},
      IMPORTS,
      fake.factory,
    );
    const options = fake.getLastOptions();
    expect(options?.declaredInputs?.(A, "run-1")).toBeNull();
    scheduler = {
      declaredInputs: (ref, runId) => {
        asked.push(`${runId} ${ref.path}`);
        return runId === "run-1" ? ["ci/lib.sh"] : null;
      },
    };
    expect(options?.declaredInputs?.(A, "run-1")).toEqual(["ci/lib.sh"]);
    expect(options?.declaredInputs?.(A, "run-2")).toBeNull();
    expect(asked).toEqual([`run-1 ${A.path}`, `run-2 ${A.path}`]);
  });
});
