import { describe, expect, it } from "vitest";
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
  storedNotRun,
  withNotRun,
} from "../../src/core/not-run.js";
import type { NotRunReason, OneNotRunReason, Outage } from "../../src/core/types/not-run.js";
import type { RunEnd, RunnerAdapter, RunOptions, RunReport } from "../../src/core/types/runner.js";

/*
 * Row 026-72 (spec 026, research/not-run-reasons.md): the closed set of
 * not-run reasons, the report of a run that did not start, every not-run
 * sentence (copied from each writer as it was before the move), the error
 * carrier, the merge rule and the three questions.
 */

interface ReasonRow {
  readonly name: string;
  readonly reason: NotRunReason;
  readonly text: string;
  readonly end: RunEnd;
  readonly recovery: boolean;
  readonly lease: boolean;
  readonly outage: Outage | null;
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
    // Review 0.1.684: a run whose parts gave different reasons answers each question for any of them.
    name: "several (a refusal beside a full pool that waits)",
    reason: {
      kind: "several",
      reasons: [
        { kind: "remote-refused", remote: "box", why: "disk full" },
        { kind: "pool-full", remote: "box", pool: "lan-1", counts: "2/2", whenFull: "wait" },
      ],
    },
    text:
      'remote box refused (disk full); not run here (whenLost "not-run"); ' +
      'remote box unreachable: pool lan-1 full 2/2, waiting for lease (whenFull "wait"); not run here',
    end: "crashed",
    recovery: true,
    lease: true,
    outage: { remote: "box", state: "refused", why: "disk full", since: null },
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
    case "several":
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

/** A stored value alone, with no sentence to fall back on. */
const parseStored = (value: unknown) => storedNotRun(value, "");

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
    expect(storedNotRun(JSON.parse(JSON.stringify(row.reason)), "")).toStrictEqual(row.reason);
  });

  it("drops unknown or malformed stored notRun values (row 026-74)", () => {
    expect(parseStored(null)).toBeUndefined();
    expect(parseStored("remote box unreachable")).toBeUndefined();
    expect(parseStored({ kind: "future-kind", remote: "box" })).toBeUndefined();
    expect(
      parseStored({ kind: "not-planned", remote: "box", state: "unknown", why: "x" }),
    ).toBeUndefined();
    expect(
      parseStored({ kind: "not-planned", remote: "box", state: "unreachable", why: "x" }),
    ).toBeUndefined();
    expect(parseStored({ kind: "remote-unreachable" })).toBeUndefined();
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

  it("merges parts by rule 2: every part's reason in the parts' order, and keeps sentences", () => {
    const cancelled: OneNotRunReason = { kind: "cancelled" };
    const container: OneNotRunReason = { kind: "container", note: "docker unavailable" };
    const leaseUnbound: OneNotRunReason = {
      kind: "unbound",
      summary: "stack dormant: waiting for lease: local 2/2",
      waitsForLease: true,
      call: "run",
    };
    const refused: OneNotRunReason = { kind: "remote-refused", remote: "box", why: "disk full" };
    const fullWait: OneNotRunReason = {
      kind: "pool-full",
      remote: "box",
      pool: "lan-1",
      counts: "2/2",
      whenFull: "wait",
    };
    const several = (...reasons: OneNotRunReason[]): NotRunReason => ({ kind: "several", reasons });

    const cases: readonly {
      readonly name: string;
      readonly reports: readonly { readonly name: string; readonly report: RunReport }[];
      readonly expected: NotRunReason | undefined;
      readonly expectedFailure: string | null;
      readonly recovery: boolean;
      readonly lease: boolean;
    }[] = [
      {
        // Review 0.1.684 B2: both answers hold, in either order, as the joined sentence gave them.
        name: "a refusal then a full pool that waits",
        reports: [
          { name: "vitest", report: notRunReport(refused) },
          { name: "node-test", report: notRunReport(fullWait) },
        ],
        expected: several(refused, fullWait),
        expectedFailure: `vitest: ${notRunText(refused)}; node-test: ${notRunText(fullWait)}`,
        recovery: true,
        lease: true,
      },
      {
        name: "a lease wait then a refusal",
        reports: [
          { name: "vitest", report: notRunReport(leaseUnbound) },
          { name: "node-test", report: notRunReport(refused) },
        ],
        expected: several(leaseUnbound, refused),
        expectedFailure: `vitest: ${notRunText(leaseUnbound)}; node-test: ${notRunText(refused)}`,
        recovery: true,
        lease: true,
      },
      {
        name: "a lease wait beside a reason that heals on neither",
        reports: [
          { name: "vitest", report: notRunReport(container) },
          { name: "node-test", report: notRunReport(leaseUnbound) },
        ],
        expected: several(container, leaseUnbound),
        expectedFailure: `vitest: ${notRunText(container)}; node-test: ${notRunText(leaseUnbound)}`,
        recovery: false,
        lease: true,
      },
      {
        name: "two reasons that heal on neither",
        reports: [
          { name: "vitest", report: notRunReport(container) },
          { name: "node-test", report: notRunReport(cancelled) },
        ],
        expected: several(container, cancelled),
        expectedFailure: `vitest: ${notRunText(container)}; node-test: ${notRunText(cancelled)}`,
        recovery: false,
        lease: false,
      },
      {
        name: "a merged part beside another part is flattened",
        reports: [
          {
            name: "vitest",
            report: { ...notRunReport(refused), notRun: several(refused, fullWait) },
          },
          { name: "node-test", report: notRunReport(container) },
        ],
        expected: several(refused, fullWait, container),
        expectedFailure: `vitest: ${notRunText(refused)}; node-test: ${notRunText(container)}`,
        recovery: true,
        lease: true,
      },
      {
        name: "a refused part beside a part that ran keeps the one reason",
        reports: [
          { name: "remote box", report: COMPLETED_REPORT },
          { name: "here", report: notRunReport(refused) },
        ],
        expected: refused,
        expectedFailure: `here: ${notRunText(refused)}`,
        recovery: true,
        lease: false,
      },
      {
        name: "parts that ran carry no reason",
        reports: [{ name: "vitest", report: COMPLETED_REPORT }],
        expected: undefined,
        expectedFailure: null,
        recovery: false,
        lease: false,
      },
    ];

    for (const c of cases) {
      const merged = merge(c.reports.map((r) => ({ adapter: { name: r.name }, report: r.report })));
      expect(merged.notRun, c.name).toStrictEqual(c.expected);
      expect(merged.failure, c.name).toBe(c.expectedFailure);
      const reason = merged.notRun;
      expect(reason !== undefined && healsOnRecovery(reason), c.name).toBe(c.recovery);
      expect(reason !== undefined && healsOnLease(reason), c.name).toBe(c.lease);
      // The first part's outage, as the first match in the joined sentence was.
      const first = c.reports.map((r) => r.report.notRun).find((r) => r && outageOf(r) !== null);
      expect(reason === undefined ? null : outageOf(reason), c.name).toStrictEqual(
        first === undefined ? null : outageOf(first),
      );
    }
  });

  describe("a record of a release before 0.1.684: a sentence and no value (review 0.1.684 B1)", () => {
    const one = ROWS.filter((row) => row.reason.kind !== "several");

    it.each(one)("$name: its sentence gives the outage it named", (row) => {
      for (const sentence of [
        row.text,
        `vitest: ${row.text}`,
        `runner closure of src/a.test.ts failed: ${row.text}`,
      ]) {
        const read = storedNotRun(undefined, sentence);
        expect(read === undefined ? null : outageOf(read), sentence).toStrictEqual(row.outage);
        // A sentence that names an outage reads back as the reason that wrote it.
        if (row.outage !== null) expect(read, sentence).toStrictEqual(row.reason);
        else expect(read, sentence).toBeUndefined();
      }
    });

    it("the stored value stands before the sentence, and a value of an unknown kind falls back to it", () => {
      const sentence = 'remote box unreachable; not run here (whenLost "not-run")';
      const refused: NotRunReason = { kind: "remote-refused", remote: "other", why: "disk full" };
      expect(storedNotRun(refused, sentence)).toStrictEqual(refused);
      expect(storedNotRun({ kind: "future-kind" }, sentence)).toStrictEqual({
        kind: "remote-unreachable",
        remote: "box",
      });
      expect(storedNotRun(undefined, "timed out after 600 s")).toBeUndefined();
    });

    it("an explicit null says 'no not-run reason' and does not read the sentence (row 026-79)", () => {
      const quoted =
        'runner crashed while formatting: remote box unreachable; not run here (whenLost "not-run")';
      const refused: NotRunReason = { kind: "remote-refused", remote: "other", why: "disk full" };
      // Absent member (pre-0.1.684 record): reads the sentence as on 0.1.687.
      expect(storedNotRun(undefined, quoted)).toStrictEqual({
        kind: "remote-unreachable",
        remote: "box",
      });
      // Explicit null (current record with no not-run reason): answers undefined, ignoring the sentence.
      expect(storedNotRun(null, quoted)).toBeUndefined();
      // Stored value: uses the value, not the sentence.
      expect(storedNotRun(refused, quoted)).toStrictEqual(refused);
    });
  });

  it("reads a stored kind by an own entry only (review 0.1.684)", () => {
    for (const kind of ["constructor", "toString", "valueOf", "hasOwnProperty", "__proto__"]) {
      expect(parseStored({ kind }), kind).toBeUndefined();
    }
    expect(
      parseStored({
        kind: "several",
        reasons: [{ kind: "cancelled" }, { kind: "future-kind" }, { kind: "container", note: "n" }],
      }),
    ).toStrictEqual({
      kind: "several",
      reasons: [{ kind: "cancelled" }, { kind: "container", note: "n" }],
    });
    expect(
      parseStored({ kind: "several", reasons: [{ kind: "future-kind" }, { kind: "cancelled" }] }),
    ).toStrictEqual({
      kind: "cancelled",
    });
    expect(parseStored({ kind: "several", reasons: "x" })).toBeUndefined();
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

  it("attaches a not-run reason onto a report with withNotRun (row 026-80)", () => {
    const refused: OneNotRunReason = { kind: "remote-refused", remote: "box", why: "disk full" };
    const refusedText = 'remote box refused (disk full); not run here (whenLost "not-run")';

    expect(withNotRun(COMPLETED_REPORT, refused)).toStrictEqual({
      ...COMPLETED_REPORT,
      failure: refusedText,
      notRun: refused,
    });

    const withFailure: RunReport = { ...COMPLETED_REPORT, failure: "here: worker crashed" };
    expect(withNotRun(withFailure, refused)).toStrictEqual({
      ...COMPLETED_REPORT,
      failure: `here: worker crashed; ${refusedText}`,
      notRun: refused,
    });

    const existing: OneNotRunReason = {
      kind: "pool-full",
      remote: "box",
      pool: "lan-1",
      counts: "2/2",
      whenFull: "wait",
    };
    const withExisting: RunReport = {
      ...COMPLETED_REPORT,
      failure: `here: ${notRunText(existing)}`,
      notRun: existing,
    };
    expect(withNotRun(withExisting, refused)).toStrictEqual({
      ...COMPLETED_REPORT,
      failure: `here: ${notRunText(existing)}; ${refusedText}`,
      notRun: { kind: "several", reasons: [existing, refused] },
    });
  });
});
