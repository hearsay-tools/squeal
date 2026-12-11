import { json, type PolicyCase } from "./generate.js";

/*
 * Row 032-11: one case per value of each scalar key of the policy: valid
 * values, a wrong type, and out-of-range values where the rule has a range.
 * Lists with entries (projects, check groups, containers, runtime files,
 * commands) are in `cases-lists.ts`.
 */

/** A key path, then the values to try at it. */
const KEYS: readonly (readonly [string, readonly unknown[]])[] = [
  ["interrupt.onRegression", [false, "yes", null]],
  ["stop.blockOnKnownFailures", [true, 1]],
  ["stop.requireFullSuite", [true, "x"]],
  ["stop.waitMs", [5000, 2.5, 0, "5", -1]],
  ["stop.requireSlowSuite", [true, null]],
  ["stop.slowWaitMs", [0, [], -0.5]],
  ["stop.maxHolds", [3, "3", 0, 1.5, 1e21]],
  ["testCommand.denyWhenCurrent", [true, 0]],
  ["baseline.onStart", ["lookup-then-run-missing", "lookup-only", 5, "lookup"]],
  [
    "inputs",
    [
      ["fixtures/**"],
      { "test/a.test.ts": ["fix/**"], "test/{b,c}/**": [] },
      ["!fixtures/skip/**", "fixtures/**"],
      "x",
      ["fix", 1],
      ["[b-a]"],
      ["!"],
      ["!!x"],
      { "[z-a]": ["x"] },
      { "!x": ["y"] },
      { "a/**": ["/abs"] },
      { "a/**": "x" },
    ],
  ],
  ["observe.runtimeInputs", [false, "no"]],
  ["env.allowlist", [["HOME", "CI"], ["A", 1], "HOME"]],
  ["runner.tierSize", [8, "8", 0]],
  ["runner.backlogTierSize", [100, true, -3]],
  ["runner.timeoutMs", [null, 1000, "x", 0]],
  ["runner.hostIdleMinutes", [0, 15, null, 9007199254740992, -1, 2.5, "1"]],
  ["runner.nice", [0, 19, 20, 5.5, -1, "10"]],
  ["vitest.excludeProjects", [["e2e"], "e2e", [1]]],
  ["vitest.exclude", [["dist/**"], ["[b-a]"], ["!dist/**"], 3]],
  ["slow.include", [["**/*.slow.test.ts", "[b-a]", "ok/**", "{x"], "x", [1]]],
  ["slow.maxWorkers", [4, 0]],
  ["slow.maxLoadPerCpu", [0.5, 0, "1"]],
  ["slow.maxDeferMs", [0, -1]],
  ["slow.maxParallel", [2, 2.5]],
  ["slow.rank", ["duration", "speed"]],
  ["slow.trigger", ["idle", "always"]],
  ["slow.quietMs", [100, -100]],
  ["delivery.uncoveredEdits", [false, "false"]],
  ["daemon.idleExitMinutes", [5, 0.5, 0, "5"]],
  ["daemon.unusedExitMinutes", [10, -1]],
  ["daemon.maxCommitDaemons", [2, null, 0, "2"]],
  ["store.retentionDays", [0, 30, -1]],
  ["store.maxSizeMb", [512.5, null, 0, "1"]],
  ["ci.proof.ignore", [["docs/**", "!docs/keep.md"], ["!"], ["[b-a]"], "x"]],
  ["complexity.enabled", [false, "no"]],
  ["complexity.threshold", [12, 20.0, 1e21, 2.5, 0, "20"]],
  ["complexity.include", [["src/**"], ["[b-a]"], ["!src/**"], "src"]],
  ["complexity.exclude", [[], ["{a,b"], 1]],
  ["complexity.maxFileBytes", [2048, -5, "2048"]],
  ["complexity.blocking", [true, 1]],
  ["coverage.enabled", [false, "no"]],
  ["coverage.untested", [false, 0]],
  ["coverage.exclude", [["gen/**"], ["[b-a]"]]],
  ["coverage.children", [true, "yes"]],
  ["crap.enabled", [false, null]],
  ["crap.threshold", [12.5, 0, "30"]],
  ["lint.enabled", [true, "on"]],
  ["lint.include", [["src/**"], ["[b-a]"]]],
  ["lint.exclude", [["gen/**"], 5]],
  ["lint.blocking", [true, 1]],
  ["lint.tools", [["eslint"], [], ["tslint"], "eslint"]],
  [
    "shared.ref",
    [
      "refs/squeal",
      "refs/a_b/c-1.x",
      null,
      "refs/heads/x",
      "refs/tags",
      "refs",
      "refs/a..b",
      "refs/x.lock",
      "refs/.x",
      "refs//x",
      "heads/x",
      5,
    ],
  ],
  ["shared.lookAgain.everySeconds", [60, 0, 2147484, 2147483, "60"]],
  ["shared.lookAgain.forSeconds", [0, -1, 1.5]],
  ["remote.allowed", [false, "no"]],
  ["remote.ignoredInputs", ["refuse", "here", "x"]],
  [
    "remote.setup",
    [".squeal/remote-setup.sh", null, "../x", ".git/hooks/x", "/abs", "a//b", "./a", "a\u0000b", 5],
  ],
  ["gate.groups", [["tests", "e2e"], null, "tests", [1]]],
  ["node", ["session", "project", "other", 1]],
  ["watcher.legacy", [true, "yes"]],
];

/** `{ a: { b: value } }` for the path `a.b`. */
function at(path: string, value: unknown): unknown {
  return path
    .split(".")
    .reverse()
    .reduce((inner, key) => ({ [key]: inner }), value);
}

export function keyCases(): PolicyCase[] {
  const cases: PolicyCase[] = KEYS.flatMap(([path, values]) =>
    values.map((value) => ({
      kind: "load" as const,
      name: `${path} = ${JSON.stringify(value) ?? "undefined"}`,
      file: json(at(path, value)),
    })),
  );
  const section = (name: string, value: unknown): PolicyCase => ({
    kind: "load",
    name,
    file: json(value),
  });
  return [
    ...cases,
    section("{}: the defaults", {}),
    section("a section that is no object", {
      stop: 5,
      ci: { proof: 3 },
      shared: { lookAgain: [] },
    }),
    section("unknown keys at the top and nested", {
      typo: 1,
      stop: { waitMs: 10, typo: true },
      ci: { proof: { ignore: [], x: 1 } },
      shared: { lookAgain: { everySeconds: 5, y: [] } },
      watcher: { other: 1 },
      "10": 1,
      "": 2,
    }),
    section("an unknown key named __proto__", JSON.parse('{"__proto__": {"x": 1}, "a.b": 1}')),
    section("both exit bounds set", { daemon: { idleExitMinutes: 5, unusedExitMinutes: 3 } }),
    section("no exit bound set", { daemon: {} }),
    section("unused exit set, with maxCommitDaemons", {
      daemon: { maxCommitDaemons: 3, unusedExitMinutes: 1 },
    }),
    section("every section given in reverse order", {
      watcher: { legacy: false },
      node: "project",
      remote: { setup: null, allowed: true },
      requires: { commands: [] },
      shared: { lookAgain: { forSeconds: 600, everySeconds: 30 } },
      crap: { threshold: 30 },
      stop: { maxHolds: 2, blockOnKnownFailures: true },
      interrupt: { onRegression: true },
    }),
  ];
}
