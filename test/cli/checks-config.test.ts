import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { type CliIo, main } from "../../src/cli/main.js";
import { CHECK_RUNNERS } from "../../src/core/daemon/check-groups.js";
import { JEST_RUNNER_HINT } from "../../src/core/daemon/policy-checks.js";
import { fakeRepo } from "../status/helpers.js";

/*
 * Row 005-164 (spec 019 D6): `squeal checks` names each `checks` entry
 * squeal.config.json gave and Squeal left out, and why, with the recovery,
 * beside the checks it accepted; it never says the key is absent when the
 * key is empty or every entry was rejected, and never prints the file.
 */

/** A repository whose squeal.config.json is `text`; `null`, none. */
function repo(text: string | null): string {
  const r = fakeRepo();
  if (text !== null) writeFileSync(join(r.main, "squeal.config.json"), text);
  return r.main;
}

function run(cwd: string) {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    cwd,
    env: {},
    stdout: (text) => {
      stdout += text;
    },
    stderr: (text) => {
      stderr += text;
    },
  };
  const code = main(["checks"], io);
  return { code, stdout, stderr };
}

const UNIT = { name: "unit", runner: "vitest", tests: ["test/unit/**"], at: "edit" };
const ON_DEMAND = { name: "e2e", runner: "vitest", tests: ["test/e2e/**"], at: "on-demand" };
const AT_PROBLEM =
  '"checks[1].at" must be one of "edit", "pause", "stop", "commit", "manual"; group "e2e" is left out';

const DEFAULT_TESTS = [
  "tests",
  "  Selects: the test files no other check selects",
  "  Runs: after each edit",
  "  Run it now: `squeal run tests --wait 60000`",
];
const NOT_COVERED =
  "Squeal does not cover typecheck, build or any other test suite: run those yourself.";
const RECOVERY =
  "Fix each in squeal.config.json; `squeal setup --check` shows what is still rejected.";

