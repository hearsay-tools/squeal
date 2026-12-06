import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, onTestFinished } from "vitest";
import { NotRunError, notRunReport, notRunText } from "../../src/core/not-run.js";
import { askNoResultRun, readRetries } from "../../src/core/retry/records.js";
import { readUnknownFiles } from "../../src/core/scheduler/unknown-files.js";
import type { RelativePath, WorktreeId } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import type { RunnerAdapter, RunnerClosure } from "../../src/core/types/runner.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { type CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";

/*
 * Row 026-108 S4, R1, R2: a remote that plans, lost under `whenLost:
 * "not-run"`, then back; its recovery's planning calls held, delayed or
 * answered with real import walks.
 */

export const SINCE = "2026-11-29T22:26:56.929Z";
export const lostReason: NotRunReason = {
  kind: "not-planned",
  remote: "agent37",
  state: "unreachable",
  why: "the host ended",
  since: SINCE,
};
const RUN_LOST_REASON: NotRunReason = {
  kind: "remote-lost",
  remote: "agent37",
  files: 1,
  why: "the host ended",
  whenLost: "not-run",
};

const FILES = ["a", "b"].map((name) => ({
  path: `test/${name}.test.ts`,
  ms: 1,
  imports: [`src/${name}.ts`],
}));
export const A = "test/a.test.ts";
export const B = "test/b.test.ts";
export const REF: TestFileRef = { project: "", path: A as never };
export const REF_B: TestFileRef = { project: "", path: B as never };
const PLANNING = new Set(["environment", "testFiles", "closure", "affected"]);

/** A promise settled from outside; settled at the test's end at the latest, so its cleanup ends. */
export function deferred() {
  let resolve: () => void = () => {};
  const promise = new Promise<void>((r) => {
    resolve = r;
  });
  onTestFinished(() => resolve());
  return { promise, resolve };
}

/**
 * A side whose runner is a remote that plans: `remote.down` rejects planning
 * with the outage; `remote.hold` makes each planning call wait for it first.
 * With `remote.graph`, a closure carries each walked file's imports by its
 * sha1 as the runner read it, and `remote.answerHold` holds a closure's
 * answer, already read, until its promise settles.
 */
export function side(runnerPartMs?: number) {
  let root = "";
  const remote = {
    down: false,
    running: true,
    hold: null as Promise<void> | null,
    /** Each planning call answers this long after it is asked. */
    delayMs: 0,
    /** Planning calls started while `hold` was set. */
    held: 0,
    planningCalls: 0,
    /** Each test file's imports, one hop; absent, closures carry no walk. */
    graph: null as Record<string, readonly string[]> | null,
    /** A closure of `path` waits for `gate` once its answer is read. */
    answerHold: null as { path: string; gate: Promise<void>; reached: boolean } | null,
    /** `runner.invalidate` waits for it first. */
    invalidateHold: null as Promise<void> | null,
  };
  const sha1 = (path: string) =>
    createHash("sha1")
      .update(readFileSync(join(root, path)))
      .digest("hex");
  const walked = (ref: TestFileRef, imports: readonly string[]): RunnerClosure => ({
    testFile: ref,
    paths: [ref.path, ...imports] as RelativePath[],
    imports: [
      { path: ref.path, sha1: sha1(ref.path), static: [...imports].sort(), dynamic: [] },
      ...imports.map((path) => ({ path, sha1: sha1(path), static: [], dynamic: [] })),
    ] as never,
  });
  const wrap = (runner: CatchUpRunner): RunnerAdapter =>
    new Proxy(runner, {
      get(target, prop, receiver) {
        const value = Reflect.get(target, prop, receiver) as unknown;
        if (typeof value !== "function") return value;
        const method = value as (...args: unknown[]) => Promise<unknown>;
        return async (...args: unknown[]) => {
          if (prop === "invalidate" && remote.invalidateHold !== null) await remote.invalidateHold;
          if (PLANNING.has(String(prop))) {
            remote.planningCalls++;
            if (remote.hold !== null) {
              remote.held++;
              await remote.hold;
            }
            if (remote.delayMs > 0)
              await new Promise((resolve) => setTimeout(resolve, remote.delayMs));
            if (remote.down) throw new NotRunError(lostReason);
          }
          if (prop === "run" && !remote.running) return notRunReport(RUN_LOST_REASON);
          if (prop === "closure" && remote.graph !== null) {
            const ref = args[0] as TestFileRef;
            const answer = walked(ref, remote.graph[ref.path] ?? []);
            const held = remote.answerHold;
            if (held !== null && held.path === ref.path) {
              held.reached = true;
              await held.gate;
            }
            return answer;
          }
          return method.apply(target, args);
        };
      },
    });
  const repo = catchUpRepo(FILES);
  const s = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 1,
    tierSize: 1,
    policy: RUN_MISSING,
    wrapRunner: wrap,
    ...(runnerPartMs === undefined ? {} : { runnerPartMs }),
  });
  root = s.root;
  const reasonOf = (path: string) =>
    [...readUnknownFiles(s.store, s.worktreeId).values()].find((f) => f.testFile.path === path)
      ?.reason;
  const keyOf = (path: string) =>
    s.store.testFileKeys.list(s.worktreeId).find((r) => r.testFile.path === path)?.key;
  const ask = () =>
    askNoResultRun(s.store, {
      testFile: REF,
      key: keyOf(A) as CheckKey,
      session: "s1",
      reason: "environment",
      at: Date.now(),
      worktreeId: s.worktreeId as WorktreeId,
    });
  return { s, remote, reasonOf, keyOf, ask };
}

export type RecoverySide = ReturnType<typeof side>;

/** Every file blocked by the lost remote, a run of A asked and stored; then the remote is back. */
export async function lostThenBack(runnerPartMs?: number): Promise<RecoverySide> {
  const t = side(runnerPartMs);
  const { s, remote } = t;
  await s.scheduler.start();
  await s.quiet();
  remote.running = false;
  await s.edit("watch", "src/a.ts");
  await s.quiet();
  remote.down = true;
  await s.edit("watch", "src/b.ts");
  await s.quiet();
  expect(t.reasonOf(A)).toContain(notRunText(lostReason));
  expect(t.reasonOf(B)).toContain(notRunText(lostReason));
  expect(t.ask().kind).toBe("queued");
  return t;
}

export const pending = (t: RecoverySide) => readRetries(t.s.store).filter((r) => r.end === null);

/** `promise` settled within `ms`: its value, or `"late"`. */
export async function within<T>(promise: Promise<T>, ms: number): Promise<T | "late"> {
  let timer: NodeJS.Timeout | undefined;
  const late = new Promise<"late">((resolve) => {
    timer = setTimeout(() => resolve("late"), ms);
  });
  try {
    return await Promise.race([promise, late]);
  } finally {
    clearTimeout(timer);
  }
}

/** Waits, a tick at a time up to `ms`, until `ok`. */
export async function until(ok: () => boolean, ms = 10_000): Promise<void> {
  const end = Date.now() + ms;
  while (!ok()) {
    if (Date.now() > end) throw new Error("condition not met in time");
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
}
