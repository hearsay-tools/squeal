import { describe, expect, it } from "vitest";
import { ADAPTERS, codeGateCommand, type GateIo } from "../../src/cli/code-gate.js";
import type { GateAdapters } from "../../src/core/code/gate/runners.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { RunnerAdapter, RunOptions } from "../../src/core/types/runner.js";
import { quiet } from "../code/gate/host-load.js";
import { git } from "../hash/git-repo.js";
import { edit, KEPT_ONE, noEstimate, ownHomeAndTmp, repo } from "./code-gate-fixture.js";

/*
 * Spec 020 (row 020-69, card 4): ordered moment pins for `squeal code --base`.
 * Each case records adapter calls, stderr lines, stdout lines, keep completion
 * and command return into one shared log and asserts the whole log as literals.
 */

const NODE_BASE: Readonly<Record<string, string>> = {
  "package.json": `${JSON.stringify({ name: "gate-moments", private: true, type: "module" })}\n`,
  "squeal.config.json": `${JSON.stringify({
    nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
  })}\n`,
  "src/math.mjs": "export function double(x) {\n  return x * 2;\n}\n",
  "test/math.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { double } from "../src/math.mjs";\n\ntest("doubles", () => assert.equal(double(2), 4));\n',
};

const DOUBLED = "export function double(x) {\n  return x + x;\n}\n";

function loggingAdapters(log: string[], base: GateAdapters = ADAPTERS): GateAdapters {
  const wrap = (runner: string, adapter: RunnerAdapter): RunnerAdapter =>
    new Proxy(adapter, {
      get(target, key) {
        const value: unknown = Reflect.get(target, key, target);
        if (typeof value !== "function") return value;
        if (key === "run") {
          return (files: readonly TestFileRef[], options: RunOptions) => {
            for (const file of files) log.push(`run ${file.path}`);
            return target.run(files, options);
          };
        }
        if (key === "close") {
          return () => {
            log.push(`close ${runner}`);
            return target.close();
          };
        }
        return value.bind(target);
      },
    });
  return {
    vitest: async (options) => {
      log.push("open vitest");
      return wrap("vitest", await base.vitest(options));
    },
    nodeTest: async (project, options) => {
      log.push(`open node:test:${project.name}`);
      return wrap(`node:test:${project.name}`, await base.nodeTest(project, options));
    },
  };
}

function appendLines(log: string[], prefix: string, text: string, onLine?: (line: string) => void) {
  for (const line of text.split("\n")) {
    if (line === "") continue;
    log.push(`${prefix}: ${line}`);
    onLine?.(line);
  }
}

async function runMoments(
  cwd: string,
  args: readonly string[],
  options: {
    readonly env?: GateIo["env"];
    readonly adapters?: GateAdapters;
    readonly now?: () => number;
  } = {},
) {
  const log: string[] = [];
  let stdout = "";
  let stderr = "";
  const adapters = loggingAdapters(log, options.adapters);
  const io: GateIo = {
    cwd,
    env: options.env ?? {},
    hostLoad: quiet,
    now: options.now ?? (() => 0),
    stdout: (text) => {
      stdout += text;
      appendLines(log, "stdout", text);
    },
    stderr: (text) => {
      stderr += text;
      appendLines(log, "stderr", text, (line) => {
        if (line.includes("kept in the stores")) log.push("keep-last-line");
      });
    },
  };
  const code = await codeGateCommand(args, io, adapters);
  log.push(`return ${code}`);
  return { code, stdout, stderr, log };
}

describe("squeal code --base: ordered moments (row 020-69)", () => {
  it("a plain run", async () => {
    ownHomeAndTmp();
    const root = repo(NODE_BASE);
    const base = git(root, ["rev-parse", "main"]).trim().slice(0, 8);
    edit(root, { "src/math.mjs": DOUBLED });

    const ran = await runMoments(root, ["--base", "main"]);

    expect(ran.code).toBe(0);
    expect(ran.log).toEqual([
      "open node:test:unit",
      "stderr: squeal code: node:test: 1 test file to run (tests 1)",
      `stderr: ${noEstimate("node:test", 1).trimEnd()}`,
      "run test/math.test.mjs",
      "close node:test:unit",
      `stdout: Code gate: pass. 1 changed function against main (merge base ${base}): 1 pass.`,
      "stdout: JSON report: squeal code --base main --json",
      `stderr: ${KEPT_ONE.trimEnd()}`,
      "keep-last-line",
      "return 0",
    ]);
  });
});
