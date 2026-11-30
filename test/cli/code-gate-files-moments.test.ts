import { afterEach, describe, expect, it } from "vitest";
import {
  type GateFilesOptions,
  type GateFilesProgress,
  runGateFiles,
} from "../../src/cli/code-gate-files.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import { quiet } from "../code/gate/host-load.js";
import { KEPT_ONE, ownHomeAndTmp, repo, SLOW } from "./code-gate-fixture.js";
import { appendLines, loggingAdapters, NODE_BASE } from "./code-gate-moments-kit.js";

/*
 * Spec 020 (row 020-69, card 4): ordered moment pins for `runGateFiles`.
 * Each case records adapter calls, notes, prepare output, completion-record
 * writes (`run-ended`, `keep-decided`) and the returned answer into one log,
 * tagged with the live `process.env` value of the overridden variable (rule 8).
 */

const ENV_KEY = "GATE_FILES_MOMENTS_VAR";
const savedEnv = process.env[ENV_KEY];

afterEach(() => {
  if (savedEnv === undefined) delete process.env[ENV_KEY];
  else process.env[ENV_KEY] = savedEnv;
});

const FILES_BASE: Readonly<Record<string, string>> = {
  ...NODE_BASE,
  "squeal.config.json": `${JSON.stringify({
    env: { allowlist: [ENV_KEY] },
    nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }],
  })}\n`,
  "test/math.test.mjs": [
    'import test from "node:test";',
    'import assert from "node:assert/strict";',
    'import { double } from "../src/math.mjs";',
    "",
    `test("doubles under env", () => {`,
    `  assert.equal(process.env.${ENV_KEY}, "override");`,
    "  assert.equal(double(2), 4);",
    "});",
    "",
  ].join("\n"),
};

const POLICY_AND_PREPARE_BASE: Readonly<Record<string, string>> = {
  ...FILES_BASE,
  "squeal.config.json": `${JSON.stringify({
    env: { allowlist: [ENV_KEY] },
    complexity: { threshold: -1 },
    nodeTest: [
      {
        name: "unit",
        include: ["test/*.test.mjs"],
        prepare: { command: [process.execPath, "-e", "console.log('files-prepared')"] },
      },
    ],
  })}\n`,
};

const envTag = () => `env=${process.env[ENV_KEY] ?? "<unset>"}`;

function formatRecord(prev: GateFilesProgress, next: GateFilesProgress): string {
  const runsText = next.runs.map((r) => `${r.project ?? ""}:${r.path}:${r.outcome}:${r.from}`);
  const keptText = next.kept.map((k) => `${k.project}:${k.path}`);
  const notKeptText = next.notKept.map((n) => `${n.project}:${n.path}:${n.reason}`);
  const prevRuns = JSON.stringify(prev.runs);
  const nextRuns = JSON.stringify(next.runs);
  const kind = nextRuns !== prevRuns ? "run-ended" : "keep-decided";
  return `record:${kind} runs=[${runsText.join(",")}] kept=[${keptText.join(",")}] notKept=[${notKeptText.join(",")}] ${envTag()}`;
}

async function runFilesMoments(
  root: string,
  options: {
    readonly files?: readonly string[];
    readonly env?: NodeJS.ProcessEnv;
    readonly store?: boolean;
    /** Every read of the call's environment and seams joins the log as `options.<name>`. */
    readonly optionReads?: true;
  } = {},
) {
  const log: string[] = [];
  let prev: GateFilesProgress = { runs: [], kept: [], notKept: [] };
  const call: GateFilesOptions = {
    root: root as AbsolutePath,
    files: (options.files ?? ["test/math.test.mjs"]) as RelativePath[],
    budgetSeconds: 60,
    hostLoad: quiet,
    adapters: loggingAdapters(log, { tag: envTag }),
    note: (text) => log.push(`note: ${text} ${envTag()}`),
    output: (text) => appendLines(log, "output", text),
    progress: (record) => {
      log.push(formatRecord(prev, record));
      prev = record;
    },
    ...(options.env === undefined ? {} : { env: options.env }),
    ...(options.store === undefined ? {} : { store: options.store }),
  };
  const watched = new Set(["env", "tempDir", "hostLoad", "chunkFiles"]);
  const given =
    options.optionReads === true
      ? new Proxy(call, {
          get(target, key, receiver) {
            if (typeof key === "string" && watched.has(key)) log.push(`options.${key}`);
            return Reflect.get(target, key, receiver);
          },
        })
      : call;
  const result = await runGateFiles(given);
  const runs = result.runs.map((r) => `${r.path}:${r.outcome}:${r.from}`).join(",");
  const kept = result.kept === undefined ? "<none>" : result.kept.map((k) => k.path).join(",");
  const notKept =
    result.notKept === undefined ? "<none>" : result.notKept.map((n) => n.path).join(",");
  log.push(`return: runs=[${runs}] kept=[${kept}] notKept=[${notKept}] ${envTag()}`);
  return { result, log };
}

/** As the 0.1.694 driver read them (taken from a run of this pin on it), repeats of one read as one. */
const OPTION_READS: string[] = [
  "options.env",
  "options.tempDir",
  'note: "complexity.threshold" must be a positive integer, got -1 env=override',
  "options.hostLoad",
  "options.chunkFiles",
  'note: squeal.config.json: "complexity.threshold" must be a positive integer, got -1 env=override',
  "open node:test:unit env=override",
];

