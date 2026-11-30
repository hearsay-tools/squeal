import type {
  DaemonRemote,
  DaemonRemoteOptions,
  LaneSpec,
} from "../../src/core/runner-host/remote/daemon-lane.js";
import { remoteDormancy } from "../../src/core/runner-host/remote/dormant.js";
import { DORMANT_TEXT, REMOTE_SUMMARY_TOPIC } from "../../src/core/runner-host/remote/summary.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";

/*
 * Row 023-94 (issue #329): a stand-in for the remote a daemon makes from
 * remote.json, for a test that mocks `createDaemonRemote` with it. Its
 * dormancy is the production one (`remote/dormant.ts`) over an `agent37`
 * lane with no `start` field, so it starts on demand (spec 026 D14.1); its
 * summary is the one the daemon stores, `agent37 <DORMANT_TEXT>` while
 * dormant. Woken, it serves: every run stays here (`wrap` gives `local`).
 * No machine, provider API or remote host is reached.
 */

/** One stand-in remote a daemon made, its wakes counted. */
export interface FakeRemote {
  readonly root: string;
  wakes: number;
}

/** The remotes made in this test file; cleared by `resetRemotes`. */
export const remotes: FakeRemote[] = [];

export function resetRemotes(): void {
  remotes.splice(0);
}

/** `createDaemonRemote`'s stand-in: an on-demand `agent37` lane that serves once woken. */
export function fakeDaemonRemote(options: DaemonRemoteOptions): DaemonRemote {
  const made: FakeRemote = { root: options.root, wakes: 0 };
  remotes.push(made);
  const summary = (line: string) => options.note(line, REMOTE_SUMMARY_TOPIC);
  const dormancy = remoteDormancy({
    lane: { provider: "agent37", runners: ["vitest"] },
    root: options.root,
    policy: options.policy,
    woke: () => {
      made.wakes++;
      summary("agent37 agent37:eu:vm:i1: connected");
    },
  });
  summary(`agent37 ${DORMANT_TEXT}`);
  return {
    dormancy,
    wrap: <R extends RunnerAdapter>(spec: LaneSpec<R>): R => spec.local,
    sleepRemote: async () => ({ kind: "none", reason: "a stand-in remote" }),
    beginExit: () => {},
    release: async () => {},
  };
}
