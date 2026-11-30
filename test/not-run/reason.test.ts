import { describe, expect, it } from "vitest";
import { reasonOutage } from "../../src/cli/remote-outage-text.js";
import { Flights } from "../../src/core/daemon/composite-flights.js";
import { merge } from "../../src/core/daemon/composite-runner.js";
import {
  healsOnLease,
  healsOnRecovery,
  NotRunError,
  notRunOf,
  notRunReport,
  notRunText,
  outageOf,
} from "../../src/core/not-run.js";
import { isLeaseWaitReason } from "../../src/core/runner-host/remote/summary.js";
import { isRemoteOutageReason } from "../../src/core/scheduler/outage-recovery.js";
import type { NotRunReason, Outage } from "../../src/core/types/not-run.js";
import type { RunEnd, RunnerAdapter, RunOptions, RunReport } from "../../src/core/types/runner.js";

/*
 * Row 026-72 (spec 026, research/not-run-reasons.md): the closed set of
 * not-run reasons, the report of a run that did not start, every not-run
 * sentence (copied from each writer as it was before the move), the error
 * carrier, the merge rule and the three questions.
 *
 * The bridge assertions verify that today's legacy sentence predicates
 * (`isRemoteOutageReason`, `isLeaseWaitReason`, `reasonOutage`) agree with
 * the structured questions on every rendered sentence, except decision 4's
 * dropped accident (`unbound` whose nested summary text contains `remote X
 * unreachable`). Rows 026-73 and 026-74 delete each bridge column when they
 * delete its legacy predicate.
 */

interface ReasonRow {
  readonly name: string;
  readonly reason: NotRunReason;
  readonly text: string;
  readonly end: RunEnd;
  readonly recovery: boolean;
  readonly lease: boolean;
  readonly outage: Outage | null;
  /** Decision 4: legacy `isRemoteOutageReason` matches an accidental nested substring. */
  readonly legacyRecoveryDiffers?: boolean;
}

