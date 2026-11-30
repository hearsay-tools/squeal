import { NotRunError } from "../../src/core/not-run.js";
import type {
  DaemonRemote,
  DaemonRemoteOptions,
  LaneSpec,
} from "../../src/core/runner-host/remote/daemon-lane.js";
import { type RemoteDormancy, remoteDormancy } from "../../src/core/runner-host/remote/dormant.js";
import { DORMANT_TEXT, REMOTE_SUMMARY_TOPIC } from "../../src/core/runner-host/remote/summary.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";

/*
 * Row 023-94 (issue #329): a stand-in for the remote a daemon makes from
 * remote.json, for a test that mocks `createDaemonRemote` with it. Its
 * dormancy is the production one (`remote/dormant.ts`) over an `agent37`
 * lane with no `start` field, so it starts on demand (spec 026 D14.1); its
 * summary is the one the daemon stores, `agent37 <DORMANT_TEXT>` while
 * dormant. Woken, it serves: every run stays here (`wrap` gives `local`).
 * While `control.lease` holds, a wake finds no pool free and stays dormant,
 * waiting for a lease, as a stack's does (D21.3). While `control.listing`
 * is set, a listing waits for it, as a listing waits for the connect.
 * While `control.outage` is set, the woken remote is refused or lost: its
 * summary says so and a listing throws what the lane throws under
 * `whenLost: "not-run"` (`lane-planning.ts`); cleared, it serves again. No
 * machine, provider API or remote host is reached.
 */

/** One stand-in remote a daemon made, its wakes counted. */
export interface FakeRemote {
  readonly root: string;
  wakes: number;
}

/** The remotes made in this test file; cleared by `resetRemotes`. */
export const remotes: FakeRemote[] = [];

/** How the next wakes and listings go. */
export const control: {
  lease: boolean;
  listing: Promise<void> | null;
  outage: "refused" | "lost" | null;
  /** Review 0.1.675 S1: a wake throws this, so `Scheduler.openRunners` rejects. */
  wakeThrows: string | null;
} = { lease: false, listing: null, outage: null, wakeThrows: null };

/** When the stand-in's lost remote went down. */
export const LOST_SINCE = "2026-11-30T08:00:00.000Z";

const MACHINE = "agent37:eu:vm:i1";
const LANES = "background and edit runs of vitest; planning remote; environment match-local";
const CONNECTED = `agent37 ${MACHINE}: awake; ${LANES}`;
/** Each outage's summary line (`remoteSummaryLine`) and the listing's reason (`lane-planning.ts`). */
const OUTAGES: Readonly<Record<"refused" | "lost", { summary: string; notRun: NotRunReason }>> = {
  refused: {
    summary: `agent37 ${MACHINE}: refused (degraded disk: 12 MB/s); ${LANES}`,
    notRun: {
      kind: "not-planned",
      remote: MACHINE,
      state: "refused",
      why: "degraded disk: 12 MB/s",
    },
  },
  lost: {
    summary: `agent37 ${MACHINE}: unreachable (the host ended); ${LANES}`,
    notRun: {
      kind: "not-planned",
      remote: MACHINE,
      state: "unreachable",
      why: "the host ended",
      since: LOST_SINCE,
    },
  },
};

/** The summary of a stack whose wake found no pool free (`stackSummaryLine`, "waiting"). */
export const LEASE_SUMMARY = "stack dormant: waiting for lease: local 2/2";

export function resetRemotes(): void {
  remotes.splice(0);
  control.lease = false;
  control.listing = null;
  control.outage = null;
  control.wakeThrows = null;
}

/** `createDaemonRemote`'s stand-in: an on-demand `agent37` lane that serves once woken. */
export function fakeDaemonRemote(options: DaemonRemoteOptions): DaemonRemote {
  const made: FakeRemote = { root: options.root, wakes: 0 };
  remotes.push(made);
  const summary = (line: string) => options.note(line, REMOTE_SUMMARY_TOPIC);
  const real = remoteDormancy({
    lane: { provider: "agent37", runners: ["vitest"] },
    root: options.root,
    policy: options.policy,
    woke: () => summary(CONNECTED),
  });
  let waiting = false;
  const dormancy: RemoteDormancy = {
    dormant: () => real.dormant(),
    wake: () => {
      if (control.wakeThrows !== null) throw new Error(control.wakeThrows);
      if (!real.dormant()) return;
      made.wakes++;
      waiting = control.lease;
      if (waiting) summary(LEASE_SUMMARY);
      else void real.wake();
    },
    waitsForLease: () => waiting,
    settled: async () => {},
    why: () => (waiting && real.dormant() ? "dormant: waiting for lease: local 2/2" : null),
    keptEagerBy: () => real.keptEagerBy(),
  };
  summary(`agent37 ${DORMANT_TEXT}`);
  return {
    dormancy,
    wrap: <R extends RunnerAdapter>(spec: LaneSpec<R>): R => held(spec.local, summary),
    sleepRemote: async () => ({ kind: "none", reason: "a stand-in remote" }),
    beginExit: () => {},
    release: async () => {},
  };
}

/**
 * `runner` whose listing waits for `control.listing` while it is set, and
 * throws the outage's error, its summary down, while `control.outage` is.
 */
function held<R extends RunnerAdapter>(runner: R, summary: (line: string) => void): R {
  let down = false;
  return new Proxy(runner, {
    get(target, key, receiver) {
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      if (key !== "testFiles") return value.bind(target);
      return async (...args: unknown[]) => {
        if (control.listing !== null) await control.listing;
        const outage = control.outage === null ? null : OUTAGES[control.outage];
        if (outage !== null) {
          down = true;
          summary(outage.summary);
          throw new NotRunError(outage.notRun);
        }
        if (down) summary(CONNECTED);
        down = false;
        return value.apply(target, args) as unknown;
      };
    },
  });
}
