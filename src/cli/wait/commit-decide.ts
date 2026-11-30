import {
  COMMIT_PROBE_MAX_MS,
  COMMIT_PROBE_MIN_MS,
  type CommitLoopName,
  type CommitLoopRow,
  type CommitOutcome,
  type CommitRecord,
  type CommitRecordOf,
  type CommitStep,
} from "./commit-table.js";

/*
 * Row 023-102: the pure decision and timing math for the four commit-daemon
 * polling loops (`COMMIT_LOOPS`). `untilCommit` (`commit.ts`) reads, pauses
 * and loops; this file only decides.
 */

const READ_LATE = { kind: "read late" } as const;
const AGAIN = { kind: "again" } as const;
const end = <L extends CommitLoopName>(outcome: CommitOutcome<L>): CommitStep<L> => ({
  kind: "end",
  outcome,
});

/** Loop deadline: `bound` capped at `now + row.capMs` when the row carries a cap. */
export function commitUntil(row: CommitLoopRow, bound: number, now: number): number {
  return row.capMs === null ? bound : Math.min(now + row.capMs, bound);
}

/** Pause length before the next turn: `row.pauseMs` capped at what is left before `until`. */
export function commitPauseMs(row: CommitLoopRow, until: number, now: number): number {
  return Math.min(row.pauseMs, Math.max(0, until - now));
}

/** Per-turn socket probe timeout for `serve`: `left` clamped to `[50, 1000]` ms. */
export function probeTimeoutMs(left: number): number {
  return Math.max(COMMIT_PROBE_MIN_MS, Math.min(COMMIT_PROBE_MAX_MS, left));
}

/**
 * Pure decision for one turn of a commit-daemon polling loop: from what the
 * turn read and whether the deadline passed, end with an outcome or read again.
 */
export function decideCommit<L extends CommitLoopName>(
  row: CommitLoopRow<L>,
  record: CommitRecordOf[L],
): CommitStep<L> {
  return decide(row.loop, record) as CommitStep<L>;
}

function decide(loop: CommitLoopName, record: CommitRecord): CommitStep {
  switch (loop) {
    case "wake":
      return decideWake(record as CommitRecordOf["wake"]);
    case "asks":
      return decideAsks(record as CommitRecordOf["asks"]);
    case "serve":
      return decideServe(record as CommitRecordOf["serve"]);
    case "setup":
      return decideSetup(record as CommitRecordOf["setup"]);
    default: {
      const exhaustive: never = loop;
      return exhaustive;
    }
  }
}

function decideWake(r: CommitRecordOf["wake"]): CommitStep<"wake"> {
  if (typeof r.read === "string") return end({ kind: "read failed", detail: r.read });
  if ((r.read.wakesEnded ?? 0) >= r.wake) return end({ kind: "woken" });
  if (r.late === undefined) return READ_LATE;
  return r.late ? end({ kind: "deadline" }) : AGAIN;
}

function decideAsks(r: CommitRecordOf["asks"]): CommitStep<"asks"> {
  if (typeof r.read === "string") return end({ kind: "read failed", detail: r.read });
  if (r.read.asks.every((a) => a.phase === "queued" || a.phase === "failed")) {
    return end({ kind: "settled", snapshot: r.read });
  }
  if (r.read.setup.phase === "failed" || r.read.setup.phase === "changed") {
    return end({ kind: "setup", snapshot: r.read });
  }
  if (r.late === undefined) return READ_LATE;
  return r.late ? end({ kind: "deadline", snapshot: r.read }) : AGAIN;
}

function decideServe(r: CommitRecordOf["serve"]): CommitStep<"serve"> {
  if (r.alive) return end({ kind: "alive" });
  if (!r.lives) return end({ kind: "exited" });
  if (r.late === undefined) return READ_LATE;
  if (r.late) return end({ kind: r.pastBound ? "bound" : "capped" });
  return AGAIN;
}

function decideSetup(r: CommitRecordOf["setup"]): CommitStep<"setup"> {
  if (typeof r.read === "string") return end({ kind: "read failed", detail: r.read });
  const { setup } = r.read;
  if (setup.phase === "ready") return end({ kind: "ready" });
  if (setup.phase === "failed") return end({ kind: "failed", text: setup.text });
  if (setup.phase === "changed") {
    return end({ kind: "changed", path: setup.path, by: setup.by });
  }
  if (r.late === undefined) return READ_LATE;
  return r.late ? end({ kind: "deadline" }) : AGAIN;
}
