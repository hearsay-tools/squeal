import { describe, expect, it } from "vitest";
import {
  commitPauseMs,
  commitUntil,
  decideCommit,
  probeTimeoutMs,
} from "../../../src/cli/wait/commit-decide.js";
import {
  COMMIT_LOOPS,
  COMMIT_POLL_MS,
  COMMIT_SERVE_CAP_MS,
  COMMIT_SERVE_POLL_MS,
  type CommitLoopName,
  type CommitLoopRow,
  type CommitRecord,
  type CommitRecordOf,
  type CommitStep,
} from "../../../src/cli/wait/commit-table.js";
import type {
  CommitAskState,
  CommitReadResponse,
  CommitSetup,
} from "../../../src/core/types/commit-ask.js";
import type { RelativePath } from "../../../src/core/types/common.js";

/*
 * Row 023-102 (step 3): pure table tests for `COMMIT_LOOPS` and `decideCommit`,
 * beside `request-table.test.ts`. Every row, every outcome, check precedence,
 * cap, pause and probe-timeout math.
 */

const READY: CommitSetup = { phase: "ready" };
const INSTALL: CommitSetup = { phase: "install" };
const STARTING: CommitSetup = { phase: "starting" };
const FAILED: CommitSetup = { phase: "failed", text: "install broke" };
const CHANGED: CommitSetup = { phase: "changed", path: "a.ts" as RelativePath, by: "git" };

const snap = (fields: Partial<CommitReadResponse> = {}): CommitReadResponse => ({
  schemaVersion: 1,
  ok: true,
  type: "commit-read",
  setup: READY,
  asks: [],
  ...fields,
});

const ask = (owner: string, phase: CommitAskState["phase"]): CommitAskState => ({
  owner,
  phase,
  files: [],
  readers: {},
  problems: [],
});

const READ_LATE: CommitStep = { kind: "read late" };
const AGAIN: CommitStep = { kind: "again" };
const end = (outcome: object): CommitStep => ({ kind: "end", outcome }) as CommitStep;

type Row = readonly [string, CommitLoopName, CommitRecord, CommitStep];

const WAIT_SNAP = snap({ setup: INSTALL, asks: [ask("o1", "waiting")] });
const SETTLED_SNAP = snap({ setup: FAILED, asks: [ask("o1", "queued"), ask("o2", "failed")] });
const EMPTY_SNAP = snap({ setup: INSTALL, asks: [] });
const FAILED_ASK_SNAP = snap({ setup: FAILED, asks: [ask("o1", "waiting")] });
const CHANGED_ASK_SNAP = snap({ setup: CHANGED, asks: [ask("o1", "selecting")] });

const ROWS: readonly Row[] = [
  [
    "wake: failed read ends immediately even when late",
    "wake",
    { read: "eof", wake: 1, late: true },
    end({ kind: "read failed", detail: "eof" }),
  ],
  [
    "wake: wakesEnded >= wake ends woken and beats late",
    "wake",
    { read: snap({ wakesEnded: 2 }), wake: 2, late: true },
    end({ kind: "woken" }),
  ],
  [
    "wake: missing wakesEnded counts as 0 and reads again before deadline",
    "wake",
    { read: snap(), wake: 1, late: false },
    AGAIN,
  ],
  [
    "wake: wakesEnded < wake ends at deadline",
    "wake",
    { read: snap({ wakesEnded: 1 }), wake: 2, late: true },
    end({ kind: "deadline" }),
  ],
  [
    "asks: failed read ends immediately even when late",
    "asks",
    { read: "gone", late: true },
    end({ kind: "read failed", detail: "gone" }),
  ],
  [
    "asks: every ask queued or failed ends settled, beating setup failure and late",
    "asks",
    { read: SETTLED_SNAP, late: true },
    end({ kind: "settled", snapshot: SETTLED_SNAP }),
  ],
  [
    "asks: empty asks settles on first read",
    "asks",
    { read: EMPTY_SNAP, late: false },
    end({ kind: "settled", snapshot: EMPTY_SNAP }),
  ],
  [
    "asks: setup failed ends while asks wait, beating late",
    "asks",
    { read: FAILED_ASK_SNAP, late: true },
    end({ kind: "setup", snapshot: FAILED_ASK_SNAP }),
  ],
  [
    "asks: setup changed ends while asks select",
    "asks",
    { read: CHANGED_ASK_SNAP, late: false },
    end({ kind: "setup", snapshot: CHANGED_ASK_SNAP }),
  ],
  [
    "asks: waiting asks read again before deadline",
    "asks",
    { read: WAIT_SNAP, late: false },
    AGAIN,
  ],
  [
    "asks: waiting asks return last snapshot at deadline",
    "asks",
    { read: WAIT_SNAP, late: true },
    end({ kind: "deadline", snapshot: WAIT_SNAP }),
  ],
  [
    "serve: alive beats exited and late",
    "serve",
    { alive: true, lives: false, late: true, pastBound: true },
    end({ kind: "alive" }),
  ],
  [
    "serve: dead process ends exited and beats late",
    "serve",
    { alive: false, lives: false, late: true, pastBound: true },
    end({ kind: "exited" }),
  ],
  [
    "serve: late past call bound ends bound",
    "serve",
    { alive: false, lives: true, late: true, pastBound: true },
    end({ kind: "bound" }),
  ],
  [
    "serve: late at 60 s cap before call bound ends capped",
    "serve",
    { alive: false, lives: true, late: true, pastBound: false },
    end({ kind: "capped" }),
  ],
  [
    "serve: live non-answering daemon reads again before until",
    "serve",
    { alive: false, lives: true, late: false, pastBound: false },
    AGAIN,
  ],
  [
    "setup: failed read ends immediately even when late",
    "setup",
    { read: "lost", late: true },
    end({ kind: "read failed", detail: "lost" }),
  ],
  [
    "setup: ready beats late",
    "setup",
    { read: snap({ setup: READY }), late: true },
    end({ kind: "ready" }),
  ],
  [
    "setup: failed beats late",
    "setup",
    { read: snap({ setup: FAILED }), late: true },
    end({ kind: "failed", text: "install broke" }),
  ],
  [
    "setup: changed beats late",
    "setup",
    { read: snap({ setup: CHANGED }), late: true },
    end({ kind: "changed", path: "a.ts", by: "git" }),
  ],
  [
    "setup: install reads again before deadline",
    "setup",
    { read: snap({ setup: INSTALL }), late: false },
    AGAIN,
  ],
  [
    "setup: starting ends at deadline",
    "setup",
    { read: snap({ setup: STARTING }), late: true },
    end({ kind: "deadline" }),
  ],
  [
    "wake: clock is read only once the read leaves wake open",
    "wake",
    { read: snap({ wakesEnded: 1 }), wake: 2 },
    READ_LATE,
  ],
  [
    "asks: clock is read only once the read leaves asks open",
    "asks",
    { read: WAIT_SNAP },
    READ_LATE,
  ],
  [
    "serve: clock is read only once probe and lives leave serve open",
    "serve",
    { alive: false, lives: true },
    READ_LATE,
  ],
  [
    "setup: clock is read only once the read leaves setup open",
    "setup",
    { read: snap({ setup: INSTALL }) },
    READ_LATE,
  ],
];

