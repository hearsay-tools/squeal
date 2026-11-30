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
 * Row 023-102 (card 3 cleanup, C3/C4): stepped-clock pins for `serveWait`
 * and `readyTree`, one named case per end.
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
  it("pauses 100 ms capped to bound and returns null once alive without calling lives", async () => {
    const { tree, sock } = serveTree();
    const c = clock();
    let lives = 0;
    c.onPause(async (n) => {
      if (n === 2) await fakeDaemon(sock, { ping: [{ ok: true, type: "ping" }] });
    });
    expect(await runServe(tree, async () => ++lives > 0, c.start + 150, c)).toBeNull();
    expect(c.pauses).toEqual([100, 50]);
    expect(lives).toBe(2);
  });

  it("reports exit text when started.lives() returns false", async () => {
    const { tree } = serveTree();
    const c = clock();
    let n = 0;
    const exited = await runServe(tree, async () => ++n === 1, c.start + 5_000, c);
    expect(exited).toBe(`the commit daemon exited before it served ${tree}`);
    expect(c.pauses).toEqual([100]);
  });

  it("reports call bound text when bound arrives before 60 s", async () => {
    const { tree } = serveTree();
    const c = clock();
    expect(await runServe(tree, async () => true, c.start + 250, c)).toBe(
      `the call's wait ended before the commit daemon in ${tree} answered (starting)`,
    );
    expect(c.pauses).toEqual([100, 100, 50]);
  });

  it("reports call bound text after one probe when bound has already passed", async () => {
    const { tree } = serveTree();
    const c = clock();
    expect(await runServe(tree, async () => true, c.start - 10, c)).toBe(
      `the call's wait ended before the commit daemon in ${tree} answered (starting)`,
    );
    expect(c.pauses).toEqual([]);
  });

  it("caps wait at 60 s against a longer bound with the 60 s text", async () => {
    const { tree } = serveTree();
    const c = clock();
    let jumped = false;
    const capLives = async () => {
      if (!jumped) {
        jumped = true;
        c.step(SERVE_WAIT_MS - 250);
      }
      return true;
    };
    const cap = await runServe(tree, capLives, c.start + SERVE_WAIT_MS + 60_000, c);
    expect(cap).toBe(`the commit daemon in ${tree} did not answer in 60 s`);
    expect(c.pauses).toEqual([100, 100, 50]);
    expect(c.at()).toBe(c.start + SERVE_WAIT_MS);
  });

  it("re-reads the clock for call bound after cap is reached (review 0.1.691 B1)", async () => {
    const { tree } = serveTree();
    const ticks = [0, 0, 60_000, 60_001];
    let reads = 0;
    const pauses: number[] = [];
    const ports = {
      now: () => ticks[Math.min(reads++, ticks.length - 1)] as number,
      pause: async (ms: number) => {
        pauses.push(ms);
      },
    };
    let livesCalls = 0;
    const result = await serveWait(
      tree,
      {
        lives: async () => {
          livesCalls += 1;
          return true;
        },
      },
      60_001,
      ports,
    );
    expect(result).toBe(
      `the call's wait ended before the commit daemon in ${tree} answered (starting)`,
    );
    expect(livesCalls).toBe(1);
    expect(reads).toBe(4);
    expect(pauses).toEqual([]);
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

  it("returns budget before commit when commit input is null", async () => {
    const c = clock();
    expect(await runReady(client({}).daemons, c.start + 500, c, null)).toEqual(
      stop(null, { phase: "unreached", why: { kind: "budget" } }),
    );
  });

  it("returns budget before commit when deadline has passed", async () => {
    const c = clock();
    expect(await runReady(client({}).daemons, c.start, c)).toEqual(
      stop(null, { phase: "unreached", why: { kind: "budget" } }),
    );
  });

  it("returns commit problem without late flag before deadline", async () => {
    const c = clock();
    const p = client({ commit: async () => ({ problem: "no place" }) });
    expect(await runReady(p.daemons, c.start + 500, c)).toEqual(
      stop(null, { phase: "unreached", why: { kind: "problem", text: "no place" } }),
    );
  });

  it("returns commit problem with late flag at deadline", async () => {
    const c = clock();
    const p = client({
      commit: async () => {
        c.step(500);
        return { problem: "timed out" };
      },
    });
    expect(await runReady(p.daemons, c.start + 500, c)).toEqual(
      stop(null, { phase: "unreached", why: { kind: "problem", text: "timed out", late: true } }),
    );
  });

  it.each<[string, ReadAnswer, unknown]>([
    [
      "setup failed",
      snap({ setup: { phase: "failed", text: "boom" } }),
      { phase: "failed", text: "boom" },
    ],
    [
      "setup changed",
      snap({ setup: { phase: "changed", path: "x.lock" as RelativePath, by: "git" } }),
      { phase: "changed", changed: { path: "x.lock", by: "git" } },
    ],
    [
      "string read failure",
      "read broken",
      { phase: "unreached", why: { kind: "read failed", detail: "read broken" } },
    ],
    [
      "rejected read",
      new Error("eof"),
      { phase: "unreached", why: { kind: "read failed", detail: "Error: eof" } },
    ],
  ])("ends on %s", async (_label, ans, setup) => {
    const c = clock();
    expect(await runReady(client({ reads: [ans] }).daemons, c.start + 500, c)).toEqual(
      stop(TREE, setup),
    );
  });

  it("checks budget after read and before pause, returning installing", async () => {
    const c = clock();
    const f = client({ reads: [snap({ setup: INSTALL })] });
    expect(await runReady(f.daemons, c.start + 350, c)).toEqual(
      stop(TREE, { phase: "installing" }),
    );
    expect(c.pauses).toEqual([250, 100]);
    expect(f.reads).toHaveLength(3);
  });
});
