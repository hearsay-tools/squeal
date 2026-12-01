import { afterEach, describe, expect, it } from "vitest";
import { readTurn } from "../../../src/core/delivery/turn.js";
import { testFileId } from "../../../src/core/keys/reverse-index.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { bridgeDeps, register } from "../../../src/harness/opencode/bridge.js";
import { endTurn } from "../../../src/harness/opencode/bridge-turn.js";
import type { OcConsumer } from "../../../src/harness/opencode/protocol.js";
import { countWrites, type ServedWrites, serveWrites } from "../daemon-writes-helpers.js";
import { FILE, SESSION, type SquealRepo, squealRepo } from "../helpers.js";

/*
 * Row 011-474: OpenCode `endTurn` with `continued: true`, both with a daemon
 * serving writes (021 D15) and without, leaves the consumer idle waiting only
 * for test files pending now, not for files that have only an undelivered entry.
 */

const BUNDLE = new URL("file:///pkg/dist/hooks/end-turn.mjs");
const ocDeps = () => ({
  ...bridgeDeps(BUNDLE, { worktree: "/", pid: process.pid }),
  env: {},
  ensureDaemon: async () => "alive" as const,
});

const ROOT: OcConsumer = { sessionId: SESSION };
const about = (r: SquealRepo) => ({
  consumer: ROOT,
  worktree: r.root,
  pid: process.pid,
});

const PENDING_FILE: TestFileRef = { project: "", path: "src/pending.test.ts" };

const served: ServedWrites[] = [];
afterEach(async () => {
  for (const daemon of served.splice(0)) {
    daemon.release();
    await daemon.close();
  }
});

/**
 * Sets up a registered consumer with two test files: `FILE` has an undelivered
 * regression (`PASS -> FAIL`) and is current (not pending); `PENDING_FILE` is
 * keyed and queued (pending).
 */
async function setupUndeliveredAndPending(): Promise<SquealRepo> {
  const r = squealRepo();
  r.apply(r.pass());
  await register({ kind: "register", ...about(r) }, ocDeps());
  // Undelivered regression on FILE (current, not pending).
  r.apply(r.fail());
  // Separate test file that is pending (queued) at its current key.
  r.store.testFileKeys.upsertMany([
    {
      worktreeId: r.worktreeId,
      testFile: PENDING_FILE,
      key: "pk1",
      revision: 2,
      pending: "queued",
    },
  ]);
  return r;
}

describe("OpenCode continued endTurn idle state (011-474)", () => {
  it("without a serving daemon, leaves idle waiting only for pending files, not undelivered entries", async () => {
    const r = await setupUndeliveredAndPending();

    const answer = await endTurn({ kind: "endTurn", ...about(r), continued: true }, ocDeps());
    expect(answer).toEqual({ ended: true });

    const turn = readTurn(r.store, r.consumer());
    expect(turn).toEqual({
      turn: "idle",
      testFiles: [testFileId(PENDING_FILE)],
      newTestFiles: false,
      keys: { [testFileId(PENDING_FILE)]: "pk1" },
      revision: 2,
    });
    expect(turn.turn === "idle" && turn.testFiles).not.toContain(testFileId(FILE));
  });

  it("with a daemon serving writes, routes the write to the daemon and leaves the same idle state", async () => {
    const r = await setupUndeliveredAndPending();
    const daemon = await serveWrites(r);
    served.push(daemon);
    const writes = countWrites(daemon.store);

    const answer = await endTurn({ kind: "endTurn", ...about(r), continued: true }, ocDeps());
    const count = writes.stop();

    expect(answer).toEqual({ ended: true });
    expect(count.transactions).toBe(0);
    expect(count.madeWritable).toBe(0);
    expect(daemon.batches.length).toBeGreaterThan(0);
    expect(count.statements).toBe(daemon.statements());

    const turn = readTurn(r.store, r.consumer());
    expect(turn).toEqual({
      turn: "idle",
      testFiles: [testFileId(PENDING_FILE)],
      newTestFiles: false,
      keys: { [testFileId(PENDING_FILE)]: "pk1" },
      revision: 2,
    });
    expect(turn.turn === "idle" && turn.testFiles).not.toContain(testFileId(FILE));
  });

  it("with no pending files and an undelivered entry, leaves testFiles empty (served and unserved)", async () => {
    for (const withDaemon of [false, true]) {
      const r = squealRepo();
      r.apply(r.pass());
      await register({ kind: "register", ...about(r) }, ocDeps());
      r.apply(r.fail());

      const daemon = withDaemon ? await serveWrites(r) : null;
      if (daemon !== null) served.push(daemon);

      const answer = await endTurn({ kind: "endTurn", ...about(r), continued: true }, ocDeps());
      expect(answer).toEqual({ ended: true });

      const turn = readTurn(r.store, r.consumer());
      expect(turn).toEqual({
        turn: "idle",
        testFiles: [],
        newTestFiles: false,
        keys: {},
        revision: 2,
      });
      if (daemon !== null) expect(daemon.batches.length).toBeGreaterThan(0);
    }
  });

  it("unlike continued: true, a plain endTurn includes the undelivered entry's file in testFiles", async () => {
    const r = await setupUndeliveredAndPending();

    const answer = await endTurn({ kind: "endTurn", ...about(r) }, ocDeps());
    expect(answer).toEqual({ ended: true });

    const turn = readTurn(r.store, r.consumer());
    expect(turn.turn).toBe("idle");
    if (turn.turn === "idle") {
      expect(turn.testFiles).toContain(testFileId(FILE));
      expect(turn.testFiles).toContain(testFileId(PENDING_FILE));
    }
  });
});
