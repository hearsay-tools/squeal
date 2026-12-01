import { describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { createRecoveringRunner } from "../../src/core/daemon/runner.js";
import {
  healsOnLease,
  healsOnRecovery,
  mergedNotRun,
  NotRunError,
  notRunOf,
  notRunReport,
  notRunText,
} from "../../src/core/not-run.js";
import { tryRunner } from "../../src/core/scheduler/context.js";
import { block, type Failures, failed } from "../../src/core/scheduler/failures.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import {
  readUnknownFiles,
  UNKNOWN_FILES_KEPT,
  unknownFilesMetaKey,
} from "../../src/core/scheduler/unknown-files.js";
import { readStatusDaemonNotes } from "../../src/core/status/remote-status.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { RunEnd, RunnerAdapter, RunReport } from "../../src/core/types/runner.js";
import { declareTraits } from "../../src/core/types/runner-traits.js";
import { worktreeMetaKey } from "../../src/core/types/store.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import {
  type CatchUpFile,
  type CatchUpRunner,
  type CatchUpSide,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { SLOW } from "./cleanup.js";
import { A as PROBE_A, NOTHING as PROBE_NOTHING, probeHost } from "./request-intake-probe.js";

/*
 * Row 026-32 (gh-283), row 026-73: a remote runner's outage or lease wait
 * leaves the files it ran `unknown` at their key, which no edit moves. Once
 * the remote reconnects or a lease is claimed the daemon queues them again
 * with `Scheduler.requeueUnknown`, deciding from the recorded `NotRunReason`
 * value alone; a timeout, a crash of the file's own, a sentence without a
 * `notRun` value, or a blocked file without a matching reason stay as they are.
 */

const UNREACHABLE: NotRunReason = { kind: "remote-unreachable", remote: "box" };
const OUTAGE = notRunText(UNREACHABLE);
const CRASH = "worker exited with code 1";

const FILES = ["a", "b", "c"].map((name) => ({
  path: `test/${name}.test.ts`,
  ms: 1,
  imports: [`src/${name}.ts`],
}));
const [A, B, C] = FILES.map((file) => file.path) as [string, string, string];

interface Faulty {
  readonly side: CatchUpSide;
  /** Runs holding one of these return that exact report. */
  readonly reports: Map<string, RunReport>;
  /** Runs holding one of these end with the remote's outage. */
  readonly outage: Set<string>;
  /** The not-run reason those runs report. */
  outageReason: NotRunReason;
  /** Runs holding one of these time out. */
  readonly timesOut: Set<string>;
  /** Runs holding one of these crash on their own, the remote reachable. */
  readonly crashes: Set<string>;
  /** Closure calls fail while set. */
  closureFails: boolean;
}

function ended(
  _files: readonly TestFileRef[],
  end: RunEnd,
  failure: string | null,
  notRun?: NotRunReason,
): RunReport {
  return {
    end,
    durationMs: 1,
    completedFiles: [],
    results: [],
    fileErrors: [],
    failure,
    ...(notRun === undefined ? {} : { notRun }),
  };
}

function faultySide(
  files: readonly CatchUpFile[] = FILES,
  tierSize = 1,
  runnerGate?: RunnerGate,
): Faulty {
  const faulty = {
    reports: new Map<string, RunReport>(),
    outage: new Set<string>(),
    outageReason: UNREACHABLE,
    timesOut: new Set<string>(),
    crashes: new Set<string>(),
    closureFails: false,
  };
  const wrap = (runner: CatchUpRunner): RunnerAdapter =>
    new Proxy(runner, {
      get(target, prop, receiver) {
        const value = Reflect.get(target, prop, receiver) as unknown;
        if (typeof value !== "function") return value;
        const method = value as (...args: unknown[]) => Promise<unknown>;
        return async (...args: unknown[]) => {
          if (prop === "closure" && faulty.closureFails) throw new Error("remote gone");
          if (prop === "run") {
            const files = args[0] as readonly TestFileRef[];
            for (const file of files) {
              const report = faulty.reports.get(file.path);
              if (report !== undefined) return report;
            }
            if (files.some((f) => faulty.outage.has(f.path)))
              return notRunReport(faulty.outageReason);
            if (files.some((f) => faulty.timesOut.has(f.path)))
              return ended(files, "timed-out", null);
            if (files.some((f) => faulty.crashes.has(f.path)))
              return ended(files, "crashed", CRASH);
          }
          return method.apply(target, args);
        };
      },
    });
  const repo = catchUpRepo(files);
  const side = catchUpSide(repo, repo.main, {
    files,
    hostSlots: 1,
    tierSize,
    policy: RUN_MISSING,
    wrapRunner: wrap,
    ...(runnerGate === undefined ? {} : { scheduler: { runnerGate } }),
  });
  return Object.assign(faulty, { side });
}

