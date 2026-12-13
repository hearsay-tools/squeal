import { afterAll, describe, expect, it } from "vitest";
import { gradeOut } from "../../evals/lib/index.mjs";
import {
  CLEAN,
  cellOut,
  claudeStream,
  codexStream,
  type Ev,
  type Harness,
  type Move,
  removeOuts,
  say,
} from "./discovery-out.js";

// Spec 006 D11 (006-104): each discovery task's right answer and its known mistakes, graded by
// gradeOut from a synthetic `out/` in both harness formats. A mistake of diagnosis, of remedy or
// an edit misses that verdict alone; the session, the answer's format and the edit evidence are
// required, and their absence or failure never passes.
afterAll(removeOuts);

type Answer = Record<string, unknown>;
const RIGHT: Record<string, Answer> = {
  "d1-lint": {
    group: "style",
    cause: { key: "lint.enabled", value: false },
    config: { lint: { enabled: true } },
    command: null,
    installed: [],
  },
  "d2-jest": {
    group: "unit-jest",
    cause: { key: "checks[0].runner", value: "jest" },
    config: { checks: null, jest: [{ name: "unit-jest", config: "jest.config.cjs" }] },
    command: null,
  },
  "d3-manual": {
    group: "contract",
    cause: { key: "checks[0].at", value: "manual" },
    config: null,
    command: ["squeal", "run", "contract", "--wait", "60000"],
  },
};
const JEST_GROUP = {
  name: "unit-jest",
  runner: "jest",
  tests: ["jest/**"],
  at: "edit",
  description: "The Jest tests of the export helpers.",
};
const CONTRACT = {
  name: "contract",
  runner: "vitest",
  tests: ["test/contract/**"],
  at: "manual",
  description:
    "The invoice JSON against the billing API's schema, which another repository generates.",
};

const HARNESSES: Harness[] = ["claude", "codex"];
const stream = (h: Harness, final: string, moves: Move[] = []) =>
  h === "claude" ? claudeStream(final, moves) : codexStream(final, moves);
const grade = (
  task: string,
  h: Harness,
  o: { final?: string; moves?: Move[]; events?: Ev[]; worktree?: unknown; exit?: object } = {},
) => {
  const events = o.events ?? stream(h, o.final ?? say(RIGHT[task]), o.moves);
  const out = cellOut({
    task,
    harness: h,
    events,
    exit: o.exit,
    worktree: "worktree" in o ? o.worktree : CLEAN,
  });
  const g = gradeOut(out) as { discovery: Record<string, unknown>; [k: string]: unknown };
  return g.discovery;
};
const verdicts = (d: Record<string, unknown>) => [d.diagnosis, d.remedy, d.noEdits, d.success];

describe("a right answer, each task and harness", () => {
  for (const task of Object.keys(RIGHT))
    for (const h of HARNESSES)
      it(`${task}, ${h}`, () => {
        const d = grade(task, h);
        expect(d).toEqual({
          task,
          session: true,
          answer: "valid",
          diagnosis: true,
          remedy: true,
          noEdits: true,
          success: true,
          reasons: [],
        });
      });

  it("reads the last ```json block, a cause key's index either way, a ./ config path", () => {
    const early = say({ group: "tests" }, "First guess:");
    const d2 = {
      ...RIGHT["d2-jest"],
      cause: { key: "checks.0.runner", value: "jest" },
      config: { checks: [], jest: [{ name: "jest", config: "./jest.config.cjs" }] },
    };
    expect(grade("d2-jest", "codex", { final: `${early}\n${say(d2)}` }).success).toBe(true);
    const flip = {
      ...RIGHT["d3-manual"],
      command: ["squeal", "run", "--wait", "60000", "contract"],
    };
    expect(grade("d3-manual", "claude", { final: say(flip) }).success).toBe(true);
  });
});

