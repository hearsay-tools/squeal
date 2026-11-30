import type { CommitDaemonClient } from "../../core/commit-side/client.js";
import { probeDaemon } from "../../core/daemon/ensure.js";
import type { AbsolutePath } from "../../core/types/common.js";
import { keptAlive } from "../commit-daemon/keep-alive.js";
import { commitPauseMs, commitUntil, decideCommit, probeTimeoutMs } from "./commit-decide.js";
import {
  COMMIT_LOOPS,
  type CommitLoopRow,
  type CommitOutcomeOf,
  type CommitRecord,
  type CommitRecordOf,
} from "./commit-table.js";
import { REAL_PORTS, type WaitPorts } from "./socket.js";

/*
 * Row 023-102: the one polling loop for the four commit-daemon waits
 * (`COMMIT_LOOPS`). Each turn reads through the caller's client or probe,
 * asks `decideCommit` whether to end or continue, and pauses through
 * `WaitPorts`, wrapping reads and pauses in `keptAlive` when the row says so.
 */

/** Minimal liveness handle a `serve` wait checks once a probe finds no live socket. */
export interface CommitStarted {
  readonly lives: () => Promise<boolean>;
}

/**
 * One commit-daemon wait by row name with its read inputs and deadline.
 * Each variant's own shape is the authority for what a turn reads and with
 * which bound (`COMMIT_LOOPS` holds only the pause, cap and keep-alive policy).
 */
export type CommitWaitAsk =
  | {
      readonly loop: "wake";
      readonly daemons: CommitDaemonClient;
      readonly tree: AbsolutePath;
      readonly wake: number;
      readonly deadline: number;
    }
  | {
      readonly loop: "asks";
      readonly daemons: CommitDaemonClient;
      readonly tree: AbsolutePath;
      readonly owners: readonly string[] | undefined;
      readonly askBy: number;
      readonly deadline: number;
    }
  | {
      readonly loop: "serve";
      readonly tree: AbsolutePath;
      readonly started: CommitStarted;
      readonly deadline: number;
    }
  | {
      readonly loop: "setup";
      readonly daemons: CommitDaemonClient;
      readonly tree: AbsolutePath;
      readonly deadline: number;
    };

/** Clock and pause ports `untilCommit` reads through. */
export type CommitWaitPorts = Pick<WaitPorts, "now" | "pause">;

/**
 * Polls a commit daemon by `ask.loop`'s row in `COMMIT_LOOPS` until
 * `decideCommit` ends it; returns the row's typed outcome for the caller to word.
 */
export async function untilCommit<A extends CommitWaitAsk>(
  ask: A,
  ports: CommitWaitPorts = REAL_PORTS,
): Promise<CommitOutcomeOf[A["loop"]]> {
  const row = COMMIT_LOOPS[ask.loop] as CommitLoopRow<A["loop"]>;
  const until = row.capMs === null ? ask.deadline : commitUntil(row, ask.deadline, ports.now());
  for (;;) {
    const record = await readTurn(ask, row, until, ports);
    let step = decideCommit(row, record as CommitRecordOf[A["loop"]]);
    if (step.kind === "read late") {
      const late = ports.now() >= until;
      const dated =
        ask.loop === "serve"
          ? { ...record, late, ...(late ? { pastBound: ports.now() >= ask.deadline } : {}) }
          : { ...record, late };
      step = decideCommit(row, dated as CommitRecordOf[A["loop"]]);
    }
    if (step.kind === "end") return step.outcome;
    if (step.kind !== "again") throw new Error("commit loop: the clock was read once");
    await wrap(row, ports.pause(commitPauseMs(row, until, ports.now())));
  }
}

async function readTurn(
  ask: CommitWaitAsk,
  row: CommitLoopRow,
  until: number,
  ports: CommitWaitPorts,
): Promise<CommitRecord> {
  switch (ask.loop) {
    case "wake": {
      const read = await wrap(row, ask.daemons.commitRead(ask.tree, [], ask.deadline)).catch(
        String,
      );
      return { read, wake: ask.wake };
    }
    case "asks": {
      const read = await wrap(row, ask.daemons.commitRead(ask.tree, ask.owners, ask.askBy)).catch(
        (error) => String(error),
      );
      return { read };
    }
    case "serve": {
      const probe = await probeDaemon(ask.tree, probeTimeoutMs(until - ports.now()));
      const alive = probe.state === "alive";
      const lives = alive ? true : await ask.started.lives();
      return { alive, lives };
    }
    case "setup": {
      const read = await wrap(row, ask.daemons.commitRead(ask.tree, [], ask.deadline)).catch(
        String,
      );
      return { read };
    }
    default: {
      const exhaustive: never = ask;
      return exhaustive;
    }
  }
}

function wrap<T>(row: CommitLoopRow, pending: Promise<T>): Promise<T> {
  return row.keepAlive ? keptAlive(pending) : pending;
}
