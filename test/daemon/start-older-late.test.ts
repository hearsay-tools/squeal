import { afterEach, describe, expect, it } from "vitest";
import { squealVersion } from "../../src/core/daemon/version.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import type { EpochMs, WorktreeId } from "../../src/core/types/common.js";
import type { DaemonRecord } from "../../src/core/types/store-records.js";
import { closeFakeDaemons, fakeDaemon } from "../cli/fake-daemon.js";
import { createFixtureRepo, SLOW } from "./helpers.js";
import { spawnLog, startIn } from "./start-helpers.js";

/*
 * Row 026-108 S5 (#352): `squeal start` beside a daemon older than this CLI
 * that answers its pings while its heartbeat is late said the daemon
 * answered and nothing more; the reporter read it as alive and kept working
 * against the stalled daemon until `squeal stop && squeal start`. Now its
 * first line names the older version, the late heartbeat and that command.
 * Nothing is replaced on its own: `start` asks the daemon only its ping and
 * its resume, spawns nothing and exits 0, as before (spec 011 C9).
 */

const BOUNDS = { socketMs: 10_000, lockMs: 5_000, leftoversMs: 0 };
const OLDER = "0.1.1";

const cleanups: (() => void)[] = [];
const suite = { cleanup: (fn: () => void) => cleanups.push(fn) };

/** A fixture whose store records a daemon of `version`, its heartbeat `agoMs` old, and a stand-in that answers its pings. */
async function answering(version: string, agoMs: number) {
  const repo = createFixtureRepo();
  cleanups.push(repo.cleanup);
  const store = openStore(repo.commonDir, { busyTimeoutMs: 10_000 });
  if (isStoreOpenFailure(store)) throw new Error(`store: ${JSON.stringify(store)}`);
  cleanups.push(() => store.close());
  const now = Date.now();
  const daemon: DaemonRecord = {
    socketPath: repo.socketPath,
    startedAt: (now - 60_000) as EpochMs,
    heartbeatAt: (now - agoMs) as EpochMs,
    heartbeatIntervalMs: 5_000,
    squealVersion: version,
    token: "t",
  };
  store.worktrees.upsert({
    id: repo.worktreeId as WorktreeId,
    root: repo.root,
    commonDir: repo.commonDir,
    isMain: true,
    registeredAt: 1,
    daemon,
  });
  const seen = await fakeDaemon(repo.socketPath, {
    ping: [
      {
        ok: true,
        type: "ping",
        pid: process.pid,
        worktreeId: repo.worktreeId,
        root: repo.root,
        squealVersion: version,
        phase: "serving",
        startedAt: daemon.startedAt,
      },
    ],
  });
  return { repo, seen };
}

describe.runIf(process.platform === "linux")(
  "squeal start beside an older daemon whose heartbeat is late (row 026-108 S5)",
  SLOW,
  () => {
    afterEach(() => {
      closeFakeDaemons();
      for (const cleanup of cleanups.splice(0).reverse()) cleanup();
    });

    it("names its version, the late heartbeat and the command that replaces it", async () => {
      const { repo, seen } = await answering(OLDER, 30_000);
      const { cli, spawns } = spawnLog(suite);
      const { code, stdout, stderr } = await startIn(repo, BOUNDS, cli);
      expect(code, stderr).toBe(0);
      const first = stdout.split("\n")[0];
      expect(first).toMatch(
        new RegExp(
          `^Squeal daemon answered for .*: it runs Squeal ${OLDER.replaceAll(".", "\\.")}, ` +
            `older than this CLI \\(${squealVersion().replaceAll(".", "\\.")}\\), ` +
            "and its heartbeat is late: the last one was 30 s ago, at \\S+; " +
            "the daemon may be busy or stopped; to replace it, run `squeal stop && squeal start`$",
        ),
      );
      expect(stdout).not.toMatch(/Squeal daemon alive/);
      // No replacement on its own: its ping and resume only, nothing spawned.
      expect(seen.filter((type) => type !== "ping" && type !== "resume")).toEqual([]);
      expect(spawns()).toHaveLength(0);
    });

    it("says only that a daemon of this version answered while its heartbeat is late", async () => {
      const { repo } = await answering(squealVersion(), 30_000);
      const { cli } = spawnLog(suite);
      const { stdout } = await startIn(repo, BOUNDS, cli);
      expect(stdout).toMatch(/^Squeal daemon answered for [^\n:]*\n\n/);
      expect(stdout).not.toContain("squeal stop && squeal start");
    });

    it("says an older daemon whose heartbeat is on time is alive", async () => {
      const { repo, seen } = await answering(OLDER, 1_000);
      const { cli, spawns } = spawnLog(suite);
      const { stdout } = await startIn(repo, BOUNDS, cli);
      expect(stdout).toMatch(/^Squeal daemon alive for [^\n:]*\n\n/);
      expect(seen.filter((type) => type !== "ping" && type !== "resume")).toEqual([]);
      expect(spawns()).toHaveLength(0);
    });
  },
);
