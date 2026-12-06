import { fork } from "node:child_process";
import { once } from "node:events";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it, onTestFinished } from "vitest";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { askNamedRunsTelling } from "../../src/cli/status-wait-ask-store.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { NotRunError } from "../../src/core/not-run.js";
import { outageWorkInFlight, readOutageWork } from "../../src/core/retry/outage-work.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../src/core/types/common.js";
import { daemonIncarnation } from "../../src/core/types/daemon.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { catchUpSide } from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";
import { A, B, lostReason, lostThenBack, until } from "./recovery-fixture.js";

/*
 * Row 026-108 R3 (review 0.1.762, B2-R2): the daemon's record of outage
 * work in flight names the daemon that wrote it. A wait already open when
 * that daemon dies, and a successor that serves the worktree and does
 * nothing for it, held to its deadline: the dead daemon's record never
 * ended. Now the wait counts the record only while its writer is the
 * daemon registered on the worktree, and ends UNKNOWN with the retry.
 */

const PREDECESSOR = fileURLToPath(new URL("./recovery-predecessor.ts", import.meta.url));
const EXEC_ARGV = ["--import", import.meta.resolve("tsx"), "--disable-warning=ExperimentalWarning"];
const DOWN =
  "agent37: unreachable (the host ended); background and edit runs of vitest; planning remote; environment match-local";
const DEADLINE_MS = 15_000;
const PLANNING = new Set(["testFiles", "closure", "affected"]);

describe("a named wait across its daemon's death (row 026-108 R3)", SLOW, () => {
  it(
    "ends UNKNOWN with the retry once a dead predecessor's work is all the record shows",
    SLOW,
    async () => {
      // A and B blocked by the lost remote, A's run asked and stored; the setup daemon gone.
      const { s } = await lostThenBack();
      await s.scheduler.close();
      s.stopBeat();
      const pool = mkdtempSync(join(tmpdir(), "squeal-r3-pool-"));
      onTestFinished(() => rmSync(pool, { recursive: true, force: true }));
      const poolDir = join(pool, "squeal-uid");

      // The predecessor: a daemon of its own process, registered on the worktree.
      const child = fork(PREDECESSOR, [s.root, s.worktreeId, poolDir, "predecessor"], {
        execArgv: EXEC_ARGV,
        stdio: ["ignore", "ignore", "pipe", "ipc"],
      });
      let errors = "";
      child.stderr?.on("data", (d: Buffer) => {
        errors += d.toString();
      });
      const messages: { kind: string }[] = [];
      child.on("message", (m) => messages.push(m as { kind: string }));
      onTestFinished(async () => {
        if (child.exitCode !== null || child.signalCode !== null) return;
        const exited = once(child, "exit");
        child.kill("SIGKILL");
        await exited;
      });
      const seen = (kind: string) => messages.some((m) => m.kind === kind);
      await until(() => seen("ready") || child.exitCode !== null, 30_000);
      if (child.exitCode !== null) throw new Error(`predecessor exited: ${errors}`);

      // A wait on A: its ask tells the predecessor, whose planning for it is held.
      const id = s.worktreeId as WorktreeId;
      const revision = s.store.revisions.latest(id)?.number;
      const synced = (): SyncState => ({
        state: "synced",
        revision: revision as never,
        incarnation: null,
      });
      const options = (tell: () => Promise<void>, timeoutMs: number) => ({
        timeoutMs,
        pollMs: 20,
        settleMs: 0,
        now: () => Date.now() as EpochMs,
        sync: (): DaemonSync => ({ current: synced, stop: () => {} }),
        ask: askNamedRunsTelling(tell),
      });
      let asks = 0;
      const started = Date.now();
      const waiting = waitForNamed(
        s.root as AbsolutePath,
        [A],
        options(async () => {
          asks++;
          child.send("retry");
          await until(() => seen("held"), 10_000);
        }, DEADLINE_MS),
      );
      await until(() => seen("held"), 10_000);
      const predecessor = daemonIncarnation(s.store.worktrees.get(id)?.daemon ?? null);
      expect(predecessor).not.toBeNull();
      expect(readOutageWork(s.store, id)?.until).toBeUndefined();
      expect(outageWorkInFlight(readOutageWork(s.store, id), predecessor)).toBe(true);

      // It dies in flight.
      const dead = once(child, "exit");
      child.kill("SIGKILL");
      await dead;
      expect(child.signalCode).toBe("SIGKILL");

      // A live successor: its environment answers once, then the remote refuses all planning.
      let environmentAnswered = false;
      let successorRuns = 0;
      const next = catchUpSide({ main: s.root, other: s.root, poolDir }, s.root, {
        files: [
          { path: A, ms: 1, imports: ["src/a.ts"] },
          { path: B, ms: 1, imports: ["src/b.ts"] },
        ],
        hostSlots: 1,
        token: "successor",
        wrapRunner: (runner) =>
          new Proxy(runner, {
            get(target, prop, receiver) {
              const value = Reflect.get(target, prop, receiver) as unknown;
              if (typeof value !== "function") return value;
              const method = value as (...args: unknown[]) => Promise<unknown>;
              return async (...args: unknown[]) => {
                if (prop === "run") successorRuns++;
                if (prop === "environment") {
                  if (environmentAnswered) throw new NotRunError(lostReason);
                  environmentAnswered = true;
                }
                if (PLANNING.has(String(prop))) throw new NotRunError(lostReason);
                return method.apply(target, args);
              };
            },
          }) as RunnerAdapter,
      });
      await next.scheduler.start();
      await next.quiet();
      writeRemoteSummary(next.store, id, DOWN);
      const successor = daemonIncarnation(next.store.worktrees.get(id)?.daemon ?? null);
      expect(successor).not.toBeNull();
      expect(successor).not.toBe(predecessor);
      expect(successorRuns).toBe(0);
      // The dead predecessor's record is still unended.
      const left = readOutageWork(next.store, id);
      expect(left?.until).toBeUndefined();

      const end = await waiting;
      const waitedMs = Date.now() - started;
      expect(asks).toBe(1);
      expect(end.outcome).toBe("settled");
      expect(waitedMs).toBeLessThan(DEADLINE_MS - 5_000);
      if (end.outcome !== "settled") return;
      expect(end.files.map((f) => f.state)).toEqual(["unknown"]);
      expect(namedText(end, Date.now() as EpochMs)).toContain(`\`squeal retry ${A}\``);
      // It no longer counts as in flight: its writer is not the daemon serving now.
      expect(outageWorkInFlight(left, successor)).toBe(false);

      // The control: a fresh wait whose ask tells the successor ends promptly too.
      const fresh = await waitForNamed(
        s.root as AbsolutePath,
        [A],
        options(async () => {
          void next.scheduler.requestRetries().catch(() => {});
        }, 7_000),
      );
      expect(fresh.outcome).toBe("settled");
      expect(fresh.waitedMs).toBeLessThan(5_000);
    },
  );
});
