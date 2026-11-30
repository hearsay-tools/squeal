import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import {
  createDaemonRemote,
  DORMANT_TEXT,
} from "../../../src/core/runner-host/remote/daemon-lane.js";
import {
  recordVerifiedMachine,
  verifiedPool,
} from "../../../src/core/runner-host/remote/machine-record.js";
import { isLocalPool, stackFor } from "../../../src/core/runner-host/remote/pools.js";
import {
  loadRemoteSettings,
  remoteSettingsPath,
} from "../../../src/core/runner-host/remote/settings.js";
import { REMOTE_SUMMARY_TOPIC } from "../../../src/core/runner-host/remote/summary.js";
import { remoteDormant } from "../../../src/core/status/remote-status.js";
import type { AbsolutePath, EpochMs } from "../../../src/core/types/common.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { open } from "../../store/helpers.js";

/*
 * Spec 026 D29.3 (row 026-70): under `"remote-key"` the dormant summary of
 * a legacy entry names the machine its keys are for, the clone's record of
 * the last verified one (D26): `remote agent37 (linux/x64, Node v26.13.0,
 * dormant)`. Without a record, or under `"match-local"`, it reads as before.
 * The line still reads as dormant (`remoteDormant`), so a listing wait
 * settles at once.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-dormant-machine-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const MACHINE = { nodeVersion: "v26.13.0", platform: "linux", arch: "x64" };
const NAMED = "ssh (linux/x64, Node v26.13.0, dormant): starts on first code edit or squeal run";
let n = 0;

/** The dormant summary of an `ssh` legacy entry `entry`; with `recorded`, the clone holds a record. */
function summaryOf(entry: Record<string, unknown>, recorded: boolean, withStore = true): string {
  const dir = join(scratch, `s${++n}`);
  const root = join(dir, "repo");
  mkdirSync(root, { recursive: true });
  mkdirSync(join(dir, "xdg", "squeal"), { recursive: true });
  execFileSync("git", ["init", "-q", root]);
  const real = realpathSync(root) as AbsolutePath;
  const commonDir = join(real, ".git") as AbsolutePath;
  const env = { XDG_CONFIG_HOME: join(dir, "xdg"), XDG_STATE_HOME: join(dir, "state") };
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify({
      repositories: {
        [real]: { target: "box", start: "on-demand", runners: ["vitest"], ...entry },
      },
    }),
  );
  const store = open(commonDir);
  const found = stackFor(loadRemoteSettings(env), real, commonDir);
  const pool = found?.stack.pools[0];
  if (found === null || pool === undefined || isLocalPool(pool)) throw new Error("no lane");
  if (recorded) recordVerifiedMachine(store, verifiedPool(found.key, pool), MACHINE, 1 as EpochMs);
  const summaries: string[] = [];
  const remote = createDaemonRemote({
    root: real,
    commonDir,
    version: "0.0.0-test",
    launch: { execPath: process.execPath, execArgv: [], cli: join(dir, "squeal.mjs") },
    policy: () => DEFAULT_POLICY,
    note: (text, topic) => {
      if (topic === REMOTE_SUMMARY_TOPIC) summaries.push(text);
    },
    lastNote: () => undefined,
    log: () => {},
    env,
    ...(withStore ? { machineRecords: store } : {}),
  });
  expect(remote?.dormancy.dormant()).toBe(true);
  const last = summaries.at(-1);
  if (last === undefined) throw new Error("no summary");
  return last;
}

describe("the dormant summary names the machine its keys are for (spec 026 D29.3)", () => {
  it('names the recorded machine under "remote-key", and still reads as dormant', () => {
    const line = summaryOf({}, true);
    expect(line).toBe(NAMED);
    expect(remoteDormant(line)).toBe(true);
  });

  it('reads as before with no record, with no store, and under "match-local"', () => {
    expect(summaryOf({}, false)).toBe(`ssh ${DORMANT_TEXT}`);
    expect(summaryOf({}, true, false)).toBe(`ssh ${DORMANT_TEXT}`);
    expect(summaryOf({ environmentMode: "match-local" }, true)).toBe(`ssh ${DORMANT_TEXT}`);
  });
});
