import { describe, expect, it } from "vitest";
import { classifyShell } from "../../evals/lib/index.mjs";

/*
 * Spec 030 D7.2: `squeal exec ... -- <command>` and `squeal hold ... -- <command>` run the agent's
 * own command as written, so the grade counts the Squeal call and the test runs it wraps. The
 * Squeal call's flags are its own: the wrapped command's `--help` or `--wait` never sets them.
 */

/** The actions without their execution. */
const shapes = (text: string, exit = 0) =>
  classifyShell(text, { exit }).map(({ execution: _, ...a }) => a);

const squeal = (sub: string, bin = "squeal") => ({
  kind: "squeal",
  bin,
  sub,
  wait: false,
  all: false,
  slow: false,
});
const vitest = (scope: object, informational = false) => ({
  kind: "vitest",
  runner: "vitest",
  informational,
  scope,
});
const nodeRun = (scope: object) => ({
  kind: "node:test",
  runner: "node:test",
  informational: false,
  scope,
});

describe("classifyShell unwraps squeal exec and squeal hold (spec 030 D7.2)", () => {
  it("counts the wrapped Vitest run with its scope, after the Squeal call", () => {
    expect(shapes("squeal exec -- vitest run foo.test.ts")).toEqual([
      squeal("exec"),
      vitest({ full: false, paths: ["foo.test.ts"] }),
    ]);
    expect(shapes("squeal hold -- vitest run")).toEqual([squeal("hold"), vitest({ full: true })]);
  });

  it("reads past --max in either spelling, and a test-name filter of the wrapped run", () => {
    const wrapped = vitest({ full: true, names: ["pattern with spaces"] });
    expect(shapes('squeal exec --max 10m -- npx vitest run -t "pattern with spaces"')).toEqual([
      squeal("exec"),
      wrapped,
    ]);
    expect(shapes("squeal exec --max=10m -- npx vitest run -t 'pattern with spaces'")).toEqual([
      squeal("exec"),
      wrapped,
    ]);
  });

  it("expands a wrapped npm script to the runs it makes", () => {
    expect(shapes("squeal hold -- npm test")).toEqual([squeal("hold"), vitest({ full: true })]);
    expect(shapes("squeal exec -- npm run test:scripts")).toEqual([
      squeal("exec"),
      nodeRun({ full: false, paths: ["scripts/*.test.mjs"] }),
    ]);
  });

  it("counts a wrapped node:test run", () => {
    expect(shapes("squeal exec -- node --test foo.test.mjs")).toEqual([
      squeal("exec"),
      nodeRun({ full: false, paths: ["foo.test.mjs"] }),
    ]);
  });

  it("reads a command the CLI runs without --, as parseHeld does", () => {
    expect(shapes("squeal exec --max 5m npx vitest run a.test.ts")).toEqual([
      squeal("exec"),
      vitest({ full: false, paths: ["a.test.ts"] }),
    ]);
  });

  it("keeps the wrapped command's flags off the Squeal call", () => {
    expect(shapes("squeal exec -- vitest --help")).toEqual([
      squeal("exec"),
      vitest({ full: true }, true),
    ]);
    expect(shapes("squeal exec -- vitest run -h")).toEqual([
      squeal("exec"),
      vitest({ full: true }, true),
    ]);
    expect(shapes("squeal hold -- squeal status --wait 60000 --all --slow")).toEqual([
      squeal("hold"),
    ]);
  });

  it("still reads the Squeal call's own help", () => {
    expect(shapes("squeal exec --help")).toEqual([{ ...squeal("exec"), help: true }]);
    expect(shapes("squeal hold -h")).toEqual([{ ...squeal("hold"), help: true }]);
  });

  it("yields only the Squeal call for a wrapped command that runs no test", () => {
    expect(shapes("squeal exec -- npm run build")).toEqual([squeal("exec")]);
    expect(shapes("squeal hold -- pnpm run build")).toEqual([squeal("hold")]);
    expect(shapes("squeal exec --")).toEqual([squeal("exec")]);
    expect(shapes("squeal exec --bogus -- vitest run")).toEqual([squeal("exec")]);
  });

  it("unwraps however the CLI is spelled", () => {
    const run = vitest({ full: true });
    expect(shapes("/opt/squeal/bin/squeal exec -- vitest run")).toEqual([
      squeal("exec", "/opt/squeal/bin/squeal"),
      run,
    ]);
    expect(shapes("npx squeal hold -- vitest run")).toEqual([squeal("hold", "npx squeal"), run]);
    expect(shapes('node "/pin/plugins/codex/dist/cli/squeal.mjs" exec -- vitest run')).toEqual([
      squeal("exec", "/pin/plugins/codex/dist/cli/squeal.mjs"),
      run,
    ]);
  });

  it("reads a wrapped shell, timeout and assignment as a raw command's", () => {
    expect(shapes("squeal exec -- timeout 60 env CI=1 npx vitest run a.test.ts")).toEqual([
      squeal("exec"),
      vitest({ full: false, paths: ["a.test.ts"] }),
    ]);
    expect(shapes("squeal exec -- bash -lc 'npx vitest run a.test.ts && npm run build'")).toEqual([
      squeal("exec"),
      vitest({ full: false, paths: ["a.test.ts"] }),
    ]);
  });

  it("stops unwrapping nested wrappers past its depth", () => {
    const nested = (n: number) => `${"squeal exec -- ".repeat(n)}vitest run`;
    expect(shapes(nested(3))).toEqual([squeal("exec"), vitest({ full: true })]);
    expect(shapes(nested(4))).toEqual([squeal("exec")]);
  });

  it("gives the wrapped run the call's execution, and output can establish it", () => {
    const executed = classifyShell("squeal exec -- vitest run", { exit: 0 });
    expect(executed.map((a) => a.execution)).toEqual(["executed", "executed"]);
    const refused = classifyShell("squeal exec -- vitest run", { refused: true });
    expect(refused.map((a) => a.execution)).toEqual(["refused", "refused"]);
    const behind = "false || squeal exec -- vitest run";
    expect(classifyShell(behind, { exit: null }).map((a) => a.execution)).toEqual([
      "indeterminate",
      "indeterminate",
    ]);
    const output = " Test Files  1 passed (1)\n";
    expect(classifyShell(behind, { exit: null, output }).map((a) => a.execution)).toEqual([
      "indeterminate",
      "executed",
    ]);
  });

  it("preserves inner reachability and conditional uncertainty in wrapped shells (review 0.1.778 B1)", () => {
    const unreachable = "squeal exec -- bash -lc 'exit 0; vitest run'";
    expect(classifyShell(unreachable, { exit: 0 }).map((a) => [a.kind, a.execution])).toEqual([
      ["squeal", "executed"],
    ]);
    // Output cannot establish an unreachable inner command.
    expect(
      classifyShell(unreachable, { exit: 0, output: " Test Files  1 passed (1)\n" }).map((a) => [
        a.kind,
        a.execution,
      ]),
    ).toEqual([["squeal", "executed"]]);

    const conditional = "squeal exec -- bash -lc 'npm run build && vitest run'";
    expect(classifyShell(conditional, { exit: 1 }).map((a) => [a.kind, a.execution])).toEqual([
      ["squeal", "executed"],
      ["vitest", "indeterminate"],
    ]);
    expect(classifyShell(conditional, { exit: 0 }).map((a) => [a.kind, a.execution])).toEqual([
      ["squeal", "executed"],
      ["vitest", "executed"],
    ]);
    expect(
      classifyShell(conditional, { exit: 1, output: " Test Files  1 passed (1)\n" }).map((a) => [
        a.kind,
        a.execution,
      ]),
    ).toEqual([
      ["squeal", "executed"],
      ["vitest", "executed"],
    ]);
    expect(classifyShell(conditional, { refused: true }).map((a) => [a.kind, a.execution])).toEqual(
      [
        ["squeal", "refused"],
        ["vitest", "refused"],
      ],
    );
  });
});