describe("COMMIT_LOOPS and decideCommit (row 023-102)", () => {
  it.each(ROWS)("%s (%s)", (_name, loop, record, step) => {
    const row = COMMIT_LOOPS[loop] as CommitLoopRow<typeof loop>;
    expect(decideCommit(row, record as CommitRecordOf[typeof loop])).toEqual(step);
  });

  it("declares the four rows with their pauses, caps, reads and keep-alive flags", () => {
    expect(Object.keys(COMMIT_LOOPS)).toEqual(["wake", "asks", "serve", "setup"]);
    expect(COMMIT_LOOPS.wake).toMatchObject({
      pauseMs: COMMIT_POLL_MS,
      capMs: null,
      reads: "snapshot",
      readBound: "deadline",
      keepAlive: false,
    });
    expect(COMMIT_LOOPS.asks).toMatchObject({
      pauseMs: COMMIT_POLL_MS,
      capMs: null,
      reads: "snapshot",
      readBound: "askBy",
      keepAlive: false,
    });
    expect(COMMIT_LOOPS.serve).toMatchObject({
      pauseMs: COMMIT_SERVE_POLL_MS,
      capMs: COMMIT_SERVE_CAP_MS,
      reads: "probe",
      readBound: "until",
      keepAlive: false,
    });
    expect(COMMIT_LOOPS.setup).toMatchObject({
      pauseMs: COMMIT_POLL_MS,
      capMs: null,
      reads: "snapshot",
      readBound: "deadline",
      keepAlive: true,
    });
  });

  it("computes loop caps, bounded pauses and serve probe timeouts", () => {
    expect(commitUntil(COMMIT_LOOPS.wake, 100_000, 1_000)).toBe(100_000);
    expect(commitUntil(COMMIT_LOOPS.serve, 100_000, 1_000)).toBe(61_000);
    expect(commitUntil(COMMIT_LOOPS.serve, Number.POSITIVE_INFINITY, 1_000)).toBe(61_000);
    expect(commitUntil(COMMIT_LOOPS.serve, 5_000, 1_000)).toBe(5_000);

    expect(commitPauseMs(COMMIT_LOOPS.wake, 2_000, 1_000)).toBe(250);
    expect(commitPauseMs(COMMIT_LOOPS.wake, 1_120, 1_000)).toBe(120);
    expect(commitPauseMs(COMMIT_LOOPS.wake, 900, 1_000)).toBe(0);
    expect(commitPauseMs(COMMIT_LOOPS.serve, 2_000, 1_000)).toBe(100);
    expect(commitPauseMs(COMMIT_LOOPS.serve, 1_040, 1_000)).toBe(40);

    expect(probeTimeoutMs(-20)).toBe(50);
    expect(probeTimeoutMs(50)).toBe(50);
    expect(probeTimeoutMs(300)).toBe(300);
    expect(probeTimeoutMs(5_000)).toBe(1_000);
  });
});
