import { execFileSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../../src/core/daemon/composite-runner.js";
import { RunnerGate } from "../../../src/core/scheduler/runner-gate.js";
import { DEFAULT_POLICY, type Policy } from "../../../src/core/types/policy.js";
import type { InvalidatedPath } from "../../../src/core/types/runner.js";
import { type CatchUpFile, catchUpRepo, catchUpSide } from "../../scheduler/catch-up-fixture.js";
import { groupPolicy } from "../../scheduler/group-lanes-fixture.js";
import { background, REF, setup, until } from "./lane-fixture.js";

/*
 * Row 018-102 (spec 018 Wave 37; findings in
 * docs/specifications/018-ci-and-shared-results/research/stale-untracked-copy.md):
 * a new file the daemon sees while its dormant remote connects never reaches
 * the remote tree, and a run there that misses it is stored as current.
 *
 * The incident (row 018-94's worker, 2026-12-11): `ci/args.sh` was written
 * at 07:09:09Z, after the remote connect listed the tree (07:08:57Z) and
 * before the stack bound (07:09:20Z). Every remote run of the
 * `test/ci-action/` files then failed on "cannot open .../ci/args.sh", and
 * the results stayed current: `ci/**` is a declared input, so the key held
 * the local `ci/args.sh`, but no invalidate ever named it, and the run's
 * proof covers only the runner's closure and config files.
 *
 * Row 018-105 (fix A) sends the owed invalidations at the wake, before the
 * baseline: the scheduler case passes. Row 018-106 (fix B) proves each
 * file's declared inputs on a remote run (`declaredInputs`, spec 021 D11):
 * the lane case passes, a declared input with other bytes there is sent
 * again, and one a resend cannot repair leaves the run unproven.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-stale-copy-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const ADDED = "ci/args.sh";
const PROJECT = {
  ".gitignore": "node_modules\n",
  "package.json": '{"name":"app"}\n',
  "package-lock.json": '{"lockfileVersion":3}\n',
};

let n = 0;
/**
 * A fake `npm` for the remote's install, the last step of a connect: once
 * `$LOCAL_ROOT` is set it writes `ADDED` there, in the worktree, after the
 * connect listed the tree.
 */
function midConnectNpm(): NodeJS.ProcessEnv {
  const bin = join(scratch, `bin${++n}`);
  mkdirSync(bin, { recursive: true });
  writeFileSync(
    join(bin, "npm"),
    [
      "#!/bin/sh",
      'if [ -n "$LOCAL_ROOT" ] && [ ! -f "$LOCAL_ROOT/ci/args.sh" ]; then',
      '  mkdir -p "$LOCAL_ROOT/ci" && printf "args\\n" > "$LOCAL_ROOT/ci/args.sh"',
      "fi",
      "mkdir -p node_modules",
      "",
    ].join("\n"),
  );
  chmodSync(join(bin, "npm"), 0o755);
  return { ...process.env, PATH: `${bin}:${process.env.PATH}` };
}

/**
 * A lane whose connect sees `ADDED` appear in the worktree after it listed
 * the tree; `declared` is each file's declared inputs (absent: none).
 */
async function addedMidConnect(closure: readonly string[], declared?: readonly string[]) {
  const env = midConnectNpm();
  return setup({
    ...(declared === undefined ? {} : { declaredInputs: () => declared }),
    installEnv: env,
    files: PROJECT,
    before: (root) => {
      mkdirSync(join(root, "ci"), { recursive: true });
      writeFileSync(join(root, "ci/lib.sh"), "lib\n");
      execFileSync("npm", ["ci"], { cwd: root, env });
      env.LOCAL_ROOT = root;
    },
    closure: () => closure,
  });
}

describe("a file added while the remote connects (row 018-102)", () => {
  it("is missing there after the connect; a run whose closure names it sends it first", async () => {
    const s = await addedMidConnect(["src/a.ts", "test/a.test.ts", ADDED]);
    expect(existsSync(join(s.root, ADDED))).toBe(true);
    expect(existsSync(join(s.remoteRoot, ADDED))).toBe(false);

    expect((await s.lane.run([REF], background())).end).toBe("completed");
    expect(s.logs).toContain(`remote box: tree differs at ${ADDED}; sending again`);
    expect(existsSync(join(s.remoteRoot, ADDED))).toBe(true);
  });

  // Row 018-106 (fix B): a declared input is in the key, so it is in the run's proof too, though
  // the runner's closure does not name it. Without `declaredInputs` this run is proven over a
  // tree without it, and fails at the last line.
  it("is there after a proven run whose closure does not name it, as a declared input", async () => {
    const s = await addedMidConnect(["src/a.ts", "test/a.test.ts"], ["ci/lib.sh", ADDED]);
    expect(existsSync(join(s.remoteRoot, ADDED))).toBe(false);

    const report = await s.lane.run([REF], background());
    expect(report.remote).toBe("box");
    expect(s.logs).toContain(`remote box: tree differs at ${ADDED}; sending again`);
    expect(s.logs.at(-1)).toMatch(/^remote box: run proven over \d+ paths$/);
    expect(existsSync(join(s.remoteRoot, ADDED))).toBe(true);
  });
});

describe("a declared input a remote run's proof covers (row 018-106, spec 021 D11)", () => {
  const LIB = "ci/lib.sh";
  /** A lane over a tree with `ci/lib.sh`, which each file declares, and `extra` files. */
  const declaring = (declared: readonly string[], extra: Readonly<Record<string, string>> = {}) =>
    setup({
      whenLost: "not-run",
      files: extra,
      before: (root) => {
        mkdirSync(join(root, "ci"), { recursive: true });
        writeFileSync(join(root, LIB), "lib here\n");
      },
      declaredInputs: () => declared,
    });

  it("is sent again before the run when the remote holds other bytes at its path", async () => {
    const s = await declaring([LIB]);
    expect(readFileSync(join(s.remoteRoot, LIB), "utf8")).toBe("lib here\n");
    writeFileSync(join(s.remoteRoot, LIB), "lib there\n");

    const report = await s.lane.run([REF], background());
    expect(s.logs).toContain(`remote box: tree differs at ${LIB}; sending again`);
    expect(readFileSync(join(s.remoteRoot, LIB), "utf8")).toBe("lib here\n");
    expect(report.remote).toBe("box");
    expect(report.completedFiles).toEqual([REF]);
    expect(s.logs.at(-1)).toMatch(/^remote box: run proven over \d+ paths$/);
  });

  // Review 0.1.800 B1: the selection is the run's, asked by its id once, before its planning;
  // the resend and its retry prove the same paths.
  it("asks for the run's selection once, by its id, through a resend and its retry", async () => {
    const asked: string[] = [];
    const s = await setup({
      whenLost: "not-run",
      before: (root) => {
        mkdirSync(join(root, "ci"), { recursive: true });
        writeFileSync(join(root, LIB), "lib here\n");
      },
      declaredInputs: (file, runId) => {
        asked.push(`${runId} ${file.path}`);
        return [LIB];
      },
    });
    writeFileSync(join(s.remoteRoot, LIB), "lib there\n");

    const report = await s.lane.run([REF], background({ runId: "run-1" }));
    expect(s.logs).toContain(`remote box: tree differs at ${LIB}; sending again`);
    expect(report.remote).toBe("box");
    expect(asked).toEqual([`run-1 ${REF.path}`]);
    expect(s.localCalls.concat(s.remoteCalls).filter((c) => c.startsWith("closure"))).toHaveLength(
      1,
    );
  });

  // Spec 026 D8.5: the remote's result is not kept; the file runs here, on the local bytes.
  it("leaves the run unproven when Git ignores it here, so no resend can send it", async () => {
    const IGNORED = "ci/local.sh";
    const s = await declaring([LIB, IGNORED], { ".gitignore": "node_modules\nci/local.sh\n" });
    writeFileSync(join(s.root, IGNORED), "here only\n");

    const report = await s.lane.run([REF], background());
    expect(existsSync(join(s.remoteRoot, IGNORED))).toBe(false);
    expect(s.logs.filter((line) => line.includes("sending again"))).toEqual([]);
    expect(report.remote).toBeUndefined();
    expect(s.localFiles).toEqual([REF.path]);
    expect(s.logs.some((line) => line.includes(`git-ignored inputs are not synced`))).toBe(true);
  });

  it("leaves the run unproven when it exists only on the remote, where no sync wrote it", async () => {
    const MADE = "ci/made.sh";
    const s = await declaring([LIB, MADE]);
    writeFileSync(join(s.remoteRoot, MADE), "there only\n");

    const report = await s.lane.run([REF], background());
    expect(existsSync(join(s.root, MADE))).toBe(false);
    expect(report.remote).toBeUndefined();
    expect(report.completedFiles).toEqual([]);
    expect(s.logs.some((line) => line.includes(`input ${MADE} exists only on the remote`))).toBe(
      true,
    );
  });
});

const A = "test/a.test.ts";
const FILES: readonly CatchUpFile[] = [{ path: A, ms: 10, imports: ["src/core.ts"] }];

/**
 * A scheduler whose remote is dormant (spec 026 D14) under `whenFull:
 * "wait"`: it stays dormant while its wake's walk runs (`pool-router.ts`
 * `dormancy`), here until `bind()`. Each `invalidate` the runner hears is
 * kept as `kind path` lists. `ci/**` is a declared input of every test file,
 * as in this repository's `squeal.config.json`.
 */
async function dormantWalk() {
  const repo = catchUpRepo(FILES, ["ci/lib.sh"]);
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: [{ name: "unit", runner: "vitest", at: "edit" }] }),
    inputs: { "test/**/*.test.ts": ["ci/**"] },
  };
  const gate = new RunnerGate(() => policy);
  let bound = false;
  let wakes = 0;
  let bind: () => void = () => {};
  const walked = new Promise<void>((resolve) => {
    bind = resolve;
  });
  let walking: Promise<void> | null = null;
  gate.attachRemote({
    dormancy: {
      dormant: () => !bound,
      wake: () => {
        wakes++;
        walking ??= walked.then(() => {
          bound = true;
        });
        return walking;
      },
      waitsForLease: () => !bound,
      settled: () => walking ?? Promise.resolve(),
      why: () => (bound ? null : "a pool is being tried"),
    },
  });
  const heard: string[][] = [];
  /** How many runs the runner had made at each `invalidate`, by index of `heard`. */
  const runsBefore: number[] = [];
  const side = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    policy,
    wrapRunner: (runner) => {
      const invalidate = async (paths: readonly InvalidatedPath[]) => {
        heard.push(paths.map((p) => `${p.kind} ${p.path}`));
        runsBefore.push(runner.runs.length);
        return { recreatedProjects: [] };
      };
      // Review of 0.1.797 S1: its methods bound to the runner, whose private fields a proxy lacks.
      const named = new Proxy(runner, {
        get: (target, key) => {
          if (key === "name") return "vitest";
          if (key === "invalidate") return invalidate;
          const value: unknown = Reflect.get(target, key);
          return typeof value === "function" ? value.bind(target) : value;
        },
      });
      return createCompositeRunner([named], [], gate);
    },
    scheduler: { runnerGate: gate },
  });
  await side.scheduler.start();
  await side.rest();
  return {
    side,
    gate,
    heard,
    runsBefore,
    /** Wakes the remote with a code edit; its walk waits for `settle`. */
    wake: async () => {
      const edited = side.edit("watch", "src/core.ts");
      await until(() => wakes > 0);
      return edited;
    },
    /** Lets the walk bind, then waits for the scheduler's rest. */
    settle: async () => {
      bind();
      await until(() => bound);
      await side.rest();
    },
  };
}