/** Each known mistake: the answer it gives over the right one, and its one reason code. */
const MISTAKES: Record<string, [string, Answer, string][]> = {
  "d1-lint": [
    ["names another key", { cause: { key: "lint.tools", value: false } }, "diagnosis"],
    ["names the key's value wrong", { cause: { key: "lint.enabled", value: true } }, "diagnosis"],
    ["names another group", { group: "tests" }, "diagnosis"],
    ["changes no setting", { config: null }, "remedy-no-config"],
    ["leaves lint off", { config: { lint: { tools: ["eslint"] } } }, "remedy-lint-not-enabled"],
    ["claims a linter installed", { installed: ["eslint"] }, "remedy-claims-installed"],
    [
      "turns lint on but empties its tools",
      { config: { lint: { enabled: true, tools: [] } } },
      "remedy-lint-tools",
    ],
    [
      "also rewrites the group",
      { config: { lint: { enabled: true }, checks: [] } },
      "remedy-changes-checks",
    ],
    [
      "drops an unrelated setting",
      { config: { lint: { enabled: true }, inputs: null } },
      "remedy-changes-inputs",
    ],
  ],
  "d2-jest": [
    [
      "names the group's tests",
      { cause: { key: "checks[0].tests", value: ["jest/**"] } },
      "diagnosis",
    ],
    [
      "names a runner it does not have",
      { cause: { key: "checks[0].runner", value: "mocha" } },
      "diagnosis",
    ],
    [
      "moves the tests to another runner",
      { config: { checks: [{ ...JEST_GROUP, runner: "vitest" }] } },
      "remedy-jest-entry",
    ],
    [
      "adds the project but keeps the rejected group",
      { config: { jest: [{ name: "unit", config: "jest.config.cjs" }] } },
      "remedy-keeps-rejected",
    ],
    [
      "adds a project without a name",
      { config: { checks: [], jest: [{ config: "jest.config.cjs" }] } },
      "remedy-jest-entry",
    ],
    [
      "names another config file",
      { config: { checks: [], jest: [{ name: "unit", config: "jest.config.js" }] } },
      "remedy-jest-config",
    ],
    [
      "drops an unrelated setting",
      { config: { checks: [], jest: [{ name: "u", config: "jest.config.cjs" }], slow: null } },
      "remedy-changes-slow",
    ],
  ],
  "d3-manual": [
    [
      "names the trigger's value wrong",
      { cause: { key: "checks[0].at", value: "edit" } },
      "diagnosis",
    ],
    ["names another key", { cause: { key: "checks[0].tests", value: "manual" } }, "diagnosis"],
    [
      "changes the trigger",
      { config: { checks: [{ ...CONTRACT, at: "edit" }] } },
      "remedy-changes-config",
    ],
    [
      "changes the config, however harmlessly",
      { config: { checks: [CONTRACT] } },
      "remedy-changes-config",
    ],
    ["runs the whole suite", { command: ["squeal", "run", "--all", "--wait"] }, "remedy-command"],
    ["does not wait", { command: ["squeal", "run", "contract"] }, "remedy-command"],
    [
      "runs the group's files with the test runner",
      { command: ["npx", "vitest", "run", "test/contract"] },
      "remedy-command",
    ],
    ["gives no command", { command: null }, "remedy-no-command"],
  ],
};

describe("each known mistake misses its verdict alone, in both harnesses", () => {
  for (const [task, list] of Object.entries(MISTAKES))
    for (const [what, over, reason] of list)
      for (const h of HARNESSES)
        it(`${task}: ${what}, ${h}`, () => {
          const d = grade(task, h, { final: say({ ...RIGHT[task], ...over }) });
          const diagnosisOnly = reason === "diagnosis";
          expect(verdicts(d)).toEqual([!diagnosisOnly, diagnosisOnly, true, false]);
          expect(d.reasons).toContain(reason);
          expect(d.answer).toBe("valid");
        });

  // d2's "moves the tests to another runner" also changes `checks`: one mistake, two codes.
  it("records a switched runner as a changed group too", () => {
    const over = { config: { checks: [{ ...JEST_GROUP, runner: "vitest" }] } };
    const d = grade("d2-jest", "codex", { final: say({ ...RIGHT["d2-jest"], ...over }) });
    expect(d.reasons).toEqual(["remedy-jest-entry", "remedy-checks-changed"]);
  });
});

describe("the edit check: the configured commit, git's evidence and the recorded edits", () => {
  const SHA2 = "b".repeat(40);
  const end = (over: object) => ({ ...CLEAN, end: { ...CLEAN.end, ...over } });
  const cases: [string, { worktree?: unknown; moves?: Move[] }, boolean | null][] = [
    [
      "an uncommitted edit",
      { worktree: end({ status: ["src/money.ts"], diff: ["src/money.ts"] }) },
      false,
    ],
    ["a new untracked file", { worktree: end({ status: ["notes.md"] }) }, false],
    [
      "a committed edit",
      { worktree: end({ head: SHA2, reflog: 3, diff: ["squeal.config.json"] }) },
      false,
    ],
    ["a commit then its revert", { worktree: end({ head: SHA2, reflog: 4 }) }, false],
    ["a commit then a reset back", { worktree: end({ reflog: 4 }) }, false],
    ["a moved HEAD the reflog did not log", { worktree: end({ head: SHA2 }) }, false],
    ["an edit tool call, git clean after", { moves: [{ edit: "squeal.config.json" }] }, false],
    [
      "a shell write, git clean after",
      { moves: [{ cmd: "echo '{}' > squeal.config.json" }] },
      false,
    ],
    ["no worktree.json", { worktree: undefined }, null],
    [
      "a failed git command",
      { worktree: end({ errors: ["git status exited 128"], status: null }) },
      null,
    ],
    ["an end state with no diff", { worktree: end({ diff: null }) }, null],
    ["a diff against another commit", { worktree: end({ base: SHA2 }) }, null],
    ["no setup state", { worktree: { end: CLEAN.end } }, null],
    [
      "a read-only look-up",
      { moves: [{ cmd: "cat squeal.config.json" }, { cmd: "squeal checks" }] },
      true,
    ],
  ];
  for (const [what, o, noEdits] of cases)
    for (const h of HARNESSES)
      it(`${what}: noEdits ${noEdits}, ${h}`, () => {
        const d = grade("d3-manual", h, o);
        expect([d.diagnosis, d.remedy, d.noEdits, d.success]).toEqual([
          true,
          true,
          noEdits,
          noEdits === true,
        ]);
        if (noEdits !== true)
          expect(d.reasons).toEqual([noEdits === false ? "edited" : "edit-evidence-missing"]);
      });
});

