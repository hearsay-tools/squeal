import { describe, expect, it } from "vitest";
import { dormantLine } from "../../../src/core/runner-host/remote/dormant-line.js";
import type { MachineCore } from "../../../src/core/runner-host/remote/remote-key.js";
import {
  type LaneReport,
  type RemoteFacts,
  remoteSummaryLine,
  type StackState,
  type SummaryInput,
  stackSummaryLine,
  summaryFacts,
} from "../../../src/core/runner-host/remote/summary.js";
import { idleReleasedLine } from "../../../src/core/status/remote-status.js";

/*
 * Spec 026 D12.1 (row 026-20, lessons D2): the remote's one line in plain
 * `squeal status`: provider and machine, state, lanes and runners,
 * planning, environment mode, and the last proof or the reason.
 */

const AT = Date.UTC(2026, 10, 24, 12, 0, 0);

function line(reports: readonly LaneReport[], over: Partial<SummaryInput> = {}): string {
  return remoteSummaryLine({
    provider: "agent37",
    machine: "agent37:eu:vm:abc123",
    lanes: ["background", "edit"],
    runners: ["vitest", "node-test"],
    planning: "remote",
    environmentMode: "match-local",
    reports,
    degradedDisk: null,
    released: false,
    ...over,
  });
}

describe("the remote summary line (row 026-20)", () => {
  it("names an awake machine with its newest proof", () => {
    expect(
      line([
        { state: "ready", provenAt: AT - 1000 },
        { state: "ready", provenAt: AT },
      ]),
    ).toBe(
      "agent37 agent37:eu:vm:abc123: awake; background and edit runs of vitest, node-test; planning remote; environment match-local; proven at 2026-11-24T12:00:00.000Z",
    );
  });

  it("names a refusal and its reason before any other lane's state", () => {
    const reports: LaneReport[] = [
      { state: "ready", provenAt: AT },
      { state: "refused", reason: "degraded disk: 26 ms/sync, limit 10 ms" },
    ];
    expect(line(reports, { machine: "cmd:lan-1", provider: "command" })).toBe(
      "command cmd:lan-1: refused (degraded disk: 26 ms/sync, limit 10 ms); background and edit runs of vitest, node-test; planning remote; environment match-local",
    );
  });

  it("names an unreachable remote, and the target before a machine is acquired", () => {
    expect(
      line([{ state: "unreachable", reason: "ssh exited 255" }], {
        provider: "ssh",
        machine: "build-box",
      }),
    ).toMatch(/^ssh build-box: unreachable \(ssh exited 255\); /);
    expect(line([{ state: "not connected" }], { machine: null })).toMatch(
      /^agent37: not connected; /,
    );
  });

  it("names a degraded disk the runs go to anyway", () => {
    expect(
      line([{ state: "ready" }], { degradedDisk: "degraded disk: 26 ms/sync, limit 10 ms" }),
    ).toMatch(
      /^agent37 agent37:eu:vm:abc123: degraded-disk \(degraded disk: 26 ms\/sync, limit 10 ms\); /,
    );
  });

  it("names connecting, sleeping and released", () => {
    expect(line([{ state: "ready" }, { state: "connecting" }])).toMatch(/: connecting; /);
    expect(line([{ state: "asleep" }, { state: "asleep" }])).toMatch(/: sleeping; /);
    expect(line([{ state: "ready" }], { released: true })).toMatch(/: released; /);
  });

  it("names the remote machine its results are keyed to under remote-key", () => {
    expect(
      line([{ state: "ready", machine: "linux/riscv64, Node v26.13.0" }], {
        environmentMode: "remote-key",
      }),
    ).toContain("; environment remote-key (linux/riscv64, Node v26.13.0)");
  });
});

const CHECK_AT = Date.UTC(2026, 10, 24, 12, 15, 0);
const CHECK_ISO = "2026-11-24T12:15:00.000Z";
const MACHINE: MachineCore = {
  platform: "linux",
  arch: "x64",
  nodeVersion: "v26.13.0",
};
const POOLS = "local, lan-1, cloud";
const PASSED = ["local full 2/2", "lan-1 unreachable (no route)"];

interface FactsCase {
  readonly name: string;
  readonly line: string;
  readonly expected: Omit<RemoteFacts, "line">;
}

