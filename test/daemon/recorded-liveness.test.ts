import { existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { resolveCommonDir, worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { lockFileFor } from "../../src/core/store/paths.js";
import type { AbsolutePath, EpochMs } from "../../src/core/types/common.js";
import type { DaemonRecord } from "../../src/core/types/store-records.js";

const events: string[] = [];

vi.mock("../../src/core/store/open.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/store/open.js")>();
  return {
    ...actual,
    openStore(...args: Parameters<typeof actual.openStore>) {
      const store = actual.openStore(...args);
      if (actual.isStoreOpenFailure(store)) return store;
      const close = store.close.bind(store);
      return Object.create(store, {
        close: {
          value() {
            events.push("store.close");
            close();
          },
        },
      });
    },
  };
});

vi.mock("../../src/core/daemon/lock.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/daemon/lock.js")>();
  return {
    ...actual,
    acquireDaemonLock(...args: Parameters<typeof actual.acquireDaemonLock>) {
      events.push("acquireDaemonLock");
      return actual.acquireDaemonLock(...args);
    },
  };
});

const { acquireDaemonLock } = await import("../../src/core/daemon/lock.js");
const { isStoreOpenFailure, openStore } = await import("../../src/core/store/open.js");
const { recordedDaemonLiveness } = await import("../../src/core/daemon/ensure.js");

const scratch = mkdtempSync(join(tmpdir(), "squeal-recorded-liveness-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const NOW = 1_796_125_035_875 as EpochMs;

function staleRecord(now: EpochMs = NOW): DaemonRecord {
  return {
    socketPath: "/run/squeal-test.sock" as AbsolutePath,
    startedAt: (now - 3_600_000) as EpochMs,
    heartbeatAt: (now - 14_500) as EpochMs,
    heartbeatIntervalMs: 5_000,
    squealVersion: "0.1.717",
  };
}

function freshRecord(now: EpochMs = NOW): DaemonRecord {
  return {
    ...staleRecord(now),
    heartbeatAt: (now - 2_000) as EpochMs,
  };
}

function makeWorktree(daemon: DaemonRecord | null) {
  const root = mkdtempSync(join(scratch, "wt-")) as AbsolutePath;
  mkdirSync(join(root, ".git"), { recursive: true });
  const commonDir = resolveCommonDir(root);
  if (commonDir === null) throw new Error(`no commonDir for ${root}`);
  const worktreeId = worktreeIdFor(root);
  const store = openStore(commonDir);
  if (isStoreOpenFailure(store)) throw new Error(`store open failed: ${JSON.stringify(store)}`);
  store.worktrees.upsert({
    id: worktreeId,
    root,
    commonDir,
    isMain: true,
    registeredAt: (NOW - 3_600_000) as EpochMs,
    daemon,
  });
  store.close();
  return { root, commonDir, worktreeId, lockPath: lockFileFor(commonDir, worktreeId) };
}

describe("recordedDaemonLiveness (row 026-97)", () => {
  beforeEach(() => {
    events.length = 0;
  });

  it("returns unknown when the heartbeat is 14.5 s old and a process holds the daemon lock", () => {
    const { root, lockPath } = makeWorktree(staleRecord());
    const lock = acquireDaemonLock(lockPath);
    expect(lock).not.toBeNull();
    onTestFinished(() => lock?.release());

    events.length = 0;
    expect(recordedDaemonLiveness(root, NOW)).toBe("unknown");
    // Pin 3: the store connection is closed before the lock is probed.
    expect(events).toEqual(["store.close", "acquireDaemonLock"]);
  });

  it("returns absent when the heartbeat is 14.5 s old and the daemon lock was released", () => {
    const { root, lockPath } = makeWorktree(staleRecord());
    const lock = acquireDaemonLock(lockPath);
    expect(lock).not.toBeNull();
    lock?.release();

    events.length = 0;
    expect(recordedDaemonLiveness(root, NOW)).toBe("absent");
    // Pin 3: store closed before lock probe.
    expect(events).toEqual(["store.close", "acquireDaemonLock"]);

    // The probe released the lock immediately.
    const after = acquireDaemonLock(lockPath);
    expect(after).not.toBeNull();
    after?.release();
  });

  it("returns absent without creating a lock file when the heartbeat is 14.5 s old and no lock file exists", () => {
    const { root, lockPath } = makeWorktree(staleRecord());
    expect(existsSync(lockPath)).toBe(false);

    events.length = 0;
    expect(recordedDaemonLiveness(root, NOW)).toBe("absent");
    // Pin 2: a missing lock file is not created by the probe.
    expect(existsSync(lockPath)).toBe(false);
    expect(events).toEqual(["store.close"]);
  });

  it("returns alive without touching or creating the lock file when the heartbeat is fresh", () => {
    const withoutLock = makeWorktree(freshRecord());
    expect(existsSync(withoutLock.lockPath)).toBe(false);

    events.length = 0;
    expect(recordedDaemonLiveness(withoutLock.root, NOW)).toBe("alive");
    // Pin 1: with a fresh heartbeat no lock file is created or opened.
    expect(existsSync(withoutLock.lockPath)).toBe(false);
    expect(events).toEqual(["store.close"]);

    const withLock = makeWorktree(freshRecord());
    const lock = acquireDaemonLock(withLock.lockPath);
    expect(lock).not.toBeNull();
    onTestFinished(() => lock?.release());

    events.length = 0;
    expect(recordedDaemonLiveness(withLock.root, NOW)).toBe("alive");
    expect(events).toEqual(["store.close"]);
  });

  it("checks the daemon lock when no daemon is recorded in the store", () => {
    const { root, lockPath } = makeWorktree(null);
    const lock = acquireDaemonLock(lockPath);
    expect(lock).not.toBeNull();
    onTestFinished(() => lock?.release());

    events.length = 0;
    expect(recordedDaemonLiveness(root, NOW)).toBe("unknown");
    expect(events).toEqual(["store.close", "acquireDaemonLock"]);

    lock?.release();
    events.length = 0;
    expect(recordedDaemonLiveness(root, NOW)).toBe("absent");
    expect(events).toEqual(["store.close", "acquireDaemonLock"]);
  });

  it("returns unknown when probing the lock file throws", () => {
    const { root, lockPath } = makeWorktree(staleRecord());
    // A directory at the lock file path makes SQLite fail to open it.
    mkdirSync(lockPath, { recursive: true });

    events.length = 0;
    expect(recordedDaemonLiveness(root, NOW)).toBe("unknown");
    expect(events).toEqual(["store.close", "acquireDaemonLock"]);
  });
});
