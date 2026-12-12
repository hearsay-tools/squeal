import { spawnSync } from "node:child_process";
import { expect } from "vitest";
import type { Part } from "../../src/core/ci/parts.js";
import { OBSERVE_VARIABLE } from "../../src/runners/observe/runtime.js";
import { UNOBSERVED } from "../../src/runners/process/recorders.js";
import { project, record, reporterPair } from "../runners/node-test/ci-record-kit.js";
import { VITEST } from "./fixture.js";

/*
 * Row 018-107 (b), spec 018 D8: a project whose one test file,
 * `children.test.mjs`, runs each check `checks.mjs` exports (`CHECKS`, a
 * name to a function giving what it saw and what it should), run by Vitest
 * and by node:test, unrecorded and under `squeal ci record`. For
 * `record-hidden.test.ts` and `record-workers.test.ts`.
 */

export const SLOW = { timeout: 120_000 } as const;

const lines = (...text: string[]) => `${text.join("\n")}\n`;

export const RUNNERS = {
  vitest: {
    files: {
      "vitest.config.mjs": lines(
        'import { defineConfig } from "vitest/config";',
        'export default defineConfig({ test: { include: ["children.test.mjs"], testTimeout: 60_000 } });',
      ),
      "children.test.mjs": lines(
        'import { expect, it } from "vitest";',
        'import { CHECKS } from "./checks.mjs";',
        "for (const [name, check] of Object.entries(CHECKS)) {",
        "  it(name, async () => {",
        "    const [seen, want] = await check();",
        "    expect(seen).toEqual(want);",
        "  });",
        "}",
      ),
    },
    command: () => [process.execPath, VITEST, "run"],
  },
  "node:test": {
    files: {
      "squeal.config.json": '{"nodeTest":[{"name":"u","include":["children.test.mjs"]}]}\n',
      "children.test.mjs": lines(
        'import { deepStrictEqual } from "node:assert";',
        'import { test } from "node:test";',
        'import { CHECKS } from "./checks.mjs";',
        "for (const [name, check] of Object.entries(CHECKS)) {",
        "  test(name, async () => {",
        "    const [seen, want] = await check();",
        "    deepStrictEqual(seen, want);",
        "  });",
        "}",
      ),
    },
    command: () => [
      process.execPath,
      "--test",
      "--test-reporter=spec",
      "--test-reporter-destination=stderr",
      ...reporterPair(),
      "children.test.mjs",
    ],
  },
} as const;

export type Runner = keyof typeof RUNNERS;

/**
 * The env of a CI job: none of this run's own Node options, Squeal's or
 * Vitest's variables. `UNOBSERVED` keeps a daemon's recorder that runs this
 * test out of the command's processes, which it would otherwise enter.
 */
function jobEnv(): NodeJS.ProcessEnv {
  const kept = Object.entries(process.env).filter(
    ([name]) =>
      name !== "NODE_OPTIONS" &&
      name !== "NODE_TEST_CONTEXT" &&
      !name.startsWith("SQUEAL_") &&
      !name.startsWith("VITEST"),
  );
  return { ...Object.fromEntries(kept), [OBSERVE_VARIABLE]: UNOBSERVED };
}

/**
 * `runner`'s test of a project of `files` with `checks.mjs`, passing
 * unrecorded and recorded; the recorded part of its test file.
 */
export async function passesRecorded(
  runner: Runner,
  files: Record<string, string>,
): Promise<Part | undefined> {
  return (await recordedPassing(runner, files)).part;
}

/** `passesRecorded`'s part, and what `ci record` said. */
export async function recordedPassing(
  runner: Runner,
  files: Record<string, string>,
): Promise<{ part: Part | undefined; stderr: string }> {
  const env = jobEnv();
  const root = project({ ...files, ...RUNNERS[runner].files }, "all");
  const [program, ...args] = RUNNERS[runner].command();
  const plain = spawnSync(program as string, args, { cwd: root, env, encoding: "utf8" });
  expect(plain.status, `${plain.stdout}${plain.stderr}`).toBe(0);

  const recorded = await record(root, RUNNERS[runner].command(), { ...env, CI: "true" });
  expect(recorded.code, recorded.stderr).toBe(0);
  const part = recorded.parts.find((p) => p.testFiles.length > 0);
  expect(part?.testFiles.map((f) => [f.path, f.outcome])).toEqual([["children.test.mjs", "pass"]]);
  return { part, stderr: recorded.stderr };
}

/** Everything the part says it observed for its one test file. */
export const observedOf = (part: Part | undefined) =>
  JSON.stringify(part?.testFiles[0]?.observed ?? {});