describe("squeal checks names rejected checks (row 005-164)", () => {
  it("with no file, lists the defaults and claims no key is absent", () => {
    const { code, stdout } = run(repo(null));
    expect(code).toBe(0);
    expect(stdout).toBe(
      [
        "squeal.config.json declares no checks; these are the default checks.",
        "",
        ...DEFAULT_TESTS,
        "",
        NOT_COVERED,
        "",
      ].join("\n"),
    );
  });

  it("with an empty checks key, says the same, not that the key is missing", () => {
    const { code, stdout } = run(repo(JSON.stringify({ checks: [] })));
    expect(code).toBe(0);
    expect(stdout.split("\n")[0]).toBe(
      "squeal.config.json declares no checks; these are the default checks.",
    );
    expect(stdout).not.toContain("no checks key");
    expect(stdout).not.toContain("Rejected");
  });

  it("with only a rejected check, names it, why and the recovery, then the defaults", () => {
    const only = { ...ON_DEMAND };
    const { code, stdout, stderr } = run(repo(JSON.stringify({ checks: [only] })));
    expect(code).toBe(0);
    expect(stderr).toBe("");
    expect(stdout).toBe(
      [
        "Squeal accepted no check in squeal.config.json, so these are the default checks.",
        "",
        "Rejected in squeal.config.json, so Squeal does not run them:",
        `  ${AT_PROBLEM.replace("checks[1]", "checks[0]")}`,
        RECOVERY,
        "",
        ...DEFAULT_TESTS,
        "",
        NOT_COVERED,
        "",
      ].join("\n"),
    );
  });

  it("amid accepted checks, lists them and names each rejected sibling and why", () => {
    const python = { name: "py", runner: "pytest", project: "nope", at: "stop" };
    const config = { checks: [UNIT, ON_DEMAND, python] };
    const { code, stdout } = run(repo(JSON.stringify(config)));
    expect(code).toBe(0);
    expect(stdout).toBe(
      [
        "The checks Squeal runs in this repository (squeal.config.json):",
        "",
        "Rejected in squeal.config.json, so Squeal does not run them:",
        `  ${AT_PROBLEM}`,
        '  "checks" group "py": "project" names no pytest project "nope"; it is left out',
        RECOVERY,
        "",
        "unit",
        "  Selects: Vitest test files matching test/unit/**",
        "  Runs: after each edit",
        "  Run it now: `squeal run unit --wait 60000`",
        "",
        ...DEFAULT_TESTS,
        "",
        NOT_COVERED,
        "",
      ].join("\n"),
    );
  });

  it("points a rejected jest runner to the top-level jest list, without its value (row 005-174)", () => {
    const jest = { name: "unit-jest", runner: "jest", tests: ["jest/**"], at: "edit" };
    const mocha = { name: "unit-mocha", runner: "mocha", tests: ["mocha/**"], at: "edit" };
    const { code, stdout } = run(repo(JSON.stringify({ checks: [UNIT, jest, mocha] })));
    expect(code).toBe(0);
    const rejected = stdout.split("\n").filter((line) => line.startsWith('  "checks['));
    const oneOf = `must be one of ${CHECK_RUNNERS.map((r) => `"${r}"`).join(", ")}`;
    expect(rejected).toEqual([
      `  "checks[1].runner" ${oneOf}; ${JEST_RUNNER_HINT}; group "unit-jest" is left out`,
      `  "checks[2].runner" ${oneOf}; group "unit-mocha" is left out`,
    ]);
    expect(stdout).toContain("\nunit\n  Selects: Vitest test files matching test/unit/**\n");
    expect(stdout).not.toContain("got");
  });

  it("names a checks key of the wrong type without printing its value, however short", () => {
    const { code, stdout } = run(repo(JSON.stringify({ checks: { token: "xyz" } })));
    expect(code).toBe(0);
    expect(stdout).toContain(
      'Squeal accepted no check in squeal.config.json, so these are the default checks.\n\nRejected in squeal.config.json, so Squeal does not run them:\n  "checks" must be an array of check groups\n',
    );
    expect(stdout).not.toContain("token");
    expect(stdout).not.toContain("xyz");
  });

  it("prints no rejected value of an entry, object or scalar", () => {
    const wide = { name: "wide", runner: "vitest", at: "edit", tests: ["ok", { token: "xyz" }] };
    const { stdout } = run(repo(JSON.stringify({ checks: [UNIT, wide, [{ token: "abc" }]] })));
    expect(stdout).toContain(
      '  "checks[1].tests" must be a non-empty array of strings; group "wide" is left out\n  "checks[2]" must be an object\n',
    );
    expect(stdout).not.toMatch(/token|xyz|abc/);
  });

  it("names an unknown field of a group and the group it leaves out", () => {
    const { stdout } = run(repo(JSON.stringify({ checks: [{ ...UNIT, colour: "red" }] })));
    expect(stdout).toContain(
      'Rejected in squeal.config.json, so Squeal does not run them:\n  unknown key "checks[0].colour"; group "unit" is left out\n',
    );
    expect(stdout).not.toContain("red");
  });

  it("does not take another key's problem whose value reads checks for a checks one", () => {
    const config = { checks: [UNIT], runner: { timeoutMs: "checks" }, checksX: 1 };
    const { code, stdout } = run(repo(JSON.stringify(config)));
    expect(code).toBe(0);
    expect(stdout.split("\n")[0]).toBe(
      "The checks Squeal runs in this repository (squeal.config.json):",
    );
    expect(stdout).not.toContain("Rejected");
    expect(stdout).not.toContain("timeoutMs");
  });

  it("with a file that is not JSON, says it cannot use it, without the parser's quote of the file", () => {
    const { code, stdout } = run(repo('{"checks": [{"name": "private-token-xyz"'));
    expect(code).toBe(0);
    expect(stdout).toBe(
      [
        "Squeal cannot use squeal.config.json, so these are the default checks.",
        "",
        "squeal.config.json: not valid JSON",
        "Fix the file; `squeal setup --check` shows whether Squeal can use it.",
        "",
        ...DEFAULT_TESTS,
        "",
        NOT_COVERED,
        "",
      ].join("\n"),
    );
  });

  it("with a file that is not an object, says so", () => {
    const { stdout } = run(repo("[1]"));
    expect(stdout).toContain("squeal.config.json: must be a JSON object\n");
    expect(stdout).not.toContain("got");
  });

  it("leaves out problems of other keys, and writes nothing", () => {
    const root = repo(JSON.stringify({ checks: [UNIT], runner: { timeoutMs: "soon" } }));
    const before = readdirSync(root).sort();
    const { code, stdout } = run(root);
    expect(code).toBe(0);
    expect(stdout).not.toContain("Rejected");
    expect(stdout).not.toContain("timeoutMs");
    expect(readdirSync(root).sort()).toEqual(before);
    expect(readFileSync(join(root, "squeal.config.json"), "utf8")).toContain("soon");
  });
});