const ROWS: readonly ReasonRow[] = [
  {
    name: "remote-unreachable",
    reason: { kind: "remote-unreachable", remote: "box" },
    text: 'remote box unreachable; not run here (whenLost "not-run")',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: { remote: "box", state: "unreachable", why: null, since: null },
  },
  {
    name: "remote-lost (whenLost not-run)",
    reason: {
      kind: "remote-lost",
      remote: "box",
      files: 3,
      why: "the host ended",
      whenLost: "not-run",
    },
    text: 'remote box unreachable during the run of 3 files (the host ended); not run here (whenLost "not-run"); waits retry once box reconnects or run squeal retry',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: { remote: "box", state: "unreachable", why: "the host ended", since: null },
  },
  {
    name: "remote-lost (whenLost not-run, inner parens in why)",
    reason: {
      kind: "remote-lost",
      remote: "box",
      files: 1,
      why: "the vitest runner host exited (signal SIGKILL)",
      whenLost: "not-run",
    },
    text: 'remote box unreachable during the run of 1 files (the vitest runner host exited (signal SIGKILL)); not run here (whenLost "not-run"); waits retry once box reconnects or run squeal retry',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: {
      remote: "box",
      state: "unreachable",
      why: "the vitest runner host exited (signal SIGKILL)",
      since: null,
    },
  },
  {
    name: "remote-lost (whenLost local)",
    reason: {
      kind: "remote-lost",
      remote: "box",
      files: 2,
      why: "the host ended",
      whenLost: "local",
    },
    text: "remote box unreachable during the run of 2 files",
    end: "crashed",
    recovery: true,
    lease: false,
    outage: null,
  },
  {
    name: "remote-refused",
    reason: { kind: "remote-refused", remote: "box", why: "degraded disk: 12 MB/s" },
    text: 'remote box refused (degraded disk: 12 MB/s); not run here (whenLost "not-run")',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: { remote: "box", state: "refused", why: "degraded disk: 12 MB/s", since: null },
  },
  {
    name: "pool-full (whenFull not-run, with counts)",
    reason: {
      kind: "pool-full",
      remote: "box",
      pool: "lan-1",
      counts: "2/2",
      whenFull: "not-run",
    },
    text: 'remote box unreachable: pool lan-1 full 2/2 (whenFull "not-run"); not run here',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: null,
  },
  {
    name: "pool-full (whenFull not-run, without counts)",
    reason: {
      kind: "pool-full",
      remote: "box",
      pool: "lan-1",
      whenFull: "not-run",
    },
    text: 'remote box unreachable: pool lan-1 full (whenFull "not-run"); not run here',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: null,
  },
  {
    // The lane runs here under `whenFull: "local"` and writes no reason; the sentence stays what `fullNow` gave.
    name: "pool-full (whenFull local, with counts)",
    reason: {
      kind: "pool-full",
      remote: "box",
      pool: "lan-1",
      counts: "2/2",
      whenFull: "local",
    },
    text: 'remote box unreachable: pool lan-1 full 2/2 (whenFull "local"); not run here',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: null,
  },
  {
    name: "pool-full (whenFull wait, with counts)",
    reason: {
      kind: "pool-full",
      remote: "box",
      pool: "lan-1",
      counts: "2/2",
      whenFull: "wait",
    },
    text: 'remote box unreachable: pool lan-1 full 2/2, waiting for lease (whenFull "wait"); not run here',
    end: "crashed",
    recovery: true,
    lease: true,
    outage: null,
  },
  {
    name: "pool-full (whenFull wait, without counts)",
    reason: {
      kind: "pool-full",
      remote: "box",
      pool: "lan-1",
      whenFull: "wait",
    },
    text: 'remote box unreachable: pool lan-1 full, waiting for lease (whenFull "wait"); not run here',
    end: "crashed",
    recovery: true,
    lease: true,
    outage: null,
  },
  {
    name: "unbound (run, not waiting for lease)",
    reason: {
      kind: "unbound",
      summary:
        'stack dormant: no pool free (local full 2/2); not run until the next code edit or squeal run (whenFull "not-run")',
      waitsForLease: false,
      call: "run",
    },
    text: 'remote stack dormant: no pool free (local full 2/2); not run until the next code edit or squeal run (whenFull "not-run"); not run here',
    end: "crashed",
    recovery: false,
    lease: false,
    outage: null,
  },
  {
    name: "unbound (run, waiting for lease)",
    reason: {
      kind: "unbound",
      summary: "stack dormant: waiting for lease: local 2/2, lan-1 unreachable",
      waitsForLease: true,
      call: "run",
    },
    text: "remote stack dormant: waiting for lease: local 2/2, lan-1 unreachable; not run here",
    end: "crashed",
    recovery: false,
    lease: true,
    outage: null,
  },
  {
    name: "unbound (plan, not waiting for lease)",
    reason: {
      kind: "unbound",
      summary:
        'stack dormant: no pool free (local full 2/2); not run until the next code edit or squeal run (whenFull "not-run")',
      waitsForLease: false,
      call: "plan",
    },
    text: 'remote stack dormant: no pool free (local full 2/2); not run until the next code edit or squeal run (whenFull "not-run"); not planned here',
    end: "crashed",
    recovery: false,
    lease: false,
    outage: null,
  },
  {
    name: "unbound (plan, waiting for lease)",
    reason: {
      kind: "unbound",
      summary: "stack dormant: waiting for lease: local 2/2",
      waitsForLease: true,
      call: "plan",
    },
    text: "remote stack dormant: waiting for lease: local 2/2; not planned here",
    end: "crashed",
    recovery: false,
    lease: true,
    outage: null,
  },
  {
    name: "unbound (decision 4: nested remote unreachable accident dropped)",
    reason: {
      kind: "unbound",
      summary:
        'stack dormant: no pool free (lan-1 unreachable (remote box unreachable)); not run until the next code edit or squeal run (whenFull "not-run")',
      waitsForLease: false,
      call: "run",
    },
    text: 'remote stack dormant: no pool free (lan-1 unreachable (remote box unreachable)); not run until the next code edit or squeal run (whenFull "not-run"); not run here',
    end: "crashed",
    recovery: false,
    lease: false,
    outage: null,
    legacyRecoveryDiffers: true,
  },
  {
    name: "not-planned (not connected)",
    reason: {
      kind: "not-planned",
      remote: "box",
      state: "not connected",
      why: "waiting to connect",
    },
    text: 'remote box not connected (waiting to connect); not planned here (whenLost "not-run")',
    end: "crashed",
    recovery: false,
    lease: false,
    outage: { remote: "box", state: "not connected", why: "waiting to connect", since: null },
  },
  {
    name: "not-planned (refused)",
    reason: {
      kind: "not-planned",
      remote: "box",
      state: "refused",
      why: "degraded disk: 12 MB/s",
    },
    text: 'remote box refused: degraded disk: 12 MB/s; not planned here (whenLost "not-run")',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: { remote: "box", state: "refused", why: "degraded disk: 12 MB/s", since: null },
  },
  {
    name: "not-planned (unreachable)",
    reason: {
      kind: "not-planned",
      remote: "box",
      state: "unreachable",
      why: "the host ended",
      since: "2026-11-30T10:00:00.000Z",
    },
    text: 'remote box unreachable since 2026-11-30T10:00:00.000Z (the host ended); not planned here (whenLost "not-run")',
    end: "crashed",
    recovery: true,
    lease: false,
    outage: {
      remote: "box",
      state: "unreachable",
      why: "the host ended",
      since: "2026-11-30T10:00:00.000Z",
    },
  },
  {
    name: "lane-closed",
    reason: { kind: "lane-closed", remote: "box" },
    text: "remote box: its lane closed; not planned here",
    end: "crashed",
    recovery: false,
    lease: false,
    outage: null,
  },
  {
    name: "container",
    reason: { kind: "container", note: "docker daemon is not running (in container app)" },
    text: "docker daemon is not running (in container app)",
    end: "crashed",
    recovery: false,
    lease: false,
    outage: null,
  },
  {
    name: "cancelled",
    reason: { kind: "cancelled" },
    text: "cancelled while it waited for permits",
    end: "completed",
    recovery: false,
    lease: false,
    outage: null,
  },
];

