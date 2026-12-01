import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import { recordedDaemonLiveness } from "../../../src/core/daemon/ensure.js";
import { acquireDaemonLock } from "../../../src/core/daemon/lock.js";
import { resolveCommonDir, worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import {
  LEASE_TTL_MS,
  leaseExpired,
  pickForClaim,
} from "../../../src/core/runner-host/remote/lease.js";
import type { MachineLease, MachineRecord } from "../../../src/core/runner-host/remote/provider.js";
import { isStoreOpenFailure, openStore } from "../../../src/core/store/open.js";
import { lockFileFor } from "../../../src/core/store/paths.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../../src/core/types/common.js";

const scratch = mkdtempSync(join(tmpdir(), "squeal-lease-late-heartbeat-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const REPO = "git@example.test:team/repo.git";
const NOW = 1_796_125_035_875 as EpochMs; // 11:37:15.875Z, as probe E1

function setupLateHolder() {
  const holderRoot = mkdtempSync(join(scratch, "holder-")) as AbsolutePath;
  mkdirSync(join(holderRoot, ".git"), { recursive: true });
  const commonDir = resolveCommonDir(holderRoot);
  if (commonDir === null) throw new Error(`no commonDir for ${holderRoot}`);
  const holderId = worktreeIdFor(holderRoot);

  const store = openStore(commonDir);
  if (isStoreOpenFailure(store)) throw new Error(`store open failed: ${JSON.stringify(store)}`);
  store.worktrees.upsert({
    id: holderId,
    root: holderRoot,
    commonDir,
    isMain: true,
    registeredAt: (NOW - 3_600_000) as EpochMs,
    daemon: {
      socketPath: "/run/squeal-holder.sock" as AbsolutePath,
      startedAt: (NOW - 3_600_000) as EpochMs,
      heartbeatAt: (NOW - 14_500) as EpochMs,
      heartbeatIntervalMs: 5_000,
      squealVersion: "0.1.717",
    },
  });
  store.close();

  const lock = acquireDaemonLock(lockFileFor(commonDir, holderId));
  if (lock === null) throw new Error("expected to acquire daemon lock");
  onTestFinished(() => lock.release());

  const lease: MachineLease = {
    worktreeId: holderId,
    worktreeRoot: holderRoot,
    scope: "here",
    leaseSeenAt: (NOW - 20_000) as EpochMs,
  };
  const machine: MachineRecord = {
    provider: "agent37",
    id: "agent37:eu:vm:exm3lumgsj",
    worktreeId: holderId,
    worktreeRoot: holderRoot,
    repositoryKey: REPO,
    destination: "node@exm3lumgsj",
    sshArgs: [],
    places: { node: "node", cache: ".cache" },
    capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: false },
    status: "awake",
    createdAt: (NOW - 600_000) as EpochMs,
    lastUsedAt: (NOW - 1_000) as EpochMs,
    template: "t",
    lastWorktreeId: holderId,
    lease,
  };
  const other = {
    provider: "agent37",
    repositoryKey: REPO,
    template: "t",
    worktreeId: "ec60106087ae1d06" as WorktreeId,
    worktreeRoot: join(scratch, "other") as AbsolutePath,
    scope: "here",
  };

  return { lock, lease, machine, other };
}

describe("a late heartbeat alone frees no lease (row 026-97)", () => {
  it("keeps the holder's machine inside LEASE_TTL_MS while its daemon lock is held, and loses it past LEASE_TTL_MS", () => {
    const { lease, machine, other } = setupLateHolder();

    const insideTtl = {
      now: NOW,
      here: "here",
      daemonLive: (root: AbsolutePath) => recordedDaemonLiveness(root, NOW),
    };
    expect(leaseExpired(lease, insideTtl)).toBe(false);
    expect(pickForClaim([machine], other, insideTtl)).toBeUndefined();

    const pastTtlAt = (lease.leaseSeenAt + LEASE_TTL_MS + 1) as EpochMs;
    const pastTtl = {
      now: pastTtlAt,
      here: "here",
      daemonLive: (root: AbsolutePath) => recordedDaemonLiveness(root, pastTtlAt),
    };
    expect(leaseExpired(lease, pastTtl)).toBe(true);
    expect(pickForClaim([machine], other, pastTtl)?.id).toBe(machine.id);
  });

  it("frees the holder's machine at once once its daemon lock is released", () => {
    const { lock, lease, machine, other } = setupLateHolder();
    const clock = {
      now: NOW,
      here: "here",
      daemonLive: (root: AbsolutePath) => recordedDaemonLiveness(root, NOW),
    };

    expect(pickForClaim([machine], other, clock)).toBeUndefined();
    lock.release();

    expect(leaseExpired(lease, clock)).toBe(true);
    expect(pickForClaim([machine], other, clock)?.id).toBe(machine.id);
  });
});
