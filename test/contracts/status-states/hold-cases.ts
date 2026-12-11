import {
  addCommandHold,
  type MergeHoldRow,
  mergeHoldMetaKey,
} from "../../../src/core/scheduler/hold-rows.js";
import type { Built, Case } from "./cases.js";
import { LIVE_DAEMON, NOW, type Scratch, seed } from "./fixture.js";

/*
 * Row 032-13: the `holds` case. The command holds' processes are judged in
 * the namespace `pid:[fixture]`: one there with a pid above any `pid_max`
 * has no `/proc` entry, so `harnessGone` finds it gone on every host; the
 * others are in another namespace, never known to be gone.
 */

const NAMESPACE = "pid:[fixture]";
/** Above Linux's largest `pid_max`, 2^22: no process has it. */
const NO_SUCH_PID = 2_147_480_001;

function holds(scratch: Scratch): Built {
  const { repo, store } = seed(scratch);
  const merge: MergeHoldRow = {
    v: 1,
    since: NOW - 30_000,
    revision: 2,
    paths: ["src/x.ts", "src/y.ts"],
    count: 5,
  };
  store.meta.set(mergeHoldMetaKey(repo.mainId), JSON.stringify(merge));
  addCommandHold(store, repo.mainId, {
    token: "t-remote",
    since: NOW - 20_000,
    until: NOW + 600_000,
    command: "npm run gate",
    wrapper: { pid: NO_SUCH_PID, startTime: 1, pidNamespace: NAMESPACE },
    child: null,
    placement: "remote",
    remoteMachineId: "m-1",
  });
  addCommandHold(store, repo.mainId, {
    token: "t-local",
    since: NOW - 40_000,
    until: NOW - 1_000,
    command: "make check",
    wrapper: { pid: 4242, startTime: 7, pidNamespace: "pid:[elsewhere]" },
    child: { pid: 4243, startTime: 8, pidNamespace: "pid:[elsewhere]" },
    placement: "local",
  });
  addCommandHold(store, repo.mainId, {
    token: "t-bare",
    since: NOW - 10_000,
    until: NOW + 1_000,
    command: "pnpm test",
    wrapper: null,
    child: null,
  });
  return {
    repo,
    store,
    daemon: { state: "alive", lastHeartbeatAt: LIVE_DAEMON.heartbeatAt },
    pidNamespace: NAMESPACE,
    gone: [NO_SUCH_PID],
  };
}

export const HOLD_CASES: readonly Case[] = [{ name: "holds", build: holds }];
