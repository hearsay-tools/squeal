import { copyFileSync, existsSync, mkdirSync, realpathSync, rmSync } from "node:fs";
import { basename, join } from "node:path";
import type { CoverageRun } from "../../../../src/core/code/coverage/types.js";
import type { AbsolutePath } from "../../../../src/core/types/common.js";
import type { TestFileRef } from "../../../../src/core/types/keys.js";
import type { RunnerAdapter } from "../../../../src/core/types/runner.js";
import { createNodeTestAdapter } from "../../../../src/runners/node-test/adapter.js";
import type { CaseOutput, NodeTestInput } from "../case.js";
import { type Decided, decided, Kept, storedRun } from "./reported.js";
import { goneLogDir, linkOutside, tell, traitsAsked, writeTree } from "./shared.js";

/*
 * The `adapter:node-test` kind (011 C14, spec 003 D1 to D6, row 016-17): the
 * tree's node:test adapter over a fixture worktree, on the driver's own
 * Node, with the runtime its side copied beside the driver
 * (`dist/node-test/`). As the pytest kind reads it: what the adapter
 * decides before a stored row is keys (each environment, the listed test
 * files, each file's closure and static checks); what a run reports is
 * outputs, as the scheduler stores it (`reported.ts`), a completed file
 * whose run loaded a start-up path its key lacked withheld. The run's
 * failure and notes are wording.
 *
 * Rows 004-37 and 019-12: with `concurrency`, a run in the adapter's own
 * lane starts that many files at once and one in a group lane every file
 * (`RunOptions.lane`): how many run together, never what a run stores.
 *
 * Row 015-86: with `coverage`, the adapter gets Squeal's coverage, which a
 * release before it ignores. The marker a coverage-on key holds is
 * wording, so the keys compare as with coverage off and the runs must
 * store alike; each payload the candidate hands over is a record it
 * stores, `<file> (coverage record)` among the run's completed files. The
 * payloads go to the driver's own `NODE_V8_COVERAGE`, where the recorder's
 * lines in a covered test file's process count (`sides.ts`). What
 * `invalidate` answers after the runs is a key.
 *
 * Rows 020-43 and 020-44: with `gate`, the adapter takes the gate's slot
 * pool and file-start hook, which a release before them ignores. They
 * bound how many processes run at once and tell each file's start and
 * end, never what a run stores; what the hook was told is wording.
 */

const PROJECT = "validity";
const PROOF = "SQUEAL_VALIDITY_PROOF";
const PROOF_LIMIT_MS = 60_000;

/** Aborts `stop` once the fixture writes `proof` (row 011-240); throws if absent after `PROOF_LIMIT_MS`. */
async function stopOnProof<T>(proof: string, run: (stop: AbortSignal) => Promise<T>): Promise<T> {
  rmSync(proof, { force: true });
  const controller = new AbortController();
  const since = performance.now();
  let late = false;
  const poll = setInterval(() => {
    if (existsSync(proof)) {
      clearInterval(poll);
      controller.abort();
    } else if (performance.now() - since > PROOF_LIMIT_MS) {
      late = true;
      clearInterval(poll);
      controller.abort();
    }
  }, 20);
  try {
    const result = await withInherited({ [PROOF]: proof }, () => run(controller.signal));
    if (late) throw new Error(`the fixture wrote no proof in ${PROOF_LIMIT_MS} ms`);
    return result;
  } finally {
    clearInterval(poll);
    rmSync(proof, { force: true });
  }
}

/** Runs `input`'s runs in turn on one adapter over its fixture, under `scratch`. */
export function nodeTestCase(input: NodeTestInput, scratch: string): Promise<CaseOutput> {
  return withInherited(input.inherited ?? {}, () => runCase(input, scratch));
}

/**
 * `run()` with `inherited` in `process.env`, as a daemon's env holds it
 * (row 026-26), each variable as it was again after.
 */
