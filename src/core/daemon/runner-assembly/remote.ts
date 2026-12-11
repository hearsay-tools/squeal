import type { healsOnRecovery, storedNotRun } from "../../not-run.js";
import { readDaemonNotes } from "../../notes.js";
import type { createDaemonRemote, DaemonRemote } from "../../runner-host/remote/daemon-lane.js";
import type { recordVerifiedMachine } from "../../runner-host/remote/machine-record.js";
import { REMOTE_POOL_TOPIC, REMOTE_SUMMARY_TOPIC } from "../../runner-host/remote/summary.js";
import type { RunnerGate } from "../../scheduler/runner-gate.js";
import {
  readRemotePool,
  readRemoteSummary,
  writeRemotePool,
  writeRemoteSummary,
} from "../../status/remote-status.js";
import { message } from "../open.js";
import type { AssemblyHost, AssemblyParts } from "./assemble.js";

export interface RemoteImports {
  readonly createDaemonRemote: typeof createDaemonRemote;
  readonly healsOnRecovery: typeof healsOnRecovery;
  readonly storedNotRun: typeof storedNotRun;
  readonly recordVerifiedMachine: typeof recordVerifiedMachine;
}

/**
 * Spec 026 D12.1 (review 0.1.623 B2): the remote's summary line, kept in
 * its own row (`writeRemoteSummary`); an empty one removes it. Spec 026
 * D23.1 (row 026-52): `pool`, the bound pool's name in its row beside it
 * (`writeRemotePool`).
 */
function remoteSummary(
  host: AssemblyHost,
  text: string,
  row: "summary" | "pool" = "summary",
): void {
  if (text !== "" && row === "summary") host.log(text);
  try {
    const write = row === "summary" ? writeRemoteSummary : writeRemotePool;
    write(host.opened.store, host.opened.worktreeId, text);
  } catch (error) {
    host.log(`could not persist the remote's ${row} (${text}): ${String(error)}`);
  }
}

/** Row 026-108 S2: how often, and how many times, a recovery waits for the daemon's scheduler. */
const RECOVERY_RETRY_MS = 1_000;
const RECOVERY_TRIES = 300;

/**
 * Row 026-108 S2 (#352): whether the store holds a file an earlier
 * daemon's outage left not run, a reason that heals once the remote is
 * ready. Read once, at the first lane's first ready connect; after that, a
 * lane's own outages say so (`onRecovered`).
 */
function predecessorOutage(host: AssemblyHost, imports: RemoteImports): () => boolean {
  let read = false;
  return () => {
    if (read) return false;
    read = true;
    const { store, worktreeId } = host.opened;
    try {
      return store.failures.unknownRuns(worktreeId).some((run) => {
        const notRun = imports.storedNotRun(run.notRun, run.reason);
        return notRun !== undefined && imports.healsOnRecovery(notRun);
      });
    } catch (error) {
      host.log(`remote recovery: an earlier daemon's outage not read: ${message(error)}`);
      return false;
    }
  };
}

/**
 * Spec 021 D9, D12 (rows 021-13, 021-14): the remote lane the user names for this
 * repository in remote.json, when its squeal.config.json allows one. Spec 026 D8 (row
 * 026-11): every runner it names, and each tier, over one machine.
 *
 * Rules 1 and 2 (design `runner-assembly.md`): takes `runnerGate`, wires `onBound`,
 * stores `remote` via `adopt`, checks `host.exiting()` and calls `beginExit()` when
 * true, and attaches `remote` to `runnerGate`, with no await between creation and
 * those three steps.
 */
