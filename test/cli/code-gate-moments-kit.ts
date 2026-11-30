import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { vi } from "vitest";
import { codeGateCommand, type GateIo } from "../../src/cli/code-gate.js";
import { ADAPTERS } from "../../src/cli/code-gate-runners.js";
import type { GateAdapters } from "../../src/core/code/gate/runners.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { RunnerAdapter, RunOptions } from "../../src/core/types/runner.js";
import { quiet } from "../code/gate/host-load.js";

/*
 * Shared helpers for the ordered-moment pins (spec 020, row 020-69).
 */

export const NODE_BASE: Readonly<Record<string, string>> = {
  "package.json": `${JSON.stringify({ name: "gate-moments", private: true, type: "module" })}\n`,
  "squeal.config.json": `${JSON.stringify({
    nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
  })}\n`,
  "src/math.mjs": "export function double(x) {\n  return x * 2;\n}\n",
  "test/math.test.mjs":
    'import test from "node:test";\nimport assert from "node:assert/strict";\nimport { double } from "../src/math.mjs";\n\ntest("doubles", () => assert.equal(double(2), 4));\n',
};

export const DOUBLED = "export function double(x) {\n  return x + x;\n}\n";

export interface LoggingOptions {
  readonly base?: GateAdapters;
  readonly tag?: () => string;
}

export function loggingAdapters(log: string[], options: LoggingOptions = {}): GateAdapters {
  const base = options.base ?? ADAPTERS;
  const suffix = () => {
    const t = options.tag?.();
    return t === undefined ? "" : ` ${t}`;
  };
  const wrap = (runner: string, adapter: RunnerAdapter): RunnerAdapter =>
    new Proxy(adapter, {
      get(target, key) {
        const value: unknown = Reflect.get(target, key, target);
        if (typeof value !== "function") return value;
        if (key === "run") {
          return async (files: readonly TestFileRef[], runOptions: RunOptions) => {
            for (const file of files) log.push(`run ${file.path}${suffix()}`);
            const report = await target.run(files, runOptions);
            for (const file of files) log.push(`run-end ${file.path}${suffix()}`);
            return report;
          };
        }
        if (key === "close") {
          return () => {
            log.push(`close ${runner}${suffix()}`);
            return target.close();
          };
        }
        return value.bind(target);
      },
    });
  return {
    vitest: async (opts) => {
      log.push(`open vitest${suffix()}`);
      return wrap("vitest", await base.vitest(opts));
    },
    nodeTest: async (project, opts) => {
      log.push(`open node:test:${project.name}${suffix()}`);
      return wrap(`node:test:${project.name}`, await base.nodeTest(project, opts));
    },
  };
}

export function appendLines(
  log: string[],
  prefix: string,
  text: string,
  onLine?: (line: string) => void,
): void {
  for (const line of text.split("\n")) {
    if (line === "") continue;
    log.push(`${prefix}: ${line}`);
    onLine?.(line);
  }
}

const IO_VALUES: ReadonlySet<string> = new Set(["cwd", "env", "now", "hostLoad", "chunkFiles"]);

export interface MomentsOptions {
  readonly env?: GateIo["env"];
  /** Keys of the environment whose every read joins the log as `env <KEY>`. */
  readonly envReads?: readonly string[];
  /**
   * Every read of an injected value of `io` (`cwd`, `env`, `now`, `hostLoad`,
   * `chunkFiles`) joins the log as `io.<name>`.
   */
  readonly ioReads?: true;
  readonly adapters?: GateAdapters;
  readonly now?: () => number;
  readonly tag?: () => string;
}

export async function runMoments(
  cwd: string,
  args: readonly string[],
  options: MomentsOptions = {},
) {
  const log: string[] = [];
  let stdout = "";
  let stderr = "";
  const adapters = loggingAdapters(log, {
    ...(options.adapters === undefined ? {} : { base: options.adapters }),
    ...(options.tag === undefined ? {} : { tag: options.tag }),
  });
  const given = options.env ?? {};
  const watched = options.envReads ?? [];
  const env =
    watched.length === 0
      ? given
      : new Proxy(given, {
          get(target, key, receiver) {
            if (typeof key === "string" && watched.includes(key)) log.push(`env ${key}`);
            return Reflect.get(target, key, receiver);
          },
        });
  const plain: GateIo = {
    cwd,
    env,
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
  const io =
    options.ioReads === true
      ? new Proxy(plain, {
          get(target, key, receiver) {
            if (typeof key === "string" && IO_VALUES.has(key)) log.push(`io.${key}`);
            return Reflect.get(target, key, receiver);
          },
        })
      : plain;
  const code = await codeGateCommand(args, io, adapters);
  log.push(`return ${code}`);
  return { code, stdout, stderr, log };
}

/** Writes one format-3 part with no coverage record into `dir` (so `FileReuse` marks it unusable). */
export function writeUnusablePart(dir: string, name = "squeal-part-unusable.json"): string {
  mkdirSync(dir, { recursive: true });
  const file = join(dir, name);
  writeFileSync(
    file,
    `${JSON.stringify({
      format: "squeal-ci-part/3",
      header: {
        squealVersion: "0.1.0",
        keyFormat: 1,
        runner: "vitest",
        runnerVersion: "1.0.0",
        commit: null,
        dirty: false,
        shard: { index: 1, count: 1 },
        createdAt: 0,
        source: { kind: "local" },
        end: "completed",
        observing: false,
      },
      projects: [],
      testFiles: [],
      evidence: {},
    })}\n`,
  );
  return file;
}

/** Wraps `ADAPTERS.nodeTest` so the first run fires an overrun at 10 s before running the real test. */
export function overrunningAdapters(): GateAdapters {
  return {
    vitest: ADAPTERS.vitest,
    nodeTest: async (project, opts) => {
      const real = await ADAPTERS.nodeTest(project, opts);
      return new Proxy(real, {
        get(target, key) {
          const value: unknown = Reflect.get(target, key, target);
          if (typeof value !== "function") return value;
          if (key !== "run") return value.bind(target);
          return async (files: readonly TestFileRef[], runOptions: RunOptions) => {
            vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
            const end = files[0] === undefined ? () => {} : opts.fileStarted(files[0]);
            try {
              await vi.advanceTimersByTimeAsync(10_500);
            } finally {
              end();
              vi.useRealTimers();
            }
            return target.run(files, runOptions);
          };
        },
      }) as RunnerAdapter;
    },
  };
}

/** Adapters whose node:test open emits a note and then rejects with a setup error. */
export function failingSetupAdapters(noteText: string, message: string): GateAdapters {
  return {
    vitest: ADAPTERS.vitest,
    nodeTest: async (_project, opts) => {
      opts.note(noteText);
      throw new Error(message);
    },
  };
}
