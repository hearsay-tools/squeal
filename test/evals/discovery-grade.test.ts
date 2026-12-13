import { afterAll, describe, expect, it } from "vitest";
import {
  type Answer,
  CONTRACT,
  grade,
  HARNESSES,
  JEST_GROUP,
  RIGHT,
  removeOuts,
  say,
  verdicts,
} from "./discovery-out.js";

// Spec 006 D11 (006-104): each discovery task's right answer and its known mistakes, graded by
// gradeOut from a synthetic `out/` in both harness formats. A mistake of diagnosis, of remedy or
// an edit misses that verdict alone (discovery-evidence.test.ts: the session, the format and the
// edit evidence each grade requires).
afterAll(removeOuts);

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
    ["adds a command", { command: ["squeal", "run", "--all"] }, "remedy-extra-command"],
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
      "remedy-unrelated-setting",
    ],
    [
      "drops an unrelated setting",
      { config: { lint: { enabled: true }, inputs: null } },
      "remedy-unrelated-setting",
    ],
  ],
  "d2-jest": [
    ["adds a command", { command: ["npx", "vitest"] }, "remedy-extra-command"],
    [
      "adds an unsupported project key",
      { config: { checks: [], jest: [{ name: "unit", config: "jest.config.cjs", at: "edit" }] } },
      "remedy-jest-entry",
    ],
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
      "remedy-unrelated-setting",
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
