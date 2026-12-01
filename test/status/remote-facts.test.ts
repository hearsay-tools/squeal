import { describe, expect, it } from "vitest";
import { dormantLine } from "../../src/core/runner-host/remote/dormant-line.js";
import {
  remoteSummaryLine,
  stackSummaryLine,
  summaryFacts,
} from "../../src/core/runner-host/remote/summary.js";
import {
  DORMANT_UNLISTED,
  dormantNotRun,
  dormantUnlisted,
  idleReleasedLine,
  leaseWaitOf,
  readRemoteFacts,
  readRemoteSummary,
  remoteDormant,
  remoteLines,
  remoteOf,
  unboundNotRun,
  unlistedText,
  writeRemotePool,
  writeRemoteSummary,
} from "../../src/core/status/remote-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import type { WorktreeId } from "../../src/core/types/common.js";
import { appendRevisions, fakeRepo, seedStore } from "./helpers.js";

/*
 * Row 026-81 (card 1, slice 2): one reader (`summaryFacts`) parses the remote
 * summary line beside its writers, `readRemoteFacts` reads only the summary
 * row, and every reader of `remote-status.ts` reads members of `RemoteFacts`.
 */

function seeded() {
  const repo = fakeRepo();
  const store = seedStore(repo);
  const wt = repo.mainId;
  store.worktrees.upsert({
    id: wt,
    root: repo.main,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon: null,
  });
  appendRevisions(store, wt, 1, { head: null, dirty: true });
  return { repo, store, wt };
}