const reasonOf = (f: Faulty, path: string) =>
  [...readUnknownFiles(f.side.store, f.side.worktreeId).values()].find(
    (entry) => entry.testFile.path === path,
  )?.reason;

/** A side where `A` is `unknown` for the outage and `B` for a timeout; `C` passes. */
async function outageLeft(): Promise<Faulty> {
  const f = faultySide();
  await f.side.scheduler.start();
  await f.side.quiet();
  for (const path of [A, B, C]) expect(f.side.current(path)).toBe(true);
  f.outage.add(A);
  f.timesOut.add(B);
  await f.side.edit("watch", "src/a.ts", "src/b.ts");
  await f.side.quiet();
  expect(reasonOf(f, A)).toBe(OUTAGE);
  expect(reasonOf(f, B)).toMatch(/time/);
  expect(f.side.current(A)).toBe(false);
  expect(f.side.current(B)).toBe(false);
  expect(f.side.current(C)).toBe(true);
  return f;
}

describe("Scheduler.requeueUnknown (row 026-32)", SLOW, () => {
  it(
    "queues a file by its recorded notRun value and ignores a matching sentence without notRun (row 026-73)",
    SLOW,
    async () => {
      const f = faultySide();
      await f.side.scheduler.start();
      await f.side.quiet();
      for (const path of [A, B, C]) expect(f.side.current(path)).toBe(true);

      const unreachable: NotRunReason = { kind: "remote-unreachable", remote: "box" };
      f.reports.set(A, notRunReport(unreachable));
      f.reports.set(B, ended([], "crashed", notRunText(unreachable)));
      await f.side.edit("watch", "src/a.ts", "src/b.ts");
      await f.side.quiet();
      expect(reasonOf(f, A)).toBe(notRunText(unreachable));
      expect(reasonOf(f, B)).toBe(notRunText(unreachable));
      expect(f.side.current(A)).toBe(false);
      expect(f.side.current(B)).toBe(false);

      const runsA = f.side.runner.runsOf(A).length;
      const runsB = f.side.runner.runsOf(B).length;
      f.reports.clear();

      expect(await f.side.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(1);
      await f.side.quiet();

      expect(f.side.runner.runsOf(A).length).toBe(runsA + 1);
      expect(f.side.current(A)).toBe(true);
      expect(f.side.runner.runsOf(B).length).toBe(runsB);
      expect(f.side.current(B)).toBe(false);
    },
  );

  it(
    "a report whose parts gave a refusal and a full pool that waits is queued by a lease claim and by a recovery (review 0.1.684 B2)",
    SLOW,
    async () => {
      const refused: NotRunReason = { kind: "remote-refused", remote: "box", why: "disk full" };
      const waits: NotRunReason = {
        kind: "pool-full",
        remote: "box",
        pool: "lan-1",
        counts: "2/2",
        whenFull: "wait",
      };
      // Either order of the parts, as the report merge leaves them.
      for (const [first, second, heals] of [
        [refused, waits, healsOnLease],
        [waits, refused, healsOnRecovery],
      ] as const) {
        const f = faultySide();
        await f.side.scheduler.start();
        await f.side.quiet();
        const several = mergedNotRun([first, second]);
        if (several === undefined) throw new Error("no reason");
        f.reports.set(A, { ...notRunReport(first), notRun: several });
        await f.side.edit("watch", "src/a.ts");
        await f.side.quiet();
        expect(f.side.current(A)).toBe(false);
        const runs = f.side.runner.runsOf(A).length;
        f.reports.clear();

        expect(await f.side.scheduler.requeueUnknown?.(heals)).toBe(1);
        await f.side.quiet();
        expect(f.side.runner.runsOf(A).length).toBe(runs + 1);
        expect(f.side.current(A)).toBe(true);
        await f.side.scheduler.close?.();
      }
    },
  );

  it(
    "queues lost, refused and full-pool files on recovery, and ignores decision 4's unbound summary",
    SLOW,
    async () => {
      const files = ["a", "b", "c", "d"].map((name) => ({
        path: `test/${name}.test.ts`,
        ms: 1,
        imports: [`src/${name}.ts`],
      }));
      const [fA, fB, fC, fD] = files.map((file) => file.path) as [string, string, string, string];
      const f = faultySide(files);
      await f.side.scheduler.start();
      await f.side.quiet();
      for (const path of [fA, fB, fC, fD]) expect(f.side.current(path)).toBe(true);

      f.reports.set(
        fA,
        notRunReport({
          kind: "remote-lost",
          remote: "box",
          files: 1,
          why: "the host ended",
          whenLost: "not-run",
        }),
      );
      f.reports.set(
        fB,
        notRunReport({ kind: "remote-refused", remote: "box", why: "degraded disk" }),
      );
      f.reports.set(
        fC,
        notRunReport({
          kind: "pool-full",
          remote: "box",
          pool: "lan-1",
          counts: "2/2",
          whenFull: "not-run",
        }),
      );
      // Decision 4: an unbound summary that happens to contain `remote box unreachable` is not queued.
      f.reports.set(
        fD,
        notRunReport({
          kind: "unbound",
          summary:
            'stack dormant: no pool free (lan-1 unreachable (remote box unreachable)); not run until the next code edit or squeal run (whenFull "not-run")',
          waitsForLease: false,
          call: "run",
        }),
      );
      await f.side.edit("watch", "src/a.ts", "src/b.ts", "src/c.ts", "src/d.ts");
      await f.side.quiet();
      for (const path of [fA, fB, fC, fD]) expect(f.side.current(path)).toBe(false);

      const runsD = f.side.runner.runsOf(fD).length;
      f.reports.clear();
      expect(await f.side.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(3);
      await f.side.quiet();

      expect(f.side.current(fA)).toBe(true);
      expect(f.side.current(fB)).toBe(true);
      expect(f.side.current(fC)).toBe(true);
      expect(f.side.current(fD)).toBe(false);
      expect(f.side.runner.runsOf(fD).length).toBe(runsD);
    },
  );

  it(
    "queues lease-wait files when a lease is claimed, and leaves non-lease reasons unknown",
    SLOW,
    async () => {
      const gate = new RunnerGate(() => DEFAULT_POLICY);
      const f = faultySide(FILES, 1, gate);
      await f.side.scheduler.start();
      await f.side.quiet();
      for (const path of [A, B, C]) expect(f.side.current(path)).toBe(true);

      f.reports.set(
        A,
        notRunReport({
          kind: "pool-full",
          remote: "box",
          pool: "lan-1",
          counts: "1/1",
          whenFull: "wait",
        }),
      );
      f.reports.set(
        B,
        notRunReport({
          kind: "unbound",
          summary: "stack dormant: waiting for lease: local 1/1",
          waitsForLease: true,
          call: "run",
        }),
      );
      f.reports.set(C, notRunReport(UNREACHABLE));
      await f.side.edit("watch", "src/a.ts", "src/b.ts", "src/c.ts");
      await f.side.quiet();
      for (const path of [A, B, C]) expect(f.side.current(path)).toBe(false);

      const runsC = f.side.runner.runsOf(C).length;
      f.reports.clear();
      // A lease claim notifies the gate (`remoteBound`), which queues `healsOnLease` files again.
      gate.remoteBound();
      await f.side.quiet();

      expect(f.side.current(A)).toBe(true);
      expect(f.side.current(B)).toBe(true);
      expect(f.side.current(C)).toBe(false);
      expect(f.side.runner.runsOf(C).length).toBe(runsC);
      expect(await f.side.scheduler.requeueUnknown?.(healsOnLease)).toBe(0);
    },
  );

  it("drops a report's notRun reason when the run timed out (rule 3)", SLOW, async () => {
    const f = faultySide();
    await f.side.scheduler.start();
    await f.side.quiet();
    expect(f.side.current(A)).toBe(true);

    const lost: NotRunReason = {
      kind: "remote-lost",
      remote: "box",
      files: 1,
      why: "the host ended",
      whenLost: "not-run",
    };
    f.reports.set(A, ended([], "timed-out", notRunText(lost), lost));
    await f.side.edit("watch", "src/a.ts");
    await f.side.quiet();
    expect(reasonOf(f, A)).toMatch(/time/);
    expect(f.side.current(A)).toBe(false);

    const runsA = f.side.runner.runsOf(A).length;
    f.reports.clear();
    expect(await f.side.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(0);
    expect(await f.side.scheduler.requeueUnknown?.(() => true)).toBe(0);
    await f.side.quiet();
    expect(f.side.runner.runsOf(A).length).toBe(runsA);
    expect(f.side.current(A)).toBe(false);
  });

  it("records a planning failure's NotRunError on file state through tryRunner, block, recovering and composite runners (rule 4)", async () => {
    const reason: NotRunReason = {
      kind: "not-planned",
      remote: "box",
      state: "unreachable",
      why: "the host ended",
      since: "2026-11-30T10:00:00.000Z",
    };
    const traits = declareTraits({});
    const inner: RunnerAdapter = {
      name: "vitest",
      adapterVersion: "1",
      traits,
      invalidate: async () => ({ recreatedProjects: [] }),
      affected: async () => ({ direct: [], transitive: [] }),
      closure: async () => {
        throw new NotRunError(reason);
      },
      enumerate: async () => [],
      testFiles: async () => [PROBE_A],
      environment: async () => [
        {
          project: PROBE_A.project,
          runnerName: "vitest",
          runnerVersion: "1",
          adapterVersion: "1",
          resolvedConfig: "{}",
          files: [],
        },
      ],
      run: async () => notRunReport(reason),
      close: async () => {},
    };
    const recovering = createRecoveringRunner({
      name: "vitest",
      adapterVersion: "1",
      traits,
      create: async () => inner,
      onFailure: () => {},
    });
    const gate = new RunnerGate(() => DEFAULT_POLICY);
    const composite = createCompositeRunner([recovering], [], gate);

    const p = probeHost();
    p.ledger.settle([PROBE_A], PROBE_NOTHING);
    const failures: Failures = new Map();
    const notes: string[] = [];
    const result = await tryRunner(
      { note: (text) => notes.push(text) },
      `closure of ${PROBE_A.path}`,
      () => composite.closure(PROBE_A),
      (why, notRun) => failed(failures, PROBE_A.project, why, notRun),
    );
    expect(result).toBeNull();
    expect(notes).toEqual([`runner closure of ${PROBE_A.path} failed: ${notRunText(reason)}`]);
    block(p.ledger, failures);

    const state = p.ledger.file(PROBE_A);
    expect(state?.blocked).toBe(`runner closure of ${PROBE_A.path} failed: ${notRunText(reason)}`);
    expect(state?.blockedNotRun).toStrictEqual(reason);
    expect(state?.unknownNotRun).toStrictEqual(reason);

    // Also when creation itself rejects with a NotRunError: `createRecoveringRunner` wraps with `{ cause }`.
    const failingCreate = createRecoveringRunner({
      name: "vitest",
      adapterVersion: "1",
      traits,
      create: async () => {
        throw new NotRunError(reason);
      },
      onFailure: () => {},
    });
    let caught: NotRunReason | null = null;
    await tryRunner(
      { note: () => {} },
      "environment",
      () => failingCreate.environment(),
      (_why, notRun) => {
        caught = notRun;
      },
    );
    expect(caught).toStrictEqual(reason);
    expect(notRunOf(await failingCreate.environment().catch((e: unknown) => e))).toStrictEqual(
      reason,
    );
    await composite.close();
  });

  it("queues again only the files the outage left unknown, which then pass", SLOW, async () => {
    const f = await outageLeft();
    // Nothing moved their keys: they stay unknown, never queued again on their own.
    await f.side.quiet();
    const runsA = f.side.runner.runsOf(A).length;
    const runsB = f.side.runner.runsOf(B).length;
    const runsC = f.side.runner.runsOf(C).length;

    // The remote reconnects; the timeout is still a timeout.
    f.outage.clear();
    expect(await f.side.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(1);
    await f.side.quiet();

    expect(f.side.runner.runsOf(A).length).toBe(runsA + 1);
    expect(f.side.current(A)).toBe(true);
    expect(f.side.runner.runsOf(B).length).toBe(runsB);
    expect(f.side.current(B)).toBe(false);
    expect(reasonOf(f, B)).toMatch(/time/);
    expect(f.side.runner.runsOf(C).length).toBe(runsC);

    // Nothing left that matches.
    expect(await f.side.scheduler.requeueUnknown?.(healsOnRecovery)).toBe(0);
  });

  it("queues nothing for a reason that does not match", SLOW, async () => {
    const f = await outageLeft();
    const runsA = f.side.runner.runsOf(A).length;
    f.outage.clear();
    expect(await f.side.scheduler.requeueUnknown?.(() => false)).toBe(0);
    await f.side.quiet();
    expect(f.side.runner.runsOf(A).length).toBe(runsA);
    expect(f.side.current(A)).toBe(false);
  });

  it("leaves a blocked file to its runner's recovery", SLOW, async () => {
    const f = faultySide();
    await f.side.scheduler.start();
    await f.side.quiet();
    f.closureFails = true;
    await f.side.edit("watch", "src/c.ts");
    await f.side.quiet();
    expect(reasonOf(f, C)).toMatch(/closure of test\/c\.test\.ts failed/);
    expect(await f.side.scheduler.requeueUnknown?.(() => true)).toBe(0);
  });

  it("queues nothing once closed", SLOW, async () => {
    const f = await outageLeft();
    await f.side.scheduler.close();
    expect(await f.side.scheduler.requeueUnknown?.(() => true)).toBe(0);
  });

  it("heals every outage file past the stored sample's cap (review 0.1.637 B2)", SLOW, async () => {
    const count = UNKNOWN_FILES_KEPT + 4;
    const many = Array.from({ length: count }, (_, i) => ({
      path: `test/many-${i}.test.ts`,
      ms: 1,
      imports: ["src/shared.ts"],
    }));
    const own = (name: string): CatchUpFile => ({
      path: `test/${name}.test.ts`,
      ms: 1,
      imports: [`src/${name}.ts`],
    });
    const timeout = own("timeout");
    const crash = own("crash");
    const f = faultySide([...many, timeout, crash], 512);
    f.outageReason = UNREACHABLE;
    const unknownLeft = () => many.filter((file) => !f.side.current(file.path)).length;
    await f.side.scheduler.start();
    await f.side.quiet();
    expect(unknownLeft()).toBe(0);

    // Each cause ends its own run: the unrelated files are edited one at a time.
    f.timesOut.add(timeout.path);
    await f.side.edit("watch", "src/timeout.ts");
    await f.side.quiet();
    f.crashes.add(crash.path);
    await f.side.edit("watch", "src/crash.ts");
    await f.side.quiet();
    for (const file of many) f.outage.add(file.path);
    await f.side.edit("watch", "src/shared.ts");
    await f.side.quiet();
    expect(unknownLeft()).toBe(count);
    expect(f.side.current(timeout.path)).toBe(false);
    expect(f.side.current(crash.path)).toBe(false);
    // The stored sample keeps only the newest entries: it cannot name every outage file.
    expect(readUnknownFiles(f.side.store, f.side.worktreeId).size).toBe(UNKNOWN_FILES_KEPT);

    f.outage.clear();
    const healed = await f.side.scheduler.requeueUnknown?.(healsOnRecovery);
    expect(healed).toBe(count);
    await f.side.quiet();
    expect(unknownLeft()).toBe(0);
    expect(f.side.current(timeout.path)).toBe(false);
    expect(f.side.current(crash.path)).toBe(false);
    expect(await f.side.scheduler.requeueUnknown?.(() => false)).toBe(0);
  });

  it("stores a run report's notRun reason in readUnknownFiles (row 026-74)", SLOW, async () => {
    const f = await outageLeft();
    const entry = [...readUnknownFiles(f.side.store, f.side.worktreeId).values()].find(
      (record) => record.testFile.path === A,
    );
    expect(entry?.notRun).toEqual(UNREACHABLE);
  });

  it(
    "writes explicit notRun: null for non-not-run failures in unknownFiles, unknownRuns and failed listing notes (row 026-79)",
    SLOW,
    async () => {
      const quotedRun = `crash quoting: ${OUTAGE}`;
      const f = faultySide();
      await f.side.scheduler.start();
      await f.side.quiet();
      f.reports.set(A, ended([{ project: "", path: A }], "crashed", quotedRun));
      await f.side.edit("watch", "src/a.ts");
      await f.side.quiet();

      const rawFiles = JSON.parse(
        f.side.store.meta.get(unknownFilesMetaKey(f.side.worktreeId)) ?? "[]",
      ) as Record<string, unknown>[];
      const rawFile = rawFiles.find((e) => (e.testFile as { path: string }).path === A);
      expect(rawFile?.notRun).toBeNull();

      const entry = [...readUnknownFiles(f.side.store, f.side.worktreeId).values()].find(
        (record) => record.testFile.path === A,
      );
      expect(entry?.reason).toBe(quotedRun);
      expect(entry?.notRun).toBeUndefined();
      expect("notRun" in (entry ?? {})).toBe(false);

      const runRecord = f.side.store.failures
        .unknownRuns(f.side.worktreeId)
        .find((r) => r.testFile.path === A);
      expect(runRecord?.reason).toBe(quotedRun);
      expect(runRecord?.notRun).toBeNull();

      // Failed listing note from a plain Error quoting a not-run sentence writes `notRun: null` and reads no reason.
      const quotedPlan =
        'crash quoting: remote box refused: disk full; not planned here (whenLost "not-run")';
      const repo = catchUpRepo(FILES);
      const listingSide = catchUpSide(repo, repo.main, {
        files: FILES,
        hostSlots: 1,
        tierSize: 1,
        policy: RUN_MISSING,
        wrapRunner: (runner) =>
          new Proxy(runner, {
            get(target, prop, receiver) {
              if (prop === "testFiles") {
                return async () => {
                  throw new Error(quotedPlan);
                };
              }
              const value = Reflect.get(target, prop, receiver) as unknown;
              return typeof value === "function" ? value.bind(target) : value;
            },
          }),
      });
      await listingSide.scheduler.start();
      await listingSide.quiet();

      const rawNotes = JSON.parse(
        listingSide.store.meta.get(worktreeMetaKey("notes", listingSide.worktreeId)) ?? "[]",
      ) as Record<string, unknown>[];
      const listingRaw = rawNotes.find(
        (n) => typeof n.text === "string" && n.text.startsWith("runner testFiles failed: "),
      );
      expect(listingRaw?.notRun).toBeNull();

      const readNotes = readStatusDaemonNotes(listingSide.store, listingSide.worktreeId);
      const listingNote = readNotes.find((n) => n.text.startsWith("runner testFiles failed: "));
      expect(listingNote?.text).toBe(`runner testFiles failed: ${quotedPlan}`);
      expect(listingNote?.notRun).toBeUndefined();
      expect("notRun" in (listingNote ?? {})).toBe(false);
    },
  );
});
