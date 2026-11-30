import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SERVE_WAIT_MS, serveWait } from "../../../src/cli/commit-daemon/start.js";
import type { GreenInput } from "../../../src/cli/proof-green.js";
import { readyTree } from "../../../src/cli/proof-green-steps.js";
import type {
  CommitDaemonClient,
  CommitDaemonInput,
} from "../../../src/core/commit-side/client.js";
import { socketPathFor } from "../../../src/core/daemon/paths.js";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import type { AbsolutePath, RelativePath } from "../../../src/core/types/common.js";
import { closeFakeDaemons, fakeDaemon } from "../fake-daemon.js";
import {
  type Clock,
  COMMIT_IN,
  client,
  clock,
  INSTALL,
  READY,
  type ReadAnswer,
  ROOT,
  STARTING,
  snap,
  stop,
  TREE,
} from "./commit-loops-kit.js";

/*
 * Row 023-102 (card 3 cleanup, C3): stepped-clock pins for `serveWait` and
 * `readyTree` (split from `commit-loops.test.ts`).
 */

const runServe = (tree: AbsolutePath, lives: () => Promise<boolean>, by: number, c: Clock) =>
  serveWait(tree, { lives }, by, c.ports);
const runReady = (
  d: CommitDaemonClient,
  by: number,
  c: Clock,
  commit: CommitDaemonInput | null = COMMIT_IN,
) =>
  readyTree(
    {
      root: ROOT,
      head: "abc",
      files: [],
      named: new Set(),
      daemons: d,
      commit,
      deadline: 0,
    } satisfies GreenInput,
    by,
    c.ports,
  );

const temps: string[] = [];
const savedXdg = process.env.XDG_RUNTIME_DIR;
function serveTree() {
  const runtime = mkdtempSync(join(tmpdir(), "sq-cw-rt-"));
  const tree = mkdtempSync(join(tmpdir(), "sq-cw-tr-")) as AbsolutePath;
  temps.push(runtime, tree);
  process.env.XDG_RUNTIME_DIR = runtime;
  return { tree, sock: socketPathFor(worktreeIdFor(tree)) };
}