describe("remote-status readers through summaryFacts (row 026-81)", () => {
  it("readRemoteFacts makes one summary read and remoteOf reads only summary and pool", () => {
    const read: string[] = [];
    const line = stackSummaryLine({ kind: "local", pool: "local", lease: "1 of 2" }, "local", []);
    const meta = new Map<string, string>([
      ["remote-summary:w1", line],
      ["remote-pool:w1", "local"],
    ]);
    const fakeStore = {
      meta: {
        get: (key: string) => {
          read.push(key);
          return meta.get(key) ?? null;
        },
      },
    } as unknown as Parameters<typeof remoteOf>[0];

    expect(readRemoteFacts(fakeStore, "w1" as WorktreeId)).toEqual(summaryFacts(line));
    expect(read).toEqual(["remote-summary:w1"]);

    read.length = 0;
    expect(remoteOf(fakeStore, "w1" as WorktreeId)).toEqual({
      remote: line,
      remotePool: "local",
    });
    expect(read).toEqual(["remote-summary:w1", "remote-pool:w1"]);

    read.length = 0;
    expect(readRemoteFacts(fakeStore, "missing" as WorktreeId)).toBeUndefined();
    expect(remoteOf(fakeStore, "missing" as WorktreeId)).toEqual({});
    expect(read).toEqual(["remote-summary:missing", "remote-summary:missing"]);
  });

  it("reads every remote-status helper through summaryFacts", () => {
    const plainDormant = summaryFacts(dormantLine("agent37", null));
    const keyedDormant = summaryFacts(
      dormantLine("agent37", { platform: "linux", arch: "x64", nodeVersion: "v26.13.0" }),
    );
    const leaseWait = summaryFacts(
      stackSummaryLine(
        { kind: "waiting", pools: ["local 2/2", "lan-1 unreachable"] },
        "local, lan-1",
        [],
      ),
    );
    const noPool = summaryFacts(
      stackSummaryLine({ kind: "none", whenFull: "not-run" }, "local, lan-1", ["local full 1/1"]),
    );
    const awake = summaryFacts(
      remoteSummaryLine({
        provider: "command",
        machine: "cmd:lan-1",
        lanes: ["background"],
        runners: ["vitest"],
        planning: "remote",
        environmentMode: "match-local",
        reports: [{ state: "ready" }],
        degradedDisk: null,
        released: false,
      }),
    );

    expect(remoteDormant(plainDormant)).toBe(true);
    expect(remoteDormant(keyedDormant)).toBe(true);
    expect(remoteDormant(leaseWait)).toBe(true);
    expect(remoteDormant(noPool)).toBe(true);
    expect(remoteDormant(awake)).toBe(false);
    expect(remoteDormant(undefined)).toBe(false);

    expect(leaseWaitOf(leaseWait)).toBe("local 2/2, lan-1 unreachable");
    expect(leaseWaitOf(plainDormant)).toBeNull();
    expect(leaseWaitOf(noPool)).toBeNull();
    expect(leaseWaitOf(awake)).toBeNull();
    expect(leaseWaitOf(undefined)).toBeNull();

    expect(unboundNotRun(leaseWait)).toBe(
      "the remote is dormant, waiting for a lease (local 2/2, lan-1 unreachable); it runs once a lease is claimed",
    );
    expect(unboundNotRun(noPool)).toBe(
      "no pool is free (local full 1/1); it is not run until the next code edit or squeal run",
    );
    expect(unboundNotRun(plainDormant)).toBeNull();
    expect(unboundNotRun(awake)).toBeNull();
    expect(unboundNotRun(undefined)).toBeNull();

    expect(dormantNotRun(plainDormant)).toBe(
      "not run: the remote is dormant; a code edit or `squeal run` starts it",
    );
    expect(dormantNotRun(leaseWait)).toBe(
      "not run: the remote is dormant, waiting for a lease (local 2/2, lan-1 unreachable); it runs once a lease is claimed",
    );
    expect(dormantNotRun(noPool)).toBe(
      "not run: no pool is free (local full 1/1); it is not run until the next code edit or squeal run",
    );
    expect(dormantNotRun(awake)).toBeNull();
    expect(dormantNotRun(undefined)).toBeNull();

    expect(dormantUnlisted(plainDormant)).toBe(DORMANT_UNLISTED);
    expect(dormantUnlisted(leaseWait)).toBe(
      "tests not listed: remote dormant, waiting for a lease (local 2/2, lan-1 unreachable); they run once one is free",
    );
    expect(dormantUnlisted(noPool)).toBe(DORMANT_UNLISTED);
    expect(dormantUnlisted(undefined)).toBe(DORMANT_UNLISTED);

    const released = idleReleasedLine(5);
    expect(remoteLines({})).toEqual([]);
    expect(remoteLines({ remote: awake.line })).toEqual([`Remote: ${awake.line}`]);
    expect(remoteLines({ remote: released })).toEqual([released]);

    expect(unlistedText({ remote: leaseWait.line, remoteState: "dormant" }, "still starting")).toBe(
      "tests not listed: remote dormant, waiting for a lease (local 2/2, lan-1 unreachable); they run once one is free",
    );
    expect(
      unlistedText({ remote: plainDormant.line, remoteState: "dormant" }, "still starting"),
    ).toBe(DORMANT_UNLISTED);
  });

  it("round-trips writeRemoteSummary and readRemoteFacts with status JSON unchanged", () => {
    const { repo, store, wt } = seeded();
    expect(readRemoteFacts(store, wt)).toBeUndefined();

    const line = stackSummaryLine({ kind: "local", pool: "local", lease: "1 of 2" }, "local", []);
    writeRemoteSummary(store, wt, line);
    writeRemotePool(store, wt, "local");

    const facts = readRemoteFacts(store, wt);
    expect(facts).toEqual(summaryFacts(line));
    expect(facts?.line).toBe(readRemoteSummary(store, wt));

    const status = readStatus(repo.main);
    if (!status.available) throw new Error(status.message);
    const json = JSON.parse(JSON.stringify(status)) as Record<string, unknown>;
    expect(json.remote).toBe(line);
    expect(json.remotePool).toBe("local");
    expect("remoteFacts" in json).toBe(false);

    writeRemoteSummary(store, wt, "");
    expect(readRemoteSummary(store, wt)).toBeUndefined();
    expect(readRemoteFacts(store, wt)).toBeUndefined();
  });
});