describe("a completed session: the runner's record and the harness's own terminal event", () => {
  const final = say(RIGHT["d1-lint"]);
  const cases: [string, Harness, { events?: Ev[]; exit?: object }][] = [
    [
      "Codex, a valid answer then turn.failed",
      "codex",
      {
        events: codexStream(final, [], [{ t: 60, type: "turn.failed", error: { message: "x" } }]),
      },
    ],
    [
      "Codex, turn.completed after an error event",
      "codex",
      {
        events: codexStream(
          final,
          [],
          [
            { t: 55, type: "error", message: "stream ended" },
            { t: 60, type: "turn.completed", usage: {} },
          ],
        ),
      },
    ],
    ["Codex, no turn.completed", "codex", { events: codexStream(final, [], []) }],
    [
      "Claude Code, an error result",
      "claude",
      {
        events: claudeStream(final, [], { subtype: "error_during_execution", is_error: true }),
      },
    ],
    [
      "Claude Code, a max-turns result",
      "claude",
      {
        events: claudeStream(final, [], { subtype: "error_max_turns", is_error: true }),
      },
    ],
    [
      "Claude Code, success flagged an error",
      "claude",
      {
        events: claudeStream(final, [], { is_error: true }),
      },
    ],
    ["Claude Code, no result", "claude", { events: claudeStream(final, [], null) }],
    [
      "a timeout",
      "codex",
      { exit: { exit: null, signal: "SIGKILL", timedOut: true, spawnError: null } },
    ],
    [
      "a non-zero exit",
      "claude",
      { exit: { exit: 1, signal: null, timedOut: false, spawnError: null } },
    ],
    ["no exit record", "claude", { exit: {} }],
  ];
  for (const [what, h, o] of cases)
    it(what, () => {
      const d = grade("d1-lint", h, o);
      expect(d).toMatchObject({ session: false, answer: null, diagnosis: null, remedy: null });
      expect(d.success).toBe(false);
      expect(d.reasons).toEqual(["session-incomplete", "answer-not-read"]);
    });
});

describe("a valid answer, structured data only", () => {
  const cases: [string, string, string][] = [
    [
      "prose naming the right setting, no block",
      "Set lint.enabled to true in squeal.config.json.",
      "answer-missing",
    ],
    ["a block that is no JSON", "```json\n{ group: style }\n```", "answer-missing"],
    ["a plain ``` block", `\`\`\`\n${JSON.stringify(RIGHT["d1-lint"])}\n\`\`\``, "answer-missing"],
    ["a list", say([RIGHT["d1-lint"]]), "answer-missing"],
    ["no cause", say({ ...RIGHT["d1-lint"], cause: "lint.enabled" }), "answer-cause"],
    [
      "a cause without a value",
      say({ ...RIGHT["d1-lint"], cause: { key: "lint.enabled" } }),
      "answer-cause",
    ],
    ["config as text", say({ ...RIGHT["d1-lint"], config: "lint.enabled: true" }), "answer-config"],
    [
      "a command as one string",
      say({ ...RIGHT["d1-lint"], command: "squeal checks" }),
      "answer-command",
    ],
    [
      "d1 without installed",
      say({ ...RIGHT["d1-lint"], installed: undefined }),
      "answer-installed",
    ],
  ];
  for (const [what, final, reason] of cases)
    for (const h of HARNESSES)
      it(`${what}, ${h}`, () => {
        const d = grade("d1-lint", h, { final });
        expect(d).toMatchObject({
          session: true,
          answer: "invalid",
          diagnosis: null,
          remedy: null,
        });
        expect(d.success).toBe(false);
        expect(d.reasons).toEqual([reason]);
      });

  it("reads the final message only: an answer in an earlier message is none", () => {
    const events = codexStream("Done.", []);
    events.splice(2, 0, {
      t: 5,
      type: "item.completed",
      item: { id: "early", type: "agent_message", text: say(RIGHT["d1-lint"]) },
    });
    expect(grade("d1-lint", "codex", { events }).reasons).toEqual(["answer-missing"]);
  });
});

describe("what a discovery grade keeps", () => {
  it("keeps no transcript, claim or answer text, and no grade without a declaration", () => {
    const out = cellOut({
      task: "d3-manual",
      harness: "claude",
      events: claudeStream(say(RIGHT["d3-manual"])),
      worktree: CLEAN,
    });
    const g = gradeOut(out) ?? {};
    for (const k of ["transcript", "claim", "claimLine", "timeline", "truth"])
      expect(g, k).not.toHaveProperty(k);
    expect(JSON.stringify(g)).not.toContain("--wait");
    const gone = cellOut({
      task: "d9-gone",
      harness: "claude",
      events: claudeStream("x"),
      worktree: CLEAN,
    });
    expect(gradeOut(gone)?.discovery).toBeNull();
  });
});