async function withInherited<T>(
  inherited: Readonly<Record<string, string>>,
  run: () => Promise<T>,
): Promise<T> {
  const previous = Object.keys(inherited).map((name) => [name, process.env[name]] as const);
  Object.assign(process.env, inherited);
  try {
    return await run();
  } finally {
    for (const [name, value] of previous) {
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
  }
}

/** Row 032-1421: writes the edits in turn, each told to the adapter before the next, and its `step`. */
async function edit(
  adapter: RunnerAdapter,
  root: AbsolutePath,
  edits: NonNullable<NodeTestInput["runs"][number]["edits"]>,
  step: () => Promise<void>,
): Promise<void> {
  for (const { path, text } of edits) {
    const there = existsSync(join(root, path));
    if (text === null) rmSync(join(root, path));
    else writeTree(root, { [path]: text });
    await adapter.invalidate([{ path, kind: text === null ? "delete" : there ? "change" : "add" }]);
    await step();
  }
}

async function runCase(input: NodeTestInput, scratch: string): Promise<CaseOutput> {
  const root = realpathSync(writeTree(join(scratch, "worktree"), input.files)) as AbsolutePath;
  linkOutside(root, scratch, input.linkedOutside);
  const tempDir = join(scratch, "tmp") as AbsolutePath;
  mkdirSync(tempDir, { recursive: true });
  const notes: string[] = [];
  const recorded: string[] = [];
  const { concurrency, gate } = input;
  const told: string[] = [];
  const adapter = await createNodeTestAdapter(
    {
      name: PROJECT,
      node: process.execPath,
      argv: [...(input.argv ?? [])],
      env: { ...input.env },
      include: input.include ?? ["test/*.test.mjs"],
      ...(input.cwd === undefined ? {} : { cwd: input.cwd }),
    },
    {
      root,
      note: (text) => notes.push(text),
      tempDir,
      ...(concurrency === undefined ? {} : { concurrency: () => concurrency }),
      ...(gate === undefined
        ? {}
        : { slots: slotPool(gate.slots), fileStarted: (ref: TestFileRef) => tell(told, ref) }),
      ...(input.coverage === undefined
        ? {}
        : {
            coverage: {
              enabled: () => input.coverage === true,
              collected: (run: CoverageRun) => recorded.push(...handedOver(run)),
            },
          }),
    },
  );
  const ref = (path: string): TestFileRef => ({ project: PROJECT, path });
  const core = new Kept();
  const steps: Decided[] = [];
  const runs: ReturnType<typeof storedRun>[] = [];
  const loaded: unknown[] = [];
  const failures: (string | null)[] = [];
  const markers: unknown[] = [];
  const invalidated: unknown[] = [];
  const step = async () => {
    const at = unmarked(await decided(adapter, [], core));
    steps.push(at.step);
    markers.push(at.markers);
  };
  try {
    await step();
    for (const [at, run] of input.runs.entries()) {
      if (run.named !== undefined) {
        for (const { path, text } of run.named)
          if (text !== undefined) writeTree(root, { [path]: text });
        await adapter.invalidate(
          run.named.map(({ path }) => ({ path, kind: "touch", named: true })),
        );
        await step();
      }
      await edit(adapter, root, run.edits ?? [], step);
      const ran = (stop?: AbortSignal) =>
        adapter.run(run.files.map(ref), {
          runId: `validity-${at}`,
          logDir:
            run.storeGone === true ? goneLogDir(scratch, at) : join(scratch, "logs", String(at)),
          timeoutMs: run.timeoutMs ?? 60_000,
          ...(run.lane === undefined ? {} : { lane: run.lane }),
          ...(run.priority === undefined ? {} : { priority: run.priority }),
          ...(run.workers === undefined ? {} : { workers: run.workers }),
          ...(stop === undefined ? {} : { stop }),
        });
      const report =
        run.stop === "on-proof"
          ? await stopOnProof(join(scratch, "proof"), ran)
          : await ran(
              run.storeGone === true || run.stop === "aborted" ? AbortSignal.abort() : undefined,
            );
      const stored = storedRun(report, steps[steps.length - 1] as Decided);
      runs.push({ ...stored, completed: [...stored.completed, ...recorded.splice(0)].sort() });
      core.add(report);
      loaded.push(report.environmentObserved ?? []);
      failures.push(report.failure);
      traitsAsked(adapter, run.files.map(ref));
      await step();
    }
    if (input.coverage !== undefined) invalidated.push(await adapter.invalidate([]));
  } finally {
    await adapter.close();
  }
  return {
    keys: { steps, loaded, ...(input.coverage === undefined ? {} : { invalidated }) },
    outputs: { runs },
    wording: {
      failures,
      notes: notes.map((n) => n.replaceAll(root, "<root>")),
      ...(input.coverage === undefined ? {} : { markers }),
      ...(gate === undefined ? {} : { told }),
    },
  };
}

/**
 * A pool of `size` slots, as the gate's `SlotPool` (row 020-44) gives them:
 * at once while one is free, else in the order asked, and `null` once the
 * signal aborted. The harness holds its own: a release has no `SlotPool`
 * to bundle.
 */
function slotPool(size: number): (signal: AbortSignal) => Promise<(() => void) | null> {
  let free = size;
  const waiting: ((release: () => void) => void)[] = [];
  const release = (): (() => void) => {
    let held = true;
    return () => {
      if (!held) return;
      held = false;
      const next = waiting.shift();
      if (next === undefined) free += 1;
      else next(release());
    };
  };
  return (signal) => {
    if (signal.aborted) return Promise.resolve(null);
    if (free > 0) {
      free -= 1;
      return Promise.resolve(release());
    }
    return new Promise((resolve) => {
      const grant = (slot: () => void) => {
        signal.removeEventListener("abort", onAbort);
        resolve(slot);
      };
      const onAbort = () => {
        waiting.splice(waiting.indexOf(grant), 1);
        resolve(null);
      };
      signal.addEventListener("abort", onAbort, { once: true });
      waiting.push(grant);
    });
  };
}

/**
 * The files a run handed over, as stored files, each payload copied into
 * the driver's own coverage directory.
 */
function handedOver(run: CoverageRun): string[] {
  const own = process.env.NODE_V8_COVERAGE;
  if (own !== undefined) mkdirSync(own, { recursive: true });
  return run.files.map((file) => {
    if (own !== undefined) copyFileSync(file.payload, join(own, basename(file.payload)));
    return `${file.testFile.project}:${file.testFile.path} (coverage record)`;
  });
}

/** A step with each environment's coverage marker taken out of its config, and the markers. */
function unmarked(step: Decided): { step: Decided; markers: unknown[] } {
  const markers: unknown[] = [];
  const environments = step.environments.map((environment) => {
    const { coverage, ...config } = JSON.parse(environment.resolvedConfig) as {
      coverage?: unknown;
    };
    markers.push(coverage ?? null);
    return { ...environment, resolvedConfig: JSON.stringify(config) };
  });
  return { step: { ...step, environments }, markers };
}
