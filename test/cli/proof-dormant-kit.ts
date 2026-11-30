import type {
  DaemonRemote,
  DaemonRemoteOptions,
  LaneSpec,
} from "../../src/core/runner-host/remote/daemon-lane.js";
import { type RemoteDormancy, remoteDormancy } from "../../src/core/runner-host/remote/dormant.js";
import { DORMANT_TEXT, REMOTE_SUMMARY_TOPIC } from "../../src/core/runner-host/remote/summary.js";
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
 * is set, a listing waits for it, as a listing waits for the connect. No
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
export const control: { lease: boolean; listing: Promise<void> | null } = {
  lease: false,
  listing: null,
};

/** The summary of a stack whose wake found no pool free (`stackSummaryLine`, "waiting"). */
export const LEASE_SUMMARY = "stack dormant: waiting for lease: local 2/2";

export function resetRemotes(): void {
  remotes.splice(0);
  control.lease = false;
  control.listing = null;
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
    woke: () => summary("agent37 agent37:eu:vm:i1: connected"),
  });
  let waiting = false;
  const dormancy: RemoteDormancy = {
    dormant: () => real.dormant(),
    wake: () => {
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
    wrap: <R extends RunnerAdapter>(spec: LaneSpec<R>): R => held(spec.local),
    sleepRemote: async () => ({ kind: "none", reason: "a stand-in remote" }),
    beginExit: () => {},
    release: async () => {},
  };
}

/** `runner` whose listing waits for `control.listing` while it is set. */
function held<R extends RunnerAdapter>(runner: R): R {
  return new Proxy(runner, {
    get(target, key, receiver) {
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      if (key !== "testFiles") return value.bind(target);
      return async (...args: unknown[]) => {
        if (control.listing !== null) await control.listing;
        return value.apply(target, args) as unknown;
      };
    },
  });
}