export function createAndAdoptRemote(
  host: AssemblyHost,
  runnerGate: RunnerGate,
  adopt: (remote: DaemonRemote | null) => void,
  imports: RemoteImports,
  createRemote?: AssemblyParts["remote"],
  silenced: () => boolean = () => false,
): DaemonRemote | null {
  const { root, worktreeId, store, commonDir } = host.opened;
  const { createDaemonRemote, healsOnRecovery, recordVerifiedMachine } = imports;
  /**
   * The scheduler's recovery (`requeueUnknown`). Row 026-108 S2: a lane
   * ready before the daemon made its scheduler asks again each second, up
   * to `tries` times, until the exit.
   */
  const recover = (tries: number): void => {
    if (silenced() || host.exiting()) return;
    const scheduler = host.scheduler();
    if (scheduler === null) {
      if (tries > 1) setTimeout(() => recover(tries - 1), RECOVERY_RETRY_MS).unref();
      else host.log("remote recovery: the daemon's scheduler never started; nothing re-queued");
      return;
    }
    void scheduler
      .requeueUnknown?.(healsOnRecovery)
      .then((count) => {
        if (count > 0 && !silenced()) {
          host.log(`remote recovery: re-queued ${count} unknown test file(s)`);
        }
      })
      .catch((error: unknown) => {
        if (!silenced()) {
          host.log(`remote recovery: could not re-queue unknown files: ${message(error)}`);
        }
      });
  };
  const remote = (createRemote ?? createDaemonRemote)({
    root,
    commonDir,
    version: host.version,
    launch: host.options.runnerHost,
    policy: () => host.policy(),
    // Review 0.1.623 B2: the summary line in its own row, which no other note evicts.
    // Spec 026 D23.1 (row 026-52): the bound pool in its own row beside the summary.
    // Row 026-99 (wave 35.5): once the failed-start release cap fired, write nothing more.
    note: (text, topic) => {
      if (silenced()) return;
      if (topic === REMOTE_SUMMARY_TOPIC) remoteSummary(host, text);
      else if (topic === REMOTE_POOL_TOPIC) remoteSummary(host, text, "pool");
      else host.note(text, undefined, undefined, topic);
    },
    lastNote: (topic) => {
      if (silenced()) return undefined;
      return topic === REMOTE_SUMMARY_TOPIC
        ? readRemoteSummary(store, worktreeId)
        : topic === REMOTE_POOL_TOPIC
          ? readRemotePool(store, worktreeId)
          : readDaemonNotes(store, worktreeId).findLast((n) => n.topic === topic)?.text;
    },
    log: (line) => {
      if (!silenced()) host.log(line);
    },
    ...(host.options.env === undefined ? {} : { env: host.options.env }),
    // Spec 026 D9 (row 026-13): a proven remote run's records, mapped there, stored as ours.
    remoteCoverage: (runId, testFile, record) => {
      if (!silenced()) host.coverage()?.recordMapped(runId, testFile, record);
    },
    // Row 026-38 (#304; review 0.1.662 B1): a remote run's proof weighs what its keys keep.
    provenObserved: async (observed) =>
      (await host.scheduler()?.provenObserved?.(observed)) ?? observed.paths,
    // Row 026-113: a remote run checks its files' createdByRun runtime files on the remote tree.
    createdByRun: (testFile) => host.scheduler()?.createdByRun?.(testFile) ?? [],
    // Row 018-106: a remote run proves its files' declared inputs, those of the key its run was
    // selected at (review 0.1.800 B1), this worktree's, with their closures.
    declaredInputs: (testFile, runId) =>
      host.scheduler()?.declaredInputs?.(testFile, runId) ?? null,
    // Wave 12 (rows 026-30 + 026-32): once a remote recovers from an outage, re-queue the
    // files left unknown by that outage so they heal automatically.
    onRecovered: () => recover(RECOVERY_TRIES),
    // Row 026-108 S2 (#352): an earlier daemon's outage is recovered at the first ready connect.
    outageBefore: predecessorOutage(host, imports),
    // Spec 026 D26.1 (row 026-65): the machine a remote-key connect verified, for the clone.
    onVerifiedMachine: (pool, machine) => {
      if (silenced()) return;
      try {
        recordVerifiedMachine(store, pool, machine, host.now());
      } catch (error) {
        host.log(`remote ${pool.name}: verified machine not recorded: ${message(error)}`);
      }
    },
    // Spec 026 D21.3 (row 026-54): a stack that waited for a lease got one; the owed work runs.
    onBound: () => {
      if (!silenced()) runnerGate.remoteBound();
    },
    // Spec 026 D29.3 (row 026-70): the dormant line names the recorded machine under remote-key.
    machineRecords: store,
  });
  // Review 0.1.623 B1: `remote` kept; an exit that began during the start aborts its acquire.
  adopt(remote);
  if (host.exiting()) remote?.beginExit();
  // Spec 026 D14.2 (row 026-44): a dormant remote shuts every runner until a wake.
  runnerGate.attachRemote(remote);
  return remote;
}
