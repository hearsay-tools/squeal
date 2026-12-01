import { type ChildProcess, spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { existsSync, readFileSync, rmSync } from "node:fs";
import { afterEach, describe, expect, it } from "vitest";
import { lastDeparture } from "../../src/core/delivery/expiry.js";
import { readHeader } from "../../src/core/state/header.js";
import type { HarnessProcess } from "../../src/core/types/store-records.js";
import { runHook } from "../../src/harness/claude-code/hooks.js";
import { findHarnessProcess } from "../../src/harness/shared/harness-process.js";
import type { AdapterHookDeps } from "../../src/harness/shared/hook.js";
import { recorded } from "../harness/helpers.js";
import { runMissingConfig } from "../helpers/baseline.js";
import {
  daemonSuite,
  delay,
  diagnose,
  type FixtureRepo,
  ping,
  readNoteRecords,
  readNotes,
  SLOW,
  type SpawnedProcess,
  waitFor,
  waitReady,
  withStore,
} from "./helpers.js";

/*
 * Lessons, defect 24, the human's rule, against a real daemon: when its last
 * session is gone (SessionEnd, or its harness process died) the daemon lets
 * a running tier finish and store, persists one note and exits, 3 s after;
 * a SessionStart within those 3 s keeps it. Hooks run in this process, so
 * each session names its harness process explicitly.
 *
 * Row 011-429: these cases check what the daemon did and in which order;
 * how soon after the grace, the tier or the heartbeat it exits is the
 * product's timer speed, which a loaded runner stretched past fixed bounds
 * (CI 45070126199, 45070829138). The timers' own test drives those limits
 * with a test clock (`departure-timers.test.ts`); here a ceiling only ends
 * a daemon that never exits.
 */

const suite = daemonSuite();
const { fixture, daemon } = suite;
const linux = process.platform === "linux";

const GONE_NOTE = /daemon stopped: no session registered for 3 s after its last one ended/;

const children: ChildProcess[] = [];
afterEach(() => {
  for (const child of children.splice(0)) child.kill("SIGKILL");
});

/** A process standing in for a harness: alive until killed. */
function harness(): ChildProcess & { pid: number } {
  const child = spawn("sleep", ["120"], { stdio: "ignore" });
  children.push(child);
  if (child.pid === undefined) throw new Error("sleep did not start");
  return child as ChildProcess & { pid: number };
}

function deps(repo: FixtureRepo, process: () => HarnessProcess | null): AdapterHookDeps {
  return { env: repo.env, ensureDaemon: async () => "alive", harnessProcess: process };
}

const self = () => findHarnessProcess({ ppid: process.pid });
const sessions = (repo: FixtureRepo) =>
  withStore(repo, (store) =>
    store.consumers.list(repo.worktreeId).map((r) => r.consumer.sessionId),
  );

async function start(repo: FixtureRepo, sessionId: string, d: AdapterHookDeps, source = "startup") {
  await runHook(
    "session-start",
    recorded("session-start", repo.root, { session_id: sessionId, source }),
    d,
  );
}

async function end(repo: FixtureRepo, sessionId: string, d: AdapterHookDeps) {
  await runHook("session-end", recorded("session-end", repo.root, { session_id: sessionId }), d);
}

/** Waits until the daemon has no work pending and every fixture check is current. */
async function idle(repo: FixtureRepo, spawned: SpawnedProcess): Promise<void> {
  try {
    await waitFor(
      () =>
        withStore(repo, (store) => {
          const { counts } = readHeader(store, repo.worktreeId);
          return counts.current >= 5 && counts.pending === 0;
        }),
      60_000,
      "the baseline done",
    );
  } catch (error) {
    throw new Error(`${(error as Error).message}\n${diagnose(repo, spawned)}`);
  }
}

async function exitWithin(spawned: SpawnedProcess, ms: number, repo: FixtureRepo) {
  const exit = await Promise.race([spawned.exited, delay(ms).then(() => null)]);
  if (exit === null) {
    throw new Error(`the daemon still runs after ${ms} ms\n${diagnose(repo, spawned)}`);
  }
  return exit;
}

describe("a daemon exits when its last session is gone (defect 24)", SLOW, () => {
  it("no sooner than 3 s after the last SessionEnd when idle, with one note", async () => {
    const repo = fixture({ "squeal.config.json": runMissingConfig() });
    const spawned = daemon(repo);
    await waitReady(repo, spawned);
    const d = deps(repo, self);
    await start(repo, "s1", d);
    await idle(repo, spawned);
    const notes = readNotes(repo).length;

    await end(repo, "s1", d);
    expect(sessions(repo)).toEqual([]);
    const left = withStore(repo, (store) => lastDeparture(store, repo.worktreeId));
    expect(await exitWithin(spawned, 30_000, repo)).toEqual({ code: 0, signal: null });
    const exited = Date.now();

    const added = readNoteRecords(repo).slice(notes);
    expect(added.map((n) => n.text)).toEqual([expect.stringMatching(GONE_NOTE)]);
    // Row 011-248: the grace is timed from the departure stamp to the stop note, the
    // shutdown's first write; what the shutdown takes after it is the runner's speed.
    const decided = added[0]?.at ?? Number.NaN;
    const waited = decided - (left ?? Number.NaN);
    const why = `the shutdown then took ${exited - decided} ms`;
    expect(waited, why).toBeGreaterThanOrEqual(3_000);
    expect(withStore(repo, (store) => store.worktrees.get(repo.worktreeId)?.daemon)).toBeNull();
    expect(existsSync(repo.socketPath)).toBe(false);
  });

  it("a SessionStart within the grace keeps it (/clear)", async () => {
    const repo = fixture({ "squeal.config.json": runMissingConfig() });
    const spawned = daemon(repo);
    await waitReady(repo, spawned);
    const d = deps(repo, self);
    await start(repo, "s1", d);
    await idle(repo, spawned);

    await end(repo, "s1", d);
    await delay(1_000);
    await start(repo, "s2", d, "clear");
    await delay(5_000);

    expect(spawned.child.exitCode).toBeNull();
    expect(await ping(repo.socketPath, 1_000)).not.toBeNull();
    await end(repo, "s2", d);
    expect(await exitWithin(spawned, 30_000, repo)).toEqual({ code: 0, signal: null });
  });

  it("with a tier running, exits right after that tier's results are stored", async () => {
    const marker = `/tmp/sq-tier-${randomUUID()}`;
    suite.cleanup(() => rmSync(marker, { force: true }));
    const slow = [
      'import { writeFileSync } from "node:fs";',
      'import { it } from "vitest";',
      'it("waits", async () => {',
      `  writeFileSync(${JSON.stringify(`${marker}.started`)}, "");`,
      "  await new Promise((resolve) => setTimeout(resolve, 6_000));",
      `  writeFileSync(${JSON.stringify(`${marker}.done`)}, String(Date.now()));`,
      "}, 30_000);",
      "",
    ].join("\n");
    const repo = fixture({ "test/slow.test.ts": slow, "squeal.config.json": runMissingConfig() });
    const spawned = daemon(repo);
    // Registered as soon as the socket answers, as SessionStart does, not after the baseline.
    await waitFor(() => ping(repo.socketPath, 500), 60_000, "a daemon serving");
    const d = deps(repo, self);
    await start(repo, "s1", d);
    await waitFor(() => existsSync(`${marker}.started`), 60_000, "the slow test running");

    await end(repo, "s1", d);
    expect(await exitWithin(spawned, 60_000, repo)).toEqual({ code: 0, signal: null });
    const exitedAt = Date.now();

    const doneAt = Number(readFileSync(`${marker}.done`, "utf8"));
    // The tier ended before the exit and its result is stored current; the one note is the
    // departure's, so the daemon waited for no other work than that tier.
    expect(exitedAt).toBeGreaterThanOrEqual(doneAt);
    const waits = withStore(repo, (store) =>
      store.knownStates
        .list(repo.worktreeId)
        .find((s) => JSON.stringify(s.check).includes("waits")),
    );
    expect(waits).toMatchObject({ outcome: "pass", validity: "current" });
    expect(readNotes(repo).filter((n) => GONE_NOTE.test(n))).toHaveLength(1);
  });

  it.runIf(linux)(
    "drops a session whose harness is SIGKILLed (no SessionEnd) and exits",
    async () => {
      const repo = fixture({ "squeal.config.json": runMissingConfig() });
      const spawned = daemon(repo);
      await waitReady(repo, spawned);
      const killed = harness();
      await start(
        repo,
        "s1",
        deps(repo, () => findHarnessProcess({ ppid: killed.pid })),
      );
      await idle(repo, spawned);
      expect(sessions(repo)).toEqual(["s1"]);

      killed.kill("SIGKILL");
      expect(await exitWithin(spawned, 30_000, repo)).toEqual({ code: 0, signal: null });
      expect(sessions(repo)).toEqual([]);
    },
  );

  it.runIf(linux)("a PID reused by another process does not count as the session", async () => {
    const repo = fixture({ "squeal.config.json": runMissingConfig() });
    const spawned = daemon(repo);
    await waitReady(repo, spawned);
    const live = harness();
    const real = findHarnessProcess({ ppid: live.pid });
    if (real === null) throw new Error("no harness process found");
    // The recorded harness started earlier than the process now holding its PID.
    const reused: HarnessProcess = { ...real, startTime: real.startTime - 1 };
    await start(
      repo,
      "s1",
      deps(repo, () => reused),
    );
    await idle(repo, spawned);

    expect(await exitWithin(spawned, 30_000, repo)).toEqual({ code: 0, signal: null });
    expect(live.exitCode).toBeNull();
    expect(sessions(repo)).toEqual([]);
  });

  it("a daemon that never had a session keeps the idle period (squeal start)", async () => {
    const repo = fixture({ "squeal.config.json": '{"daemon": {"idleExitMinutes": 0.15}}' });
    const started = performance.now();
    const spawned = daemon(repo);
    await waitReady(repo, spawned);
    await delay(5_000);
    expect(spawned.child.exitCode).toBeNull();

    expect(await exitWithin(spawned, 60_000, repo)).toEqual({ code: 0, signal: null });
    expect(performance.now() - started).toBeGreaterThan(9_000);
    expect(readNotes(repo).at(-1)).toMatch(
      /daemon stopped: idle for 9 s with no registered consumers/,
    );
  });
});