/** Exhaustive switch without `default`: a new `NotRunReason` kind fails typecheck here. */
function exhaustiveKind(reason: NotRunReason): NotRunReason["kind"] {
  switch (reason.kind) {
    case "remote-unreachable":
    case "remote-lost":
    case "remote-refused":
    case "pool-full":
    case "unbound":
    case "not-planned":
    case "lane-closed":
    case "container":
    case "cancelled":
      return reason.kind;
  }
}

const COMPLETED_REPORT: RunReport = {
  end: "completed",
  durationMs: 5,
  completedFiles: [{ project: "unit", path: "src/a.test.ts" }],
  results: [],
  fileErrors: [],
  failure: null,
};

describe("not-run reason", () => {
  it.each(ROWS)("$name", (row) => {
    const rendered = notRunText(row.reason);
    expect(rendered).toBe(row.text);

    const report = notRunReport(row.reason);
    expect(report).toStrictEqual({
      end: row.end,
      durationMs: 0,
      completedFiles: [],
      results: [],
      fileErrors: [],
      failure: row.text,
      notRun: row.reason,
    });
    expect(JSON.parse(JSON.stringify(report))).toStrictEqual(report);

    expect(healsOnRecovery(row.reason)).toBe(row.recovery);
    expect(healsOnLease(row.reason)).toBe(row.lease);
    expect(outageOf(row.reason)).toStrictEqual(row.outage);
    expect(exhaustiveKind(row.reason)).toBe(row.reason.kind);

    // Bridge: legacy sentence predicates match the structured questions on every kind,
    // except decision 4's dropped accident where an unbound summary embeds `remote X unreachable`.
    if (row.legacyRecoveryDiffers === true) {
      expect(isRemoteOutageReason(rendered)).toBe(true);
    } else {
      expect(isRemoteOutageReason(rendered)).toBe(row.recovery);
    }
    expect(isLeaseWaitReason(rendered)).toBe(row.lease);
    const legacyOutage = reasonOutage(rendered);
    expect(
      legacyOutage === null
        ? null
        : {
            remote: legacyOutage.remote,
            state: legacyOutage.state,
            why: legacyOutage.reason,
            since: legacyOutage.since,
          },
    ).toStrictEqual(row.outage);
  });

  it("carries the reason on NotRunError and through wrapped Error.cause chains", () => {
    const reason: NotRunReason = {
      kind: "not-planned",
      remote: "box",
      state: "refused",
      why: "disk full",
    };
    const direct = new NotRunError(reason);
    expect(direct).toBeInstanceOf(Error);
    expect(direct.message).toBe(notRunText(reason));
    expect(direct.notRun).toStrictEqual(reason);
    expect(notRunOf(direct)).toStrictEqual(reason);

    const wrapped = new Error("runner closure of a.test.ts failed", { cause: direct });
    expect(notRunOf(wrapped)).toStrictEqual(reason);

    const doublyWrapped = new Error("outer", { cause: wrapped });
    expect(notRunOf(doublyWrapped)).toStrictEqual(reason);

    const cyclic: Error & { cause?: unknown } = new Error("loop");
    cyclic.cause = cyclic;
    expect(notRunOf(cyclic)).toBeNull();
    expect(notRunOf(new Error("plain"))).toBeNull();
    expect(notRunOf("string")).toBeNull();
    expect(notRunOf(null)).toBeNull();
  });

  it("merges parts by rule 2: recovery first, else lease, else first, and keeps sentences", () => {
    const cancelled: NotRunReason = { kind: "cancelled" };
    const container: NotRunReason = { kind: "container", note: "docker unavailable" };
    const leaseUnbound: NotRunReason = {
      kind: "unbound",
      summary: "stack dormant: waiting for lease: local 2/2",
      waitsForLease: true,
      call: "run",
    };
    const refused: NotRunReason = { kind: "remote-refused", remote: "box", why: "disk full" };
    const unreachable: NotRunReason = { kind: "remote-unreachable", remote: "box" };

    const cases: readonly {
      readonly name: string;
      readonly reports: readonly { readonly name: string; readonly report: RunReport }[];
      readonly expected: NotRunReason | undefined;
      readonly expectedFailure: string | null;
    }[] = [
      {
        name: "recovery beats lease and others regardless of order",
        reports: [
          { name: "vitest", report: notRunReport(leaseUnbound) },
          { name: "node-test", report: notRunReport(refused) },
        ],
        expected: refused,
        expectedFailure: `vitest: ${notRunText(leaseUnbound)}; node-test: ${notRunText(refused)}`,
      },
      {
        name: "first recovery wins when two parts heal on recovery",
        reports: [
          { name: "vitest", report: notRunReport(unreachable) },
          { name: "node-test", report: notRunReport(refused) },
        ],
        expected: unreachable,
        expectedFailure: `vitest: ${notRunText(unreachable)}; node-test: ${notRunText(refused)}`,
      },
      {
        name: "lease beats a non-healing reason",
        reports: [
          { name: "vitest", report: notRunReport(container) },
          { name: "node-test", report: notRunReport(leaseUnbound) },
        ],
        expected: leaseUnbound,
        expectedFailure: `vitest: ${notRunText(container)}; node-test: ${notRunText(leaseUnbound)}`,
      },
      {
        name: "first non-healing reason wins when none heals",
        reports: [
          { name: "vitest", report: notRunReport(container) },
          { name: "node-test", report: notRunReport(cancelled) },
        ],
        expected: container,
        expectedFailure: `vitest: ${notRunText(container)}; node-test: ${notRunText(cancelled)}`,
      },
      {
        name: "refused part beside a completed run part keeps refused",
        reports: [
          { name: "remote box", report: COMPLETED_REPORT },
          { name: "here", report: notRunReport(refused) },
        ],
        expected: refused,
        expectedFailure: `here: ${notRunText(refused)}`,
      },
      {
        name: "completed parts carry no notRun",
        reports: [{ name: "vitest", report: COMPLETED_REPORT }],
        expected: undefined,
        expectedFailure: null,
      },
    ];

    for (const c of cases) {
      const merged = merge(c.reports.map((r) => ({ adapter: { name: r.name }, report: r.report })));
      expect(merged.notRun, c.name).toStrictEqual(c.expected);
      expect(merged.failure, c.name).toBe(c.expectedFailure);
    }
  });

  it("carries notRunOf(error) onto a crashed composite part report and omits it for other errors (rule 4)", async () => {
    const flights = new Flights();
    const runOptions: RunOptions = {
      runId: "test-run",
      logDir: "/tmp/squeal-not-run-test",
      timeoutMs: null,
      signal: new AbortController().signal,
    };
    const throwing = (error: unknown) =>
      ({
        run: async () => {
          throw error;
        },
      }) as unknown as RunnerAdapter;

    const reason: NotRunReason = { kind: "lane-closed", remote: "box" };
    const direct = await flights.run(throwing(new NotRunError(reason)), [], runOptions);
    expect(direct.end).toBe("crashed");
    expect(direct.failure).toBe(notRunText(reason));
    expect(direct.notRun).toStrictEqual(reason);

    const wrapped = await flights.run(
      throwing(new Error("part failed", { cause: new NotRunError(reason) })),
      [],
      runOptions,
    );
    expect(wrapped.end).toBe("crashed");
    expect(wrapped.failure).toBe("part failed");
    expect(wrapped.notRun).toStrictEqual(reason);

    const plain = await flights.run(throwing(new Error("boom")), [], runOptions);
    expect(plain.end).toBe("crashed");
    expect(plain.failure).toBe("boom");
    expect("notRun" in plain).toBe(false);
  });
});
