import { renameSync } from "node:fs";
import { afterEach, describe, expect, it, vi } from "vitest";
import { startCommand } from "../../src/cli/start.js";
import { requestDaemon } from "../../src/core/daemon/client.js";
import * as ensure from "../../src/core/daemon/ensure.js";
import { acquireDaemonLock } from "../../src/core/daemon/lock.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { squealVersion } from "../../src/core/daemon/version.js";
import { claimHandoff, clearHandoff } from "../../src/core/presence/events.js";
import { daemonExitMetaKey, handoffFrom, readHandoff } from "../../src/core/presence/stored.js";
import * as snapshot from "../../src/core/status/snapshot.js";
import { lockFileFor } from "../../src/core/store/paths.js";
import type { DaemonRecord } from "../../src/core/types/store-records.js";
import cases from "../contracts/start-handoff/cases.json" with { type: "json" };
import { closeFakeDaemons, fakeDaemon } from "./fake-daemon.js";
import { repoWith } from "./status-wait-fixture.js";

// 011-304: one live hook claim and one held lock throughout. The two listeners
// have separate sockets: a rename, not a change in answers, replaces the old one.
describe.runIf(process.platform === "linux")("start joining a hook handoff", () => {
  afterEach(() => {
    closeFakeDaemons();
    vi.restoreAllMocks();
    vi.unstubAllEnvs();
  });

  it.each(cases)("$name", async ({ record, listener, register, identity, expected }) => {
    const { repo, store } = repoWith([]);
    const id = repo.mainId;
    vi.stubEnv("XDG_RUNTIME_DIR", repo.main);
    const socketPath = socketPathFor(id);
    const now = Date.now();
    const old: DaemonRecord = {
      socketPath,
      startedAt: now - 60_000,
      heartbeatAt: now,
      heartbeatIntervalMs: 5_000,
      squealVersion: identity === "same-time-version" ? squealVersion() : "0.1.0",
      token: "old",
    };
    const next = {
      ...old,
      startedAt: identity === "distinct" ? now - 1_000 : old.startedAt,
      squealVersion: squealVersion(),
      token: "new",
    };
    store.worktrees.setDaemon(id, record === null ? null : old);
    store.meta.set(daemonExitMetaKey(id), handoffFrom(old));
    claimHandoff(store, id, {
      from: handoffFrom(old),
      to: next.squealVersion,
      at: now,
      attempt: "hook",
    });
    const lock = acquireDaemonLock(lockFileFor(repo.commonDir, id));
    if (lock === null) throw new Error("lock already taken");
    const stops: string[] = [];
    const spawn = vi.spyOn(ensure, "ensureDaemon").mockResolvedValue("spawned");
    const answer = (daemon: DaemonRecord, pid: number, phase: string) => ({
      ok: true,
      type: "ping",
      root: repo.main,
      worktreeId: id,
      pid,
      phase,
      startedAt: daemon.startedAt,
      squealVersion: daemon.squealVersion,
    });
    const pings = [answer(next, 222, "starting")];
    let waitPings = 0;
    const successorPath = listener === "successor" ? socketPath : `${socketPath}.new`;
    function replace() {
      if (socketPath !== successorPath) renameSync(successorPath, socketPath);
      if (register === "during-wait") waitPings = 2;
      else registerNext();
    }
    function registerNext() {
      store.transaction(() => {
        store.worktrees.setDaemon(id, next);
        store.meta.delete(daemonExitMetaKey(id));
        clearHandoff(store, id);
      });
      pings[0] = answer(next, 222, "ready");
    }
    try {
      await fakeDaemon(successorPath, { ping: pings }, (type) => {
        if (type === "stop") stops.push("successor");
        // The first wait probe must not return success on a ping alone.
        if (type === "ping" && waitPings > 0 && --waitPings === 0) registerNext();
      });
      if (listener !== "successor") {
        let discovered = false;
        const phase = listener === "predecessor-ready" ? "ready" : "stopping";
        await fakeDaemon(socketPath, { ping: [answer(old, 111, phase)] }, (type) => {
          // The socket lookup pings first. Replace during the decision ping,
          // before the client can take a registration from the new daemon.
          if (type === "ping" && register === "during-stopping-ping") {
            if (discovered) replace();
            discovered = true;
          }
          if (type !== "stop") return;
          stops.push("predecessor");
          if (register === "on-stop") replace();
        });
      }
      // Interleave with the real store read, without sleeps.
      const read = snapshot.readDaemonLiveness;
      vi.spyOn(snapshot, "readDaemonLiveness").mockImplementationOnce((...args) => {
        const result = read(...args);
        if (register === "after-liveness" || register === "during-wait") replace();
        return result;
      });
      let stdout = "";
      let stderr = "";
      const exit = await startCommand(
        [],
        {
          cwd: repo.main,
          stdout: (s) => {
            stdout += s;
          },
          stderr: (s) => {
            stderr += s;
          },
        },
        { socketMs: 500, lockMs: 500, leftoversMs: 0 },
      );
      const current = store.worktrees.get(id)?.daemon;
      const serving = await requestDaemon(socketPath, { type: "ping" }, 2_000);
      expect(
        {
          stops,
          newWaiters: spawn.mock.calls.filter(([, options]) => options?.awaitLockMs !== undefined)
            .length,
          claim: readHandoff(store, id),
          serving:
            current?.token === next.token &&
            serving.ok &&
            serving.type === "ping" &&
            serving.pid === 222 &&
            serving.phase === "ready"
              ? "successor"
              : null,
          exit,
        },
        stderr,
      ).toEqual(expected);
      expect(stdout).toContain(`after the ${old.squealVersion} daemon handed over`);
      expect(stdout).not.toContain("handing over");
    } finally {
      lock.release();
    }
  });
});
