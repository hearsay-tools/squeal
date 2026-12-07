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
 * Row 026-113 (spec 026 D28.3): the daemon's remote wiring asks the
 * scheduler, at each call, for a file's `createdByRun` runtime files, which a
 * remote run checks on the remote tree; none before the scheduler is made.
 */

const IMPORTS = { createDaemonRemote, healsOnRecovery, recordVerifiedMachine, storedNotRun };
const A: TestFileRef = { project: "", path: "test/a.test.ts" };

describe("the daemon's remote wiring and createdByRun (row 026-113)", () => {
  it("reads the scheduler's createdByRun at each call, none before it exists", () => {
    let scheduler: { createdByRun: (ref: TestFileRef) => readonly string[] } | null = null;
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
    expect(options?.createdByRun?.(A)).toEqual([]);
    scheduler = { createdByRun: (ref) => (ref.path === A.path ? [".runtime/port.json"] : []) };
    expect(options?.createdByRun?.(A)).toEqual([".runtime/port.json"]);
  });
});