describe("runGateFiles: ordered moments (row 020-69)", () => {
  it(
    "store on (fresh run): holds overridden process.env through keep, logs notes and records before return, restores env",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(FILES_BASE);
      process.env[ENV_KEY] = "outer";
      const env: NodeJS.ProcessEnv = { ...process.env, [ENV_KEY]: "override" };

      const { log } = await runFilesMoments(root, { env, store: true });

      expect(process.env[ENV_KEY]).toBe("outer");
      expect(log).toEqual([
        "open node:test:unit env=override",
        "run test/math.test.mjs env=override",
        "run-end test/math.test.mjs env=override",
        "record:keep-decided runs=[] kept=[] notKept=[] env=override",
        "record:run-ended runs=[unit:test/math.test.mjs:passed:run] kept=[] notKept=[] env=override",
        "close node:test:unit env=override",
        "record:keep-decided runs=[unit:test/math.test.mjs:passed:run] kept=[unit:test/math.test.mjs] notKept=[] env=override",
        "record:keep-decided runs=[unit:test/math.test.mjs:passed:run] kept=[unit:test/math.test.mjs] notKept=[] env=override",
        `note: ${KEPT_ONE.replace("squeal code: ", "").trimEnd()} env=override`,
        "return: runs=[test/math.test.mjs:passed:run] kept=[test/math.test.mjs] notKept=[] env=outer",
      ]);
    },
  );

  it(
    "store on (stores hit): reads from stores without running, restores process.env after return",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(FILES_BASE);
      process.env[ENV_KEY] = "outer";
      const env: NodeJS.ProcessEnv = { ...process.env, [ENV_KEY]: "override" };
      await runFilesMoments(root, { env, store: true });

      const { log } = await runFilesMoments(root, { env, store: true });

      expect(process.env[ENV_KEY]).toBe("outer");
      expect(log).toEqual([
        "open node:test:unit env=override",
        "close node:test:unit env=override",
        "note: 1 of 1 selected test files read from the stores env=override",
        "record:keep-decided runs=[] kept=[] notKept=[] env=override",
        "return: runs=[test/math.test.mjs:passed:store] kept=[] notKept=[] env=outer",
      ]);
    },
  );

  it(
    "store false: runs under overridden process.env without store reads, keep-decided, or keep notes, then restores env",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(FILES_BASE);
      process.env[ENV_KEY] = "outer";
      const env: NodeJS.ProcessEnv = { ...process.env, [ENV_KEY]: "override" };
      await runFilesMoments(root, { env, store: true });

      const { log } = await runFilesMoments(root, { env, store: false });

      expect(process.env[ENV_KEY]).toBe("outer");
      expect(log).toEqual([
        "open node:test:unit env=override",
        "run test/math.test.mjs env=override",
        "run-end test/math.test.mjs env=override",
        "record:run-ended runs=[unit:test/math.test.mjs:passed:run] kept=[] notKept=[] env=override",
        "close node:test:unit env=override",
        "return: runs=[test/math.test.mjs:passed:run] kept=[<none>] notKept=[<none>] env=outer",
      ]);
    },
  );

  it(
    "policy problem and prepare output: policy note before adapter open, prepare before run, all under overridden env",
    SLOW,
    async () => {
      ownHomeAndTmp();
      const root = repo(POLICY_AND_PREPARE_BASE);
      process.env[ENV_KEY] = "outer";
      const env: NodeJS.ProcessEnv = { ...process.env, [ENV_KEY]: "override" };

      const { log } = await runFilesMoments(root, { env, store: true });

      expect(process.env[ENV_KEY]).toBe("outer");
      expect(log).toEqual([
        'note: "complexity.threshold" must be a positive integer, got -1 env=override',
        'note: squeal.config.json: "complexity.threshold" must be a positive integer, got -1 env=override',
        "open node:test:unit env=override",
        `note: node:test entry "unit": prepare: ${process.execPath} -e console.log('files-prepared') env=override`,
        "output: files-prepared",
        "run test/math.test.mjs env=override",
        "run-end test/math.test.mjs env=override",
        "record:keep-decided runs=[] kept=[] notKept=[] env=override",
        "record:run-ended runs=[unit:test/math.test.mjs:passed:run] kept=[] notKept=[] env=override",
        "close node:test:unit env=override",
        "record:keep-decided runs=[unit:test/math.test.mjs:passed:run] kept=[] notKept=[] env=override",
        "return: runs=[test/math.test.mjs:passed:run] kept=[] notKept=[] env=outer",
      ]);
    },
  );
  // Review 0.1.696 B1: the call's environment is copied first and its seams are read as the
  // last of the collector's options, after the checkout's policy is read.
  it("the call's environment and seams: each read at its moment", SLOW, async () => {
    ownHomeAndTmp();
    const root = repo(POLICY_AND_PREPARE_BASE);
    const env: NodeJS.ProcessEnv = { ...process.env, [ENV_KEY]: "override" };

    const { log } = await runFilesMoments(root, { env, store: false, optionReads: true });

    const marks = (line: string) =>
      line.startsWith("options.") || line.startsWith("note: ") || line.startsWith("open ");
    const once = log.filter(marks).filter((line, i, all) => line !== all[i - 1]);
    expect(once.slice(0, once.findIndex((line) => line.startsWith("open ")) + 1)).toEqual(
      OPTION_READS,
    );
  });
});
