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
 * Row 018-106 (spec 021 D11): the daemon's remote wiring asks the scheduler,
 * at each call, for a file's declared inputs as its key holds them, which a
 * remote run proves with its closure; none before the scheduler is made.
 * A file added under a glob is proven once the key includes it.
 */

const IMPORTS = { createDaemonRemote, healsOnRecovery, recordVerifiedMachine, storedNotRun };
const A: TestFileRef = { project: "", path: "test/ci-action/a.test.ts" };

describe("the daemon's remote wiring and declared inputs (row 018-106)", () => {
  it("reads the scheduler's declared inputs at each call, none before it exists", () => {
    let declared = ["ci/lib.sh"];
    let scheduler: { declaredInputs: (ref: TestFileRef) => readonly string[] } | null = null;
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
    expect(options?.declaredInputs?.(A)).toEqual([]);
    scheduler = { declaredInputs: (ref) => (ref.path === A.path ? declared : []) };
    expect(options?.declaredInputs?.(A)).toEqual(["ci/lib.sh"]);
    declared = ["ci/args.sh", "ci/lib.sh"];
    expect(options?.declaredInputs?.(A)).toEqual(["ci/args.sh", "ci/lib.sh"]);
  });
});