afterEach(() => {
  vi.restoreAllMocks();
  closeFakeDaemons();
  if (savedXdg === undefined) delete process.env.XDG_RUNTIME_DIR;
  else process.env.XDG_RUNTIME_DIR = savedXdg;
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe("serveWait (row 023-102)", () => {
  it("pauses 100 ms capped, returns null once alive, and gives all three texts with 60 s cap", async () => {
    const { tree, sock } = serveTree();
    const c = clock();
    let lives = 0;
    c.onPause(async (n) => {
      if (n === 2) await fakeDaemon(sock, { ping: [{ ok: true, type: "ping" }] });
    });
    expect(await runServe(tree, async () => ++lives > 0, c.start + 150, c)).toBeNull();
    expect(c.pauses).toEqual([100, 50]);
    expect(lives).toBe(2);
    closeFakeDaemons();

    const c1 = clock();
    let n = 0;
    const exited = await runServe(tree, async () => ++n === 1, c1.start + 5_000, c1);
    expect(exited).toBe(`the commit daemon exited before it served ${tree}`);
    expect(c1.pauses).toEqual([100]);

    const callText = `the call's wait ended before the commit daemon in ${tree} answered (starting)`;
    const c2 = clock();
    expect(await runServe(tree, async () => true, c2.start + 250, c2)).toBe(callText);
    expect(c2.pauses).toEqual([100, 100, 50]);

    const cPast = clock();
    expect(await runServe(tree, async () => true, cPast.start - 10, cPast)).toBe(callText);
    expect(cPast.pauses).toEqual([]);

    const c3 = clock();
    let jumped = false;
    const capLives = async () => {
      if (!jumped) {
        jumped = true;
        c3.step(SERVE_WAIT_MS - 250);
      }
      return true;
    };
    const cap = await runServe(tree, capLives, c3.start + SERVE_WAIT_MS + 60_000, c3);
    expect(cap).toBe(`the commit daemon in ${tree} did not answer in 60 s`);
    expect(c3.pauses).toEqual([100, 100, 50]);
    expect(c3.at()).toBe(c3.start + SERVE_WAIT_MS);
  });
});

describe("readyTree (row 023-102)", () => {
  it("wraps commit, reads and pauses in keptAlive, pauses 250 ms capped, ends ready", async () => {
    const c = clock();
    const by = c.start + 400;
    const [realSet, realClear] = [globalThis.setInterval, globalThis.clearInterval];
    let active = 0;
    vi.spyOn(globalThis, "setInterval").mockImplementation(((fn: () => void, ms?: number) => {
      if (ms === 60_000) active += 1;
      return realSet(fn, ms);
    }) as typeof setInterval);
    vi.spyOn(globalThis, "clearInterval").mockImplementation(((
      id: ReturnType<typeof setInterval>,
    ) => {
      active = Math.max(0, active - 1);
      realClear(id);
    }) as typeof clearInterval);

    const aliveAt: string[] = [];
    const commits: CommitDaemonInput[] = [];
    const f = client({
      commit: async (input) => {
        await Promise.resolve();
        commits.push(input);
        aliveAt.push(`commit:${active > 0}`);
        return TREE;
      },
      reads: [snap({ setup: INSTALL }), snap({ setup: STARTING }), snap({ setup: READY })],
      onRead: () => void aliveAt.push(`read:${active > 0}`),
    });
    c.onPause(() => void aliveAt.push(`pause:${active > 0}`));

    expect(await runReady(f.daemons, by, c)).toEqual({ ready: true, tree: TREE });
    expect(commits).toEqual([{ ...COMMIT_IN, deadline: by }]);
    expect(f.reads).toEqual([
      [TREE, [], by],
      [TREE, [], by],
      [TREE, [], by],
    ]);
    expect(c.pauses).toEqual([250, 150]);
    expect(aliveAt).toEqual([
      "commit:true",
      "read:true",
      "pause:true",
      "read:true",
      "pause:true",
      "read:true",
    ]);
    expect(active).toBe(0);
  });

  it("covers pre-commit budget, commit problem, failed, changed, read-failed, and loop budget ends", async () => {
    const c = clock();
    const by = c.start + 500;
    const budget = stop(null, { phase: "unreached", why: { kind: "budget" } });
    expect(await runReady(client({}).daemons, by, c, null)).toEqual(budget);
    expect(await runReady(client({}).daemons, c.start, c)).toEqual(budget);

    const p1 = client({ commit: async () => ({ problem: "no place" }) });
    const r1 = await runReady(p1.daemons, by, c);
    expect(r1).toEqual(
      stop(null, { phase: "unreached", why: { kind: "problem", text: "no place" } }),
    );

    const p2 = client({
      commit: async () => {
        c.step(500);
        return { problem: "timed out" };
      },
    });
    const r2 = await runReady(p2.daemons, by, c);
    expect(r2).toEqual(
      stop(null, { phase: "unreached", why: { kind: "problem", text: "timed out", late: true } }),
    );

    const c2 = clock();
    const cases: Array<readonly [ReadAnswer, unknown]> = [
      [snap({ setup: { phase: "failed", text: "boom" } }), { phase: "failed", text: "boom" }],
      [
        snap({ setup: { phase: "changed", path: "x.lock" as RelativePath, by: "git" } }),
        { phase: "changed", changed: { path: "x.lock", by: "git" } },
      ],
      ["read broken", { phase: "unreached", why: { kind: "read failed", detail: "read broken" } }],
      [
        new Error("eof"),
        { phase: "unreached", why: { kind: "read failed", detail: "Error: eof" } },
      ],
    ];
    for (const [ans, setup] of cases) {
      const r = await runReady(client({ reads: [ans] }).daemons, c2.start + 500, c2);
      expect(r).toEqual(stop(TREE, setup));
    }

    const cBud = clock();
    const fBud = client({ reads: [snap({ setup: INSTALL })] });
    const rBud = await runReady(fBud.daemons, cBud.start + 350, cBud);
    expect(rBud).toEqual(stop(TREE, { phase: "installing" }));
    expect(cBud.pauses).toEqual([250, 100]);
    expect(fBud.reads).toHaveLength(3);
  });
});
