import { spawn } from "node:child_process";
import { describe, expect, it, onTestFinished } from "vitest";
import { pidNamespace, readProcStat } from "../../src/core/delivery/harness-process.js";
import { type CommandHoldEntry, commandHoldMetaKey } from "../../src/core/scheduler/hold-rows.js";
import { formatStatus } from "../../src/core/status/format-status.js";
import { holdLine, holdVerdictLine } from "../../src/core/status/holds.js";
import { buildSnapshot } from "../../src/core/status/snapshot.js";
import type { StatusHold } from "../../src/core/types/standing.js";
import type { HarnessProcess } from "../../src/core/types/store-records.js";
import { holdSide, mergeRepo } from "../scheduler/merge-hold-fixture.js";

/*
 * Spec 030 D6.2 (row 030-05): status carries where a held command runs, as
 * its start recorded it, on the command hold of `holds`, and says it in the
 * hold's line. Agent status stays minimal: no permit, no process tree. A
 * hold with no recorded placement reads as before (`command-hold.test.ts`).
 */

function processOf(pid: number): HarnessProcess {
  const stat = readProcStat(pid);
  const namespace = pidNamespace();
  if (stat === null || namespace === null) throw new Error(`no /proc entry for ${pid}`);
  return { pid, startTime: stat.startTime, pidNamespace: namespace };
}

function sleeper(): HarnessProcess {
  const child = spawn("sleep", ["60"], { stdio: "ignore" });
  onTestFinished(() => {
    child.kill("SIGKILL");
  });
  if (child.pid === undefined) throw new Error("sleep did not start");
  return processOf(child.pid);
}

async function statusWith(over: Partial<CommandHoldEntry>) {
  const s = holdSide(mergeRepo());
  await s.scheduler.start();
  await s.rest();
  const since = Date.now() - 5_000;
  const entry: CommandHoldEntry = {
    token: "t1",
    since,
    until: since + 60 * 60_000,
    command: "pytest -x",
    wrapper: processOf(process.pid),
    child: sleeper(),
    ...over,
  };
  s.store.meta.set(commandHoldMetaKey(s.worktreeId), JSON.stringify({ v: 1, entries: [entry] }));
  const now = Date.now();
  const snapshot = buildSnapshot(s.store, s.root, now);
  return { entry, snapshot, text: formatStatus(snapshot, now).split("\n") };
}

describe("status: a held command's placement (spec 030 D6.2)", { timeout: 60_000 }, () => {
  it("a remote command carries its machine in holds and its line, and nothing more", async () => {
    const { entry, snapshot, text } = await statusWith({
      placement: "remote",
      remoteMachineId: "m-1",
    });
    expect(snapshot.holds).toEqual([
      {
        cause: "command",
        since: entry.since,
        command: "pytest -x",
        pid: entry.child?.pid,
        until: entry.until,
        placement: "remote",
        remoteMachineId: "m-1",
      },
    ]);
    expect(text[1]).toMatch(
      new RegExp(
        `^On hold: \`squeal hold\` since \\d\\d:\\d\\d:\\d\\d, for \`pytest -x\` \\(pid ${entry.child?.pid}\\) on remote m-1, until it exits, at most until \\d\\d:\\d\\d:\\d\\d; edits are recorded and not run\\. \`squeal start\` keeps a live remote hold until it exits\\.$`,
      ),
    );
    // D6.2: no permit table and no process tree in agent status or its JSON.
    const json = JSON.stringify(snapshot);
    for (const field of ["permitIndex", "wrapperPid", "heldCommands", "cpuPct", "privateBytes"])
      expect(json).not.toContain(field);
    expect(text.join("\n")).not.toMatch(/permit|Held commands/);
  });

  it("a local command reads `locally`", async () => {
    const { snapshot, text } = await statusWith({ placement: "local" });
    expect(snapshot.holds?.[0]).toMatchObject({ cause: "command", placement: "local" });
    expect(snapshot.holds?.[0]).not.toHaveProperty("remoteMachineId");
    expect(text[1]).toMatch(/ \(pid \d+\) locally, until it exits, at most until /);
  });
});

describe("the hold's lines name its placement only when recorded", () => {
  const base: StatusHold = {
    cause: "command",
    since: Date.UTC(2026, 11, 7, 12, 0),
    command: "pytest -x",
    pid: 4242,
    until: Date.UTC(2026, 11, 7, 13, 0),
  };

  it("the verdict line of a wait on a remote command", () => {
    const remote: StatusHold = { ...base, placement: "remote", remoteMachineId: "m-1" };
    expect(holdVerdictLine(remote)).toMatch(
      /^On hold: `squeal hold` for `pytest -x` \(pid 4242\) on remote m-1, until it exits, at most until \d\d:\d\d:\d\d; no verdict, since edits are recorded and not run\. `squeal start` keeps a live remote hold until it exits\.$/,
    );
  });

  it("a remote command with no machine recorded, and one with no placement", () => {
    expect(holdLine({ ...base, placement: "remote" })).toContain(
      "(pid 4242) on a remote machine, until it exits",
    );
    const plain = holdLine(base);
    expect(plain).toContain("for `pytest -x` (pid 4242), until it exits");
    expect(holdVerdictLine(base)).toContain("for `pytest -x` (pid 4242), until it exits");
  });

  it("an ending hold names its placement before its reason", () => {
    const gone: StatusHold = { ...base, placement: "local", gone: true };
    expect(holdLine(gone)).toMatch(
      /for `pytest -x` \(pid 4242\) locally; its command is gone; the daemon ends the hold at its next heartbeat\.$/,
    );
  });
});
