import { describe, expect, it } from "vitest";
import { createPoolRouter } from "../../src/core/runner-host/remote/pool-router.js";
import {
  baseFacts,
  laneFacts,
  REMOTE_SUMMARY_TOPIC,
  type RemoteFacts,
  stackFacts,
} from "../../src/core/runner-host/remote/summary.js";
import {
  dormantNotRun,
  dormantUnlisted,
  leaseWaitOf,
  readRemoteFacts,
  readRemoteSummary,
  remoteDormant,
  remoteOf,
  unboundNotRun,
  writeRemotePool,
  writeRemoteSummary,
} from "../../src/core/status/remote-status.js";
import { readStatus } from "../../src/core/status/snapshot.js";
import type { AbsolutePath, WorktreeId } from "../../src/core/types/common.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { worktreeMetaKey } from "../../src/core/types/store.js";
import { appendRevisions, fakeRepo, seedStore } from "./helpers.js";

/*
 * Row 026-81 (card 1, slice 2): the remote summary's facts are stored in a
 * row beside the summary line, read only when `facts.line === summary`, and
 * consumed directly by the core status readers without re-parsing text.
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

describe("remote summary facts store and readers (row 026-81)", () => {
  it("stores facts beside the summary line and reads them back when lines match", () => {
    const { store, wt } = seeded();
    expect(readRemoteFacts(store, wt)).toBeUndefined();

    const facts = stackFacts(
      {
        kind: "remote",
        pool: "lan-1",
        line: laneFacts({
          provider: "command",
          machine: "cmd:lan-1",
          lanes: ["background", "edit"],
          runners: ["vitest"],
          planning: "remote",
          environmentMode: "match-local",
          reports: [{ state: "ready" }],
          degradedDisk: null,
          released: false,
        }).line,
      },
      "local, lan-1",
      ["local full 2/2"],
    );
    writeRemoteSummary(store, wt, facts.line, facts);

    const read = readRemoteFacts(store, wt);
    expect(read).toEqual(facts);
    expect(read?.line).toBe(readRemoteSummary(store, wt));
  });

  it("ignores stale facts after a write without facts or an older daemon overwrite", () => {
    const { store, wt } = seeded();
    const waitFacts = stackFacts(
      { kind: "waiting", pools: ["local 2/2", "lan-1 unreachable"] },
      "local, lan-1",
      [],
    );
    writeRemoteSummary(store, wt, waitFacts.line, waitFacts);
    expect(readRemoteFacts(store, wt)).toEqual(waitFacts);

    // An older writer writes a new summary line with no facts argument.
    const awakeLine =
      "command cmd:lan-1: awake; background runs of vitest; planning remote; environment match-local";
    writeRemoteSummary(store, wt, awakeLine);
    const afterNoFacts = readRemoteFacts(store, wt);
    expect(afterNoFacts?.line).toBe(awakeLine);
    expect(afterNoFacts?.dormant).toBe(false);
    expect(afterNoFacts?.leaseWait).toBeNull();
    expect(afterNoFacts?.state).toBe("awake");
    expect(store.meta.get(worktreeMetaKey("remoteFacts", wt))).toBeNull();

    // Even when an older binary overwrites only the summary row, leaving the old facts row behind,
    // readRemoteFacts rejects the mismatched facts and reads the new line.
    writeRemoteSummary(store, wt, waitFacts.line, waitFacts);
    store.meta.set(worktreeMetaKey("remoteSummary", wt), awakeLine);
    const afterRawOverwrite = readRemoteFacts(store, wt);
    expect(afterRawOverwrite?.line).toBe(awakeLine);
    expect(afterRawOverwrite?.dormant).toBe(false);
    expect(afterRawOverwrite?.leaseWait).toBeNull();
    expect(afterRawOverwrite?.state).toBe("awake");

    // An empty summary deletes both rows.
    writeRemoteSummary(store, wt, "");
    expect(readRemoteSummary(store, wt)).toBeUndefined();
    expect(readRemoteFacts(store, wt)).toBeUndefined();
    expect(store.meta.get(worktreeMetaKey("remoteFacts", wt))).toBeNull();
  });

  it("readers use stored RemoteFacts members rather than re-parsing the summary text", () => {
    const { store, wt } = seeded();
    const neutralLine = "opaque summary text";
    const synthetic: RemoteFacts = {
      ...baseFacts(neutralLine),
      dormant: true,
      leaseWait: "pool-a 2/2",
      pool: "lan-1",
    };
    writeRemoteSummary(store, wt, neutralLine, synthetic);

    const facts = readRemoteFacts(store, wt);
    expect(remoteDormant(facts)).toBe(true);
    expect(leaseWaitOf(facts)).toBe("pool-a 2/2");
    expect(unboundNotRun(facts)).toBe(
      "the remote is dormant, waiting for a lease (pool-a 2/2); it runs once a lease is claimed",
    );
    expect(dormantNotRun(facts)).toBe(
      "not run: the remote is dormant, waiting for a lease (pool-a 2/2); it runs once a lease is claimed",
    );
    expect(dormantUnlisted(facts)).toBe(
      "tests not listed: remote dormant, waiting for a lease (pool-a 2/2); they run once one is free",
    );

    const noPool: RemoteFacts = {
      ...baseFacts(neutralLine),
      dormant: true,
      noPoolFree: "local full 1/1",
    };
    expect(unboundNotRun(noPool)).toBe(
      "no pool is free (local full 1/1); it is not run until the next code edit or squeal run",
    );
    expect(dormantNotRun(noPool)).toBe(
      "not run: no pool is free (local full 1/1); it is not run until the next code edit or squeal run",
    );
  });

  it("remoteOf skips the pool row when stored facts name the pool, and status --json omits facts", () => {
    const read: string[] = [];
    const facts = stackFacts({ kind: "local", pool: "local", lease: "1 of 2" }, "local", []);
    const meta = new Map<string, string>([
      ["remote-summary:w1", facts.line],
      ["remote-facts:w1", JSON.stringify(facts)],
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

    expect(remoteOf(fakeStore, "w1" as WorktreeId)).toEqual({
      remote: facts.line,
      remotePool: "local",
    });
    expect(read).toEqual(["remote-summary:w1", "remote-facts:w1"]);

    // status --json keeps the exact existing shape without exposing facts.
    const { repo, store, wt } = seeded();
    writeRemoteSummary(store, wt, facts.line, facts);
    writeRemotePool(store, wt, "local");
    const status = readStatus(repo.main);
    if (!status.available) throw new Error(status.message);
    const json = JSON.parse(JSON.stringify(status)) as Record<string, unknown>;
    expect(json.remote).toBe(facts.line);
    expect(json.remotePool).toBe("local");
    expect("remoteFacts" in json).toBe(false);
  });

  it("createPoolRouter emits RemoteFacts alongside the summary line on REMOTE_SUMMARY_TOPIC", () => {
    const { repo } = seeded();
    const emitted: { readonly text: string; readonly facts: RemoteFacts | undefined }[] = [];
    const router = createPoolRouter({
      options: {
        root: repo.main as AbsolutePath,
        commonDir: repo.commonDir as AbsolutePath,
        version: "0.0.0-test",
        launch: undefined,
        policy: () => DEFAULT_POLICY,
        note: () => {},
        lastNote: () => undefined,
        log: () => {},
      },
      say: (text, topic, facts) => {
        if (topic === REMOTE_SUMMARY_TOPIC) emitted.push({ text, facts });
      },
      key: "/repo",
      stack: {
        pools: [{ provider: "local", name: "local" }],
        start: "on-demand",
        whenFull: "wait",
      },
      label: "stack local",
      poolRemote: () => {
        throw new Error("unused");
      },
    });
    router.beginExit();
    expect(emitted.length).toBeGreaterThan(0);
    const first = emitted[0];
    expect(first?.facts).toBeDefined();
    expect(first?.facts?.line).toBe(first?.text);
    expect(first?.facts?.dormant).toBe(true);
  });
});