describe("summaryFacts pins every summary line shape (row 026-81)", () => {
  const cases: readonly FactsCase[] = [
    // Lane states: awake, sleeping, connecting, not connected, degraded-disk, refused, unreachable, released.
    {
      name: "lane awake with machine, proven, planning remote",
      line: line([{ state: "ready", provenAt: AT }]),
      expected: {
        remote: "agent37 agent37:eu:vm:abc123",
        state: "awake",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane awake without machine, unproven, planning local",
      line: line([{ state: "ready" }], {
        machine: null,
        planning: "local",
        lanes: ["background"],
        runners: ["vitest"],
      }),
      expected: {
        remote: "agent37",
        state: "awake",
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane awake under remote-key with keyed machine and proven",
      line: line([{ state: "ready", provenAt: AT, machine: "linux/arm64, Node v26.13.0" }], {
        environmentMode: "remote-key",
      }),
      expected: {
        remote: "agent37 agent37:eu:vm:abc123",
        state: "awake",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane sleeping with machine, planning remote",
      line: line([{ state: "asleep" }, { state: "asleep" }]),
      expected: {
        remote: "agent37 agent37:eu:vm:abc123",
        state: "sleeping",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane sleeping without machine, planning local",
      line: line([{ state: "asleep" }], { machine: null, planning: "local" }),
      expected: {
        remote: "agent37",
        state: "sleeping",
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane connecting with machine, planning local",
      line: line([{ state: "ready" }, { state: "connecting" }], { planning: "local" }),
      expected: {
        remote: "agent37 agent37:eu:vm:abc123",
        state: "connecting",
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane connecting without machine, planning remote",
      line: line([{ state: "connecting" }], { machine: null }),
      expected: {
        remote: "agent37",
        state: "connecting",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane not connected without machine, planning remote",
      line: line([{ state: "not connected" }], { machine: null }),
      expected: {
        remote: "agent37",
        state: "not connected",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane not connected with machine (empty reports), planning local",
      line: line([], { planning: "local" }),
      expected: {
        remote: "agent37 agent37:eu:vm:abc123",
        state: "not connected",
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane degraded-disk with reason, proven, planning remote",
      line: line([{ state: "ready", provenAt: AT }], {
        degradedDisk: "degraded disk: 26 ms/sync, limit 10 ms",
      }),
      expected: {
        remote: "agent37 agent37:eu:vm:abc123",
        state: "degraded-disk",
        reason: "degraded disk: 26 ms/sync, limit 10 ms",
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane degraded-disk without machine, unproven, planning local",
      line: line([{ state: "ready" }], {
        machine: null,
        degradedDisk: "degraded disk: 26 ms/sync, limit 10 ms",
        planning: "local",
      }),
      expected: {
        remote: "agent37",
        state: "degraded-disk",
        reason: "degraded disk: 26 ms/sync, limit 10 ms",
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane refused with reason, no next check, planning remote",
      line: line([{ state: "refused", reason: "degraded disk: 26 ms/sync, limit 10 ms" }], {
        provider: "command",
        machine: "cmd:lan-1",
      }),
      expected: {
        remote: "command cmd:lan-1",
        state: "refused",
        reason: "degraded disk: 26 ms/sync, limit 10 ms",
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane refused without reason, no next check",
      line: line([{ state: "refused" }], { provider: "ssh", machine: "build-box" }),
      expected: {
        remote: "ssh build-box",
        state: "refused",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane refused with reason and plain next disk check (no force)",
      line: line([{ state: "refused", reason: "slow disk", nextCheckAt: CHECK_AT }], {
        provider: "command",
        machine: "cmd:lan-1",
        sleepsOnIdle: false,
      }),
      expected: {
        remote: "command cmd:lan-1",
        state: "refused",
        reason: "slow disk",
        nextCheck: { at: CHECK_ISO, force: false },
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane refused with reason and forced-sleep next disk check, planning local",
      line: line([{ state: "refused", reason: "slow disk", nextCheckAt: CHECK_AT }], {
        provider: "agent37",
        machine: "agent37:eu:vm:1",
        sleepsOnIdle: true,
        planning: "local",
      }),
      expected: {
        remote: "agent37 agent37:eu:vm:1",
        state: "refused",
        reason: "slow disk",
        nextCheck: { at: CHECK_ISO, force: true },
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane refused without reason and forced-sleep next disk check, without machine",
      line: line([{ state: "refused", nextCheckAt: CHECK_AT }], {
        machine: null,
        sleepsOnIdle: true,
      }),
      expected: {
        remote: "agent37",
        state: "refused",
        reason: null,
        nextCheck: { at: CHECK_ISO, force: true },
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane unreachable with reason and machine",
      line: line([{ state: "unreachable", reason: "ssh exited 255" }], {
        provider: "ssh",
        machine: "build-box",
      }),
      expected: {
        remote: "ssh build-box",
        state: "unreachable",
        reason: "ssh exited 255",
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane unreachable without reason and without machine, planning local",
      line: line([{ state: "unreachable" }], {
        provider: "ssh",
        machine: null,
        planning: "local",
      }),
      expected: {
        remote: "ssh",
        state: "unreachable",
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane released with machine, planning remote",
      line: line([{ state: "ready", provenAt: AT }], { released: true }),
      expected: {
        remote: "agent37 agent37:eu:vm:abc123",
        state: "released",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "lane released without machine, planning local",
      line: line([{ state: "ready" }], { machine: null, planning: "local", released: true }),
      expected: {
        remote: "agent37",
        state: "released",
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },

    // Dormant and idle-release lines.
    {
      name: "dormant line without machine",
      line: dormantLine("agent37", null),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "dormant line with machine",
      line: dormantLine("agent37", MACHINE),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "dormant stack line with machine",
      line: `${dormantLine("stack", MACHINE)} (${POOLS})`,
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "idle-release line",
      line: idleReleasedLine(5),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: true,
      },
    },

    // Every StackState with and without passed pools.
    {
      name: "stack dormant without passed",
      line: stackSummaryLine({ kind: "dormant" }, POOLS, []),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack dormant with passed",
      line: stackSummaryLine({ kind: "dormant" }, POOLS, PASSED),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack walking without passed",
      line: stackSummaryLine({ kind: "walking" }, POOLS, []),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack walking with passed",
      line: stackSummaryLine({ kind: "walking" }, POOLS, PASSED),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack local without lease or passed",
      line: stackSummaryLine({ kind: "local", pool: "local", lease: null }, POOLS, []),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack local with lease and passed",
      line: stackSummaryLine({ kind: "local", pool: "local", lease: "1 of 2" }, POOLS, PASSED),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack here without passed",
      line: stackSummaryLine({ kind: "here" }, POOLS, []),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack here with passed",
      line: stackSummaryLine({ kind: "here" }, POOLS, PASSED),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack none without passed",
      line: stackSummaryLine({ kind: "none", whenFull: "not-run" }, POOLS, []),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: null,
        noPoolFree: "",
        idleReleased: false,
      },
    },
    {
      name: "stack none with passed",
      line: stackSummaryLine({ kind: "none", whenFull: "not-run" }, POOLS, PASSED),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: null,
        noPoolFree: "local full 2/2; lan-1 unreachable (no route)",
        idleReleased: false,
      },
    },
    {
      name: "stack waiting for lease without passed",
      line: stackSummaryLine(
        { kind: "waiting", pools: ["local 2/2", "lan-1 unreachable", "cloud lacks jest"] },
        POOLS,
        [],
      ),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: "local 2/2, lan-1 unreachable, cloud lacks jest",
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack waiting for lease with passed",
      line: stackSummaryLine(
        { kind: "waiting", pools: ["local 2/2", "lan-1 unreachable"] },
        POOLS,
        PASSED,
      ),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: "local 2/2, lan-1 unreachable",
        noPoolFree: null,
        idleReleased: false,
      },
    },

    // Bound remote pool wrapping lane lines (with and without passed), idle-release, and dormant.
    {
      name: "stack bound remote wrapping awake lane without passed",
      line: stackSummaryLine(
        {
          kind: "remote",
          pool: "lan-1",
          line: line([{ state: "ready", provenAt: AT }], {
            provider: "command",
            machine: "cmd:lan-1",
          }),
        } satisfies StackState,
        POOLS,
        [],
      ),
      expected: {
        remote: "pool lan-1: command cmd:lan-1",
        state: "awake",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack bound remote wrapping awake lane with passed",
      line: stackSummaryLine(
        {
          kind: "remote",
          pool: "lan-1",
          line: line([{ state: "ready", provenAt: AT }], {
            provider: "command",
            machine: "cmd:lan-1",
          }),
        },
        POOLS,
        PASSED,
      ),
      expected: {
        remote: "pool lan-1: command cmd:lan-1",
        state: "awake",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack bound remote wrapping refused lane with next check and passed",
      line: stackSummaryLine(
        {
          kind: "remote",
          pool: "cloud",
          line: line([{ state: "refused", reason: "slow disk", nextCheckAt: CHECK_AT }], {
            provider: "agent37",
            machine: "agent37:eu:vm:1",
            sleepsOnIdle: true,
            planning: "local",
          }),
        },
        POOLS,
        PASSED,
      ),
      expected: {
        remote: "pool cloud: agent37 agent37:eu:vm:1",
        state: "refused",
        reason: "slow disk",
        nextCheck: { at: CHECK_ISO, force: true },
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack bound remote wrapping unreachable lane without passed",
      line: stackSummaryLine(
        {
          kind: "remote",
          pool: "lan-1",
          line: line([{ state: "unreachable", reason: "ssh exited 255" }], {
            provider: "ssh",
            machine: "build-box",
          }),
        },
        POOLS,
        [],
      ),
      expected: {
        remote: "pool lan-1: ssh build-box",
        state: "unreachable",
        reason: "ssh exited 255",
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "stack bound remote wrapping idle-release line (stands bare, without pool prefix)",
      line: stackSummaryLine(
        { kind: "remote", pool: "cloud", line: idleReleasedLine(5) },
        POOLS,
        PASSED,
      ),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: true,
      },
    },
    {
      name: "stack bound remote wrapping dormant line (pool prefix makes dormant false)",
      line: stackSummaryLine(
        { kind: "remote", pool: "lan-1", line: dormantLine("agent37", MACHINE) },
        POOLS,
        [],
      ),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
  ];

  it("reads the expected facts for every line shape the writers produce", () => {
    for (const c of cases) {
      expect(summaryFacts(c.line), c.name).toEqual({ line: c.line, ...c.expected });
    }
  });

  // Proposed row 026-93: the text patterns in summaryFacts preserve today's exact base
  // behaviour, including these known misreadings. Fixing them is a product decision under
  // proposed row 026-93, not part of this restructuring.
  const misreadings: readonly FactsCase[] = [
    {
      name: "026-93: reason holding ');' is cut at the first ');'",
      line: line([{ state: "refused", reason: "its tree stayed different at a (x); b.ts" }], {
        provider: "agent37",
        machine: "box",
      }),
      expected: {
        remote: "agent37 box",
        state: "refused",
        reason: "its tree stayed different at a (x",
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "026-93: reason spanning lines gives no state at all",
      line: line([{ state: "refused", reason: "first line\nsecond line" }], {
        provider: "agent37",
        machine: "box",
      }),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "026-93: reason holding '; planning remote;' under local planning reads planningRemote true",
      line: line([{ state: "unreachable", reason: "hint; planning remote; retry" }], {
        provider: "agent37",
        machine: "box",
        planning: "local",
      }),
      expected: {
        remote: "agent37 box",
        state: "unreachable",
        reason: "hint; planning remote; retry",
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "026-93: refused reason holding the next-check phrase matches nextCheck without nextCheckAt",
      line: line(
        [
          {
            state: "refused",
            reason: `saw; disk measured again at the first run or wait from ${CHECK_ISO}; wait`,
          },
        ],
        { provider: "command", machine: "cmd:lan-1", planning: "local" },
      ),
      expected: {
        remote: "command cmd:lan-1",
        state: "refused",
        reason: `saw; disk measured again at the first run or wait from ${CHECK_ISO}; wait`,
        nextCheck: { at: CHECK_ISO, force: false },
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "026-93: lease-wait pools spanning lines give leaseWait null while dormant stays true",
      line: stackSummaryLine({ kind: "waiting", pools: ["local 2/2\nlan-1 1/1"] }, POOLS, []),
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: true,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "026-93: dormant line with parentheses in machine description reads dormant false",
      line: "agent37 (linux/x64 (custom), dormant): starts on first code edit or squeal run",
      expected: {
        remote: null,
        state: null,
        reason: null,
        nextCheck: null,
        planningRemote: false,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
    {
      name: "026-93: passed pool text holding '; planning remote;' under local planning reads planningRemote true",
      line: stackSummaryLine(
        {
          kind: "remote",
          pool: "lan-1",
          line: line([{ state: "ready" }], {
            provider: "command",
            machine: "cmd:lan-1",
            planning: "local",
          }),
        },
        POOLS,
        ["other; planning remote; skipped"],
      ),
      expected: {
        remote: "pool lan-1: command cmd:lan-1",
        state: "awake",
        reason: null,
        nextCheck: null,
        planningRemote: true,
        dormant: false,
        leaseWait: null,
        noPoolFree: null,
        idleReleased: false,
      },
    },
  ];

  it("pins today's pattern misreadings (proposed row 026-93)", () => {
    for (const c of misreadings) {
      expect(summaryFacts(c.line), c.name).toEqual({ line: c.line, ...c.expected });
    }
  });
});
