import { randomUUID } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import {
  type FilesEvent,
  type GateRunners,
  gateFilesAt,
} from "../../../src/core/code/gate/session.js";
import type { AbsolutePath, RelativePath } from "../../../src/core/types/common.js";
import type { RunnerAdapter } from "../../../src/core/types/runner.js";
import { createNodeTestAdapter } from "../../../src/runners/node-test/adapter.js";
import { git, initRepo } from "../../hash/git-repo.js";
import { quiet } from "./host-load.js";

/*
 * Spec 020 (row 020-72, card 4): pins the files-only gate session entry
 * point (`gateFilesAt`): event kinds and order with `store` on and off,
 * `process.env` held at every adapter call and restored after, environment
 * rejections keeping the `runGateFiles:` prefix, and the closed `FilesEvent`
 * union excluding base-only kinds like `selected`.
 */

const SCRATCH = resolve(import.meta.dirname, "../../fixtures/code/gate/.tmp");
const ENV_KEY = "GATE_SESSION_FILES_VAR";
const MATH_FILE = "test/math.test.mjs" as RelativePath;

/** These cases run a real node:test runner; the default 5 s is too short on a loaded host (review 0.1.694 B1). */
const SLOW = { timeout: 120_000 };

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

function ownEnv(): void {
  const saved = {
    HOME: process.env.HOME,
    TMPDIR: process.env.TMPDIR,
    [ENV_KEY]: process.env[ENV_KEY],
  };
  const home = mkdtempSync(join(tmpdir(), "squeal-session-files-home-"));
  const temp = mkdtempSync(join(tmpdir(), "squeal-session-files-tmp-"));
  process.env.HOME = home;
  process.env.TMPDIR = temp;
  cleanups.push(() => {
    for (const [key, value] of Object.entries(saved)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
    rmSync(home, { recursive: true, force: true });
    rmSync(temp, { recursive: true, force: true });
  });
}

function scratchRepo(files: Readonly<Record<string, string>>): AbsolutePath {
  mkdirSync(SCRATCH, { recursive: true });
  const root = join(SCRATCH, `session-files-${randomUUID()}`);
  cleanups.push(() => rmSync(root, { recursive: true, force: true }));
  initRepo(root, files);
  return root as AbsolutePath;
}

const NODE_BASE: Readonly<Record<string, string>> = {
  "package.json": `${JSON.stringify({ name: "session-files-fixture", private: true, type: "module" })}\n`,
  "src/math.mjs": "export function double(x) {\n  return x * 2;\n}\n",
  "squeal.config.json": `${JSON.stringify({
    env: { allowlist: [ENV_KEY] },
    nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
  })}\n`,
  "test/math.test.mjs": [
    'import test from "node:test";',
    'import assert from "node:assert/strict";',
    'import { double } from "../src/math.mjs";',
    "",
    'test("doubles under env", () => {',
    `  assert.equal(process.env.${ENV_KEY}, "override");`,
    "  assert.equal(double(2), 4);",
    "});",
    "",
  ].join("\n"),
};

const POLICY_AND_PREPARE_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": `${JSON.stringify({
    env: { allowlist: [ENV_KEY] },
    complexity: { threshold: -1 },
    nodeTest: [
      {
        name: "unit",
        include: ["test/*.test.mjs"],
        prepare: { command: [process.execPath, "-e", "console.log('session-prepared')"] },
      },
    ],
  })}\n`,
};

const envTag = () => `env=${process.env[ENV_KEY] ?? "<unset>"}`;

function runnersWithLog(log: string[]): GateRunners {
  const wrap = (adapter: RunnerAdapter, name: string): RunnerAdapter =>
    new Proxy(adapter, {
      get(target, key) {
        const value: unknown = Reflect.get(target, key, target);
        if (typeof value !== "function") return value;
        if (key === "testFiles") {
          return async () => {
            log.push(`adapter:testFiles ${name} ${envTag()}`);
            return await target.testFiles();
          };
        }
        if (key === "run") {
          return async (...args: Parameters<RunnerAdapter["run"]>) => {
            log.push(`adapter:run ${args[0].map((f) => f.path).join(",")} ${envTag()}`);
            return await target.run(...args);
          };
        }
        if (key === "close") {
          return async () => {
            log.push(`adapter:close ${name} ${envTag()}`);
            return await target.close();
          };
        }
        return value.bind(target);
      },
    });
  return {
    gate: {
      vitest: () =>
        Promise.reject(new Error("vitest adapter should not open in node:test fixture")),
      nodeTest: async (project, options) => {
        log.push(`adapter:open ${project.name} ${envTag()}`);
        return wrap(await createNodeTestAdapter(project, options), project.name);
      },
    },
    keying: {
      adapters: async () => {
        log.push(`keying ${envTag()}`);
        return [];
      },
      observedSuffix: "",
    },
  };
}

function summarize(event: FilesEvent): string {
  switch (event.kind) {
    case "policy-problem":
      return `event:policy-problem(${event.commit.slice(0, 7)}) ${event.text} ${envTag()}`;
    case "note":
      return `event:note ${event.text} ${envTag()}`;
    case "prepare-output":
      return `event:prepare-output ${event.text.trimEnd()} ${envTag()}`;
    case "run-ended": {
      const files = event.files.map(
        (f) => `${f.ref.project}:${f.ref.path}:${f.evidence.completed}`,
      );
      return `event:run-ended [${files.join(",")}] ${envTag()}`;
    }
    case "keep-decided": {
      const kept = event.so.kept.map((k) => `${k.ref.project}:${k.ref.path}`);
      const notKept = event.so.notKept.map((n) => `${n.project}:${n.path}`);
      return `event:keep-decided kept=[${kept.join(",")}] notKept=[${notKept.join(",")}] ${envTag()}`;
    }
  }
}

async function runSession(
  root: AbsolutePath,
  options: { readonly env: NodeJS.ProcessEnv; readonly store: boolean },
) {
  const log: string[] = [];
  const kinds: FilesEvent["kind"][] = [];
  const run = await gateFilesAt(
    {
      root,
      files: [MATH_FILE],
      budgetSeconds: 60,
      env: options.env,
      store: options.store,
      rerunFailures: false,
      runners: runnersWithLog(log),
      seams: () => ({ hostLoad: quiet }),
    },
    (event) => {
      kinds.push(event.kind);
      log.push(summarize(event));
    },
  );
  return { run, log, kinds };
}

describe("gateFilesAt: events, order, and environment hold (row 020-72)", () => {
  it(
    "store on (fresh run, then stores hit): emits ordered events, holds env at each adapter call, restores after",
    SLOW,
    async () => {
      ownEnv();
      const root = scratchRepo(NODE_BASE);
      process.env[ENV_KEY] = "outer";
      const env: NodeJS.ProcessEnv = { ...process.env, [ENV_KEY]: "override" };

      const fresh = await runSession(root, { env, store: true });
      expect(process.env[ENV_KEY]).toBe("outer");
      expect(fresh.run.kept?.map((k) => k.ref.path)).toEqual(["test/math.test.mjs"]);
      expect(fresh.run.notKept?.size).toBe(0);
      expect(fresh.kinds).toEqual([
        "keep-decided",
        "run-ended",
        "keep-decided",
        "keep-decided",
        "note",
      ]);
      expect(fresh.log).toEqual([
        "adapter:open unit env=override",
        "adapter:testFiles unit env=override",
        "adapter:testFiles unit env=override",
        "adapter:run test/math.test.mjs env=override",
        "event:keep-decided kept=[] notKept=[] env=override",
        "event:run-ended [unit:test/math.test.mjs:true] env=override",
        "adapter:close unit env=override",
        "event:keep-decided kept=[unit:test/math.test.mjs] notKept=[] env=override",
        "event:keep-decided kept=[unit:test/math.test.mjs] notKept=[] env=override",
        "event:note the 1 completed test file is kept in the stores (1 while the runs went on); the next run on the same bytes reads it from the stores env=override",
      ]);

      const hit = await runSession(root, { env, store: true });
      expect(process.env[ENV_KEY]).toBe("outer");
      expect(hit.run.evidence.testFiles[0]?.from).toBe("store");
      expect(hit.run.kept).toEqual([]);
      expect(hit.run.notKept?.size).toBe(0);
      expect(hit.kinds).toEqual(["note", "keep-decided"]);
      expect(hit.log).toEqual([
        "adapter:open unit env=override",
        "adapter:testFiles unit env=override",
        "adapter:testFiles unit env=override",
        "adapter:close unit env=override",
        "event:note 1 of 1 selected test files read from the stores env=override",
        "event:keep-decided kept=[] notKept=[] env=override",
      ]);
    },
  );

  it(
    "store off: skips stores and keep, omits kept/notKept, holds env at each adapter call, restores after",
    SLOW,
    async () => {
      ownEnv();
      const root = scratchRepo(NODE_BASE);
      process.env[ENV_KEY] = "outer";
      const env: NodeJS.ProcessEnv = { ...process.env, [ENV_KEY]: "override", UNKEYED_VAR: "1" };

      const { run, log, kinds } = await runSession(root, { env, store: false });
      expect(process.env[ENV_KEY]).toBe("outer");
      expect(process.env.UNKEYED_VAR).toBeUndefined();
      expect(run.kept).toBeUndefined();
      expect(run.notKept).toBeUndefined();
      expect(kinds).toEqual(["run-ended"]);
      expect(log).toEqual([
        "adapter:open unit env=override",
        "adapter:testFiles unit env=override",
        "adapter:run test/math.test.mjs env=override",
        "event:run-ended [unit:test/math.test.mjs:true] env=override",
        "adapter:close unit env=override",
      ]);
    },
  );

  it(
    "emits policy-problem before adapter open and prepare-output before adapter run",
    SLOW,
    async () => {
      ownEnv();
      const root = scratchRepo(POLICY_AND_PREPARE_BASE);
      const head = git(root, ["rev-parse", "HEAD"]).trim();
      process.env[ENV_KEY] = "outer";
      const env: NodeJS.ProcessEnv = { ...process.env, [ENV_KEY]: "override" };

      const { log, kinds } = await runSession(root, { env, store: false });
      expect(process.env[ENV_KEY]).toBe("outer");
      expect(kinds).toEqual(["policy-problem", "note", "note", "prepare-output", "run-ended"]);
      expect(log).toEqual([
        `event:policy-problem(${head.slice(0, 7)}) "complexity.threshold" must be a positive integer, got -1 env=override`,
        'event:note squeal.config.json: "complexity.threshold" must be a positive integer, got -1 env=override',
        "adapter:open unit env=override",
        "adapter:testFiles unit env=override",
        `event:note node:test entry "unit": prepare: ${process.execPath} -e console.log('session-prepared') env=override`,
        "event:prepare-output session-prepared env=override",
        "adapter:run test/math.test.mjs env=override",
        "event:run-ended [unit:test/math.test.mjs:true] env=override",
        "adapter:close unit env=override",
      ]);
    },
  );

  it("rejects with runGateFiles: prefix for unallowlisted env when store is on", async () => {
    ownEnv();
    const root = scratchRepo(NODE_BASE);
    const env: NodeJS.ProcessEnv = { ...process.env, OUTSIDE_KEY: "1" };
    await expect(runSession(root, { env, store: true })).rejects.toThrow(
      "runGateFiles: env sets OUTSIDE_KEY otherwise than this process, outside the key's env.allowlist; a run under it must not store (store: false)",
    );
  });

  it("excludes base-only event kinds from FilesEvent", () => {
    const inspect = (event: FilesEvent): string => {
      // @ts-expect-error files-only runs never emit `selected`
      if (event.kind === "selected") return "selected";
      return event.kind;
    };
    expect(inspect({ kind: "note", text: "ok" })).toBe("note");
  });
});
