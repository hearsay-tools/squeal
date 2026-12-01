import { describe, expect, it, onTestFinished, vi } from "vitest";
import {
  assembleRunners,
  FAILED_START_RELEASE_CAP_MS,
} from "../../../src/core/daemon/runner-assembly/assemble.js";
import {
  REMOTE_POOL_TOPIC,
  REMOTE_SUMMARY_TOPIC,
} from "../../../src/core/runner-host/remote/summary.js";
import { readRemotePool, readRemoteSummary } from "../../../src/core/status/remote-status.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { createFakeHost, createFakeRemote, createFakeVitest, UNIT_NODE_TEST } from "./host.js";

/*
 * Row 026-99 repair (spec 026 wave 35.5, review 0.1.734 B2):
 * pins the after-cap write gate in `remote.ts` and the cap timer's cleanup
 * when a failed-start release settles within the cap.
 */

const CAP_LINE = "remote release did not finish in 30 s; left to the unused-machine prune";

describe("failed-start remote release cap and write gate (row 026-99, wave 35.5)", () => {
  it("writes no remote log, note, or summary row after the cap fires even when release settles later", async () => {
    const { repo, store, host, logs, notes } = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    });
    let finishRelease = () => {};
    const lateRelease = new Promise<void>((resolve) => {
      finishRelease = resolve;
    });
    const fakeRemote = createFakeRemote({
      onWrap: () => {
        throw new Error("wrap boom");
      },
      onRelease: () => lateRelease,
    });

    const assembly = assembleRunners(host, {
      vitest: createFakeVitest().create,
      remote: fakeRemote.factory,
      failedStartReleaseCapMs: 30,
    });

    await expect(assembly.opened).rejects.toThrow("wrap boom");
    const remoteOptions = fakeRemote.getLastOptions();
    expect(remoteOptions).not.toBeNull();

    await assembly.closeRunner();
    expect(logs.filter((line) => line === CAP_LINE)).toHaveLength(1);
    const logsAtCap = logs.length;
    const notesAtCap = notes.length;

    // The hung release finishes after the cap and tries to log, note, and write summary/pool rows.
    remoteOptions?.log("late remote log");
    remoteOptions?.note("late remote note", "remote-lane");
    remoteOptions?.note("late remote summary", REMOTE_SUMMARY_TOPIC);
    remoteOptions?.note("late remote pool", REMOTE_POOL_TOPIC);
    expect(remoteOptions?.lastNote(REMOTE_SUMMARY_TOPIC)).toBeUndefined();
    finishRelease();
    await lateRelease;

    // A subsequent closeRunner call never triggers another release.
    await assembly.closeRunner();

    expect(logs).toHaveLength(logsAtCap);
    expect(notes).toHaveLength(notesAtCap);
    expect(readRemoteSummary(store, repo.worktreeId)).toBeUndefined();
    expect(readRemotePool(store, repo.worktreeId)).toBeUndefined();
    expect(fakeRemote.getCounts().release).toBe(1);
  });

  it("clears the cap timer and logs no cap line when release settles within the cap", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    onTestFinished(() => {
      vi.useRealTimers();
    });

    const { host, logs } = createFakeHost({
      policy: { ...DEFAULT_POLICY, nodeTest: [UNIT_NODE_TEST] },
    });
    let finishRelease = () => {};
    const fastRelease = new Promise<void>((resolve) => {
      finishRelease = resolve;
    });
    const fakeRemote = createFakeRemote({
      onWrap: () => {
        throw new Error("wrap boom");
      },
      onRelease: () => fastRelease,
    });

    const assembly = assembleRunners(host, {
      vitest: createFakeVitest().create,
      remote: fakeRemote.factory,
    });

    await expect(assembly.opened).rejects.toThrow("wrap boom");
    const closing = assembly.closeRunner();
    expect(vi.getTimerCount()).toBe(1);

    finishRelease();
    await closing;

    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(FAILED_START_RELEASE_CAP_MS + 1_000);
    expect(logs).not.toContain(CAP_LINE);
    expect(fakeRemote.getCounts().release).toBe(1);
  });
});