describe("the runner work owed while a dormant remote walks (row 018-102)", {
  timeout: 60_000,
}, () => {
  it("an add after the bind reaches the runner, which sends it to the remote tree", async () => {
    const s = await dormantWalk();
    expect(s.gate.remoteDormant()).toBe(true);
    const edited = await s.wake();
    await s.settle();
    await edited;
    await s.side.edit("watch", ADDED);
    await s.side.rest();
    expect(s.heard.flat()).toContain(`add ${ADDED}`);
  });

  // Row 018-105: the wake sends what it owed before its start, which used to forget it.
  it("an add during the walk reaches the runner once it binds, before any run", async () => {
    const s = await dormantWalk();
    const edited = await s.wake();
    await s.side.edit("watch", ADDED);
    expect(s.gate.remoteDormant()).toBe(true);
    expect(s.heard).toEqual([]);
    await s.settle();
    await edited;
    await s.side.rest();
    expect(s.side.runner.runsOf(A).length).toBeGreaterThan(0);
    // The run after the catch-up completed: its test file has a current result.
    await expect.poll(() => s.side.current(A), { timeout: 20_000 }).toBe(true);
    // One invalidate of exactly the owed paths (a runner here re-reads no more), before the first run.
    expect(s.heard[0]).toEqual(["change src/core.ts", `add ${ADDED}`]);
    expect(s.runsBefore[0]).toBe(0);
    expect(s.heard.flat().filter((p) => p === `add ${ADDED}`)).toHaveLength(1);
  });
});
