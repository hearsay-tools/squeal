import { execFileSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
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
 * The `it.fails` cases are the reproductions; a fix turns at least one of
 * them green (the findings note says which fix closes which). Then drop
 * `.fails` from it, and keep the controls.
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

/** A lane whose connect sees `ADDED` appear in the worktree after it listed the tree. */
async function addedMidConnect(closure: readonly string[]) {
  const env = midConnectNpm();
  return setup({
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

  // Reproduction: a declared input is in the key, never in the lane's closure or proof.
  it.fails("is there after a proven run whose closure does not name it", async () => {
    const s = await addedMidConnect(["src/a.ts", "test/a.test.ts"]);
    expect(existsSync(join(s.remoteRoot, ADDED))).toBe(false);

    const report = await s.lane.run([REF], background());
    expect(report.remote).toBe("box");
    expect(s.logs.at(-1)).toMatch(/^remote box: run proven over \d+ paths$/);
    // Today the run is proven over a tree without it: the result stored for it is stale.
    expect(existsSync(join(s.remoteRoot, ADDED))).toBe(true);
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
  const side = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    policy,
    wrapRunner: (runner) => {
      const invalidate = async (paths: readonly InvalidatedPath[]) => {
        heard.push(paths.map((p) => `${p.kind} ${p.path}`));
        return { recreatedProjects: [] };
      };
      const named = new Proxy(runner, {
        get: (target, key) => {
          if (key === "name") return "vitest";
          return key === "invalidate" ? invalidate : Reflect.get(target, key);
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

  // Reproduction: the wake's start forgets the owed invalidations (`forgetOwed`).
  it.fails("an add during the walk reaches the runner once it binds", async () => {
    const s = await dormantWalk();
    const edited = await s.wake();
    await s.side.edit("watch", ADDED);
    expect(s.gate.remoteDormant()).toBe(true);
    await s.settle();
    await edited;
    await s.side.rest();
    // The test file runs (the owed paths are queued as edits) ...
    expect(s.side.runner.runsOf(A).length).toBeGreaterThan(0);
    // ... but no invalidate names the new file, so a remote tree listed before it never gets it.
    expect(s.heard.flat()).toContain(`add ${ADDED}`);
  });
});
