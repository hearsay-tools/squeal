import { describe, expect, it } from "vitest";
import { dormantFacts, dormantLine } from "../../../src/core/runner-host/remote/dormant-line.js";
import type { MachineCore } from "../../../src/core/runner-host/remote/remote-key.js";
import {
  type LaneReport,
  laneFacts,
  type RemoteFacts,
  remoteSummaryLine,
  type StackState,
  type SummaryInput,
  stackFacts,
  stackSummaryLine,
  storedFacts,
} from "../../../src/core/runner-host/remote/summary.js";
import { idleReleasedFacts, idleReleasedLine } from "../../../src/core/status/remote-status.js";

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
const MACHINE: MachineCore = {
  platform: "linux",
  arch: "x64",
  nodeVersion: "v26.13.0",
};

function summaryInput(
  reports: readonly LaneReport[],
  over: Partial<SummaryInput> = {},
): SummaryInput {
  return {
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
  };
}

interface FactsRow {
  readonly name: string;
  readonly line: string;
  readonly facts: RemoteFacts;
  readonly pool?: string;
}

describe("remote summary facts bridge table (row 026-81)", () => {
  const laneInputs: readonly { readonly name: string; readonly input: SummaryInput }[] = [
    {
      name: "lane awake with machine, proven, planning remote",
      input: summaryInput([{ state: "ready", provenAt: AT }]),
    },
    {
      name: "lane awake without machine, unproven, planning local",
      input: summaryInput([{ state: "ready" }], {
        machine: null,
        planning: "local",
        lanes: ["background"],
        runners: ["vitest"],
      }),
    },
    {
      name: "lane awake under remote-key with keyed machine and proven",
      input: summaryInput(
        [{ state: "ready", provenAt: AT, machine: "linux/arm64, Node v26.13.0" }],
        {
          environmentMode: "remote-key",
        },
      ),
    },
    {
      name: "lane sleeping",
      input: summaryInput([{ state: "asleep" }, { state: "asleep" }]),
    },
    {
      name: "lane connecting, planning local",
      input: summaryInput([{ state: "ready" }, { state: "connecting" }], { planning: "local" }),
    },
    {
      name: "lane not connected with machine null",
      input: summaryInput([{ state: "not connected" }], { machine: null }),
    },
    {
      name: "lane not connected with empty reports",
      input: summaryInput([]),
    },
    {
      name: "lane degraded-disk with reason and proven",
      input: summaryInput([{ state: "ready", provenAt: AT }], {
        degradedDisk: "degraded disk: 26 ms/sync, limit 10 ms",
      }),
    },
    {
      name: "lane degraded-disk unproven, planning local",
      input: summaryInput([{ state: "ready" }], {
        degradedDisk: "degraded disk: 26 ms/sync, limit 10 ms",
        planning: "local",
      }),
    },
    {
      name: "lane refused with reason, no next check",
      input: summaryInput(
        [{ state: "refused", reason: "degraded disk: 26 ms/sync, limit 10 ms" }],
        {
          provider: "command",
          machine: "cmd:lan-1",
        },
      ),
    },
    {
      name: "lane refused without reason",
      input: summaryInput([{ state: "refused" }], { provider: "ssh", machine: "build-box" }),
    },
    {
      name: "lane refused with next check (no force)",
      input: summaryInput([{ state: "refused", reason: "slow disk", nextCheckAt: CHECK_AT }], {
        provider: "command",
        machine: "cmd:lan-1",
        sleepsOnIdle: false,
      }),
    },
    {
      name: "lane refused with next check (forced sleep form), planning local",
      input: summaryInput([{ state: "refused", reason: "slow disk", nextCheckAt: CHECK_AT }], {
        provider: "agent37",
        machine: "agent37:eu:vm:1",
        sleepsOnIdle: true,
        planning: "local",
      }),
    },
    {
      name: "lane unreachable with reason",
      input: summaryInput([{ state: "unreachable", reason: "ssh exited 255" }], {
        provider: "ssh",
        machine: "build-box",
      }),
    },
    {
      name: "lane unreachable without reason, machine null",
      input: summaryInput([{ state: "unreachable" }], { provider: "ssh", machine: null }),
    },
    {
      name: "lane released",
      input: summaryInput([{ state: "ready", provenAt: AT }], { released: true }),
    },
  ];

  const pools = "local, lan-1, cloud";
  const passed = ["local full 2/2", "lan-1 unreachable (no route)"];

  function buildRows(): readonly FactsRow[] {
    const rows: FactsRow[] = [];

    for (const { name, input } of laneInputs) {
      rows.push({
        name,
        line: remoteSummaryLine(input),
        facts: laneFacts(input),
      });
    }

    rows.push(
      {
        name: "dormant line without machine",
        line: dormantLine("agent37", null),
        facts: dormantFacts("agent37", null),
      },
      {
        name: "dormant line with machine",
        line: dormantLine("agent37", MACHINE),
        facts: dormantFacts("agent37", MACHINE),
      },
      {
        name: "dormant stack with machine",
        line: `${dormantLine("stack", MACHINE)} (${pools})`,
        facts: dormantFacts("stack", MACHINE, pools),
      },
      {
        name: "idle-release line",
        line: idleReleasedLine(5),
        facts: idleReleasedFacts(5),
      },
    );

    const stackStates: readonly {
      readonly name: string;
      readonly state: StackState;
      readonly passed: readonly string[];
      readonly pool?: string;
    }[] = [
      { name: "stack dormant", state: { kind: "dormant" }, passed: [] },
      { name: "stack walking", state: { kind: "walking" }, passed: [] },
      {
        name: "stack local without lease or passed",
        state: { kind: "local", pool: "local", lease: null },
        passed: [],
        pool: "local",
      },
      {
        name: "stack local with lease and passed",
        state: { kind: "local", pool: "local", lease: "1 of 2" },
        passed,
        pool: "local",
      },
      { name: "stack here with passed", state: { kind: "here" }, passed },
      { name: "stack none with passed", state: { kind: "none", whenFull: "not-run" }, passed },
      {
        name: "stack none without passed",
        state: { kind: "none", whenFull: "not-run" },
        passed: [],
      },
      {
        name: "stack waiting for lease",
        state: { kind: "waiting", pools: ["local 2/2", "lan-1 unreachable", "cloud lacks jest"] },
        passed: [],
      },
    ];

    for (const entry of stackStates) {
      rows.push({
        name: entry.name,
        line: stackSummaryLine(entry.state, pools, entry.passed),
        facts: stackFacts(entry.state, pools, entry.passed),
        ...(entry.pool === undefined ? {} : { pool: entry.pool }),
      });
    }

    for (const { name, input } of laneInputs) {
      const inner = laneFacts(input);
      for (const withPassed of [false, true]) {
        const p = withPassed ? passed : [];
        const state: StackState = { kind: "remote", pool: "lan-1", line: inner.line, facts: inner };
        rows.push({
          name: `stack bound remote wrapping ${name}${withPassed ? " (with passed)" : ""}`,
          line: stackSummaryLine(state, pools, p),
          facts: stackFacts(state, pools, p),
          pool: "lan-1",
        });
      }
    }

    // Bound remote pool wrapping idle-release line (stands bare, without `pool <name>:` prefix).
    const idle = idleReleasedFacts(5);
    for (const withPassed of [false, true]) {
      const p = withPassed ? passed : [];
      const state: StackState = { kind: "remote", pool: "cloud", line: idle.line, facts: idle };
      rows.push({
        name: `stack bound remote wrapping idle-release${withPassed ? " (with passed)" : ""}`,
        line: stackSummaryLine(state, pools, p),
        facts: stackFacts(state, pools, p),
        pool: "cloud",
      });
    }

    // Bound remote pool wrapping dormant lines (defensive: pool prefix means not dormant).
    for (const [label, inner] of [
      ["dormant without machine", dormantFacts("agent37", null)],
      ["dormant with machine", dormantFacts("agent37", MACHINE)],
    ] as const) {
      const state: StackState = { kind: "remote", pool: "lan-1", line: inner.line, facts: inner };
      rows.push({
        name: `stack bound remote wrapping ${label}`,
        line: stackSummaryLine(state, pools, []),
        facts: stackFacts(state, pools, []),
        pool: "lan-1",
      });
    }

    // Bound remote pool constructed without precomputed `facts` (fallback path).
    const bareAwake = remoteSummaryLine(summaryInput([{ state: "ready", provenAt: AT }]));
    const bareState: StackState = { kind: "remote", pool: "lan-1", line: bareAwake };
    rows.push({
      name: "stack bound remote without inner facts falls back to line",
      line: stackSummaryLine(bareState, pools, passed),
      facts: stackFacts(bareState, pools, passed),
      pool: "lan-1",
    });

    return rows;
  }

  it("matches storedFacts(undefined, line) for every line shape the writers produce", () => {
    for (const row of buildRows()) {
      expect(row.facts.line, row.name).toBe(row.line);
      expect(row.facts.pool, row.name).toBe(row.pool);
      const { pool: _pool, ...fromLine } = row.facts;
      expect(storedFacts(undefined, row.line), row.name).toEqual(fromLine);
      expect(storedFacts(row.facts, row.line), `${row.name} (round-trip)`).toEqual(row.facts);
    }
  });

  it("uses stored facts only when their line equals the summary line, else reads the line", () => {
    const awakeLine = remoteSummaryLine(summaryInput([{ state: "ready", provenAt: AT }]));
    const custom: RemoteFacts = {
      line: awakeLine,
      remote: "custom-remote",
      state: "refused",
      reason: "from-value",
      nextCheck: { at: "2026-11-24T12:15:00.000Z", force: true },
      planningRemote: false,
      dormant: true,
      leaseWait: "pool-a 1/1",
      noPoolFree: null,
      idleReleased: false,
      pool: "custom-pool",
    };
    // Matching line: returns the stored value verbatim without re-parsing the line.
    expect(storedFacts(custom, awakeLine)).toEqual(custom);
    // Different line (older daemon overwrote summary only): ignores stale value, parses new line.
    const sleepingLine = remoteSummaryLine(summaryInput([{ state: "asleep" }]));
    expect(storedFacts(custom, sleepingLine)).toEqual(
      laneFacts(summaryInput([{ state: "asleep" }])),
    );
    // Malformed stored values fall back to parsing the line.
    for (const bad of [null, 42, "str", {}, { line: awakeLine }, { ...custom, state: "bogus" }]) {
      expect(storedFacts(bad, awakeLine)).toEqual(
        laneFacts(summaryInput([{ state: "ready", provenAt: AT }])),
      );
    }
  });
});
