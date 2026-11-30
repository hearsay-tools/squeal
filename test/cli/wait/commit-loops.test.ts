import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { readUntilQueued, wakeCommit } from "../../../src/cli/commit-daemon/ask.js";
import { SERVE_WAIT_MS, serveWait } from "../../../src/cli/commit-daemon/start.js";
import type { GreenInput } from "../../../src/cli/proof-green.js";
import { readyTree } from "../../../src/cli/proof-green-steps.js";
import type {
  CommitDaemonClient,
  CommitDaemonInput,
} from "../../../src/core/commit-side/client.js";
import { socketPathFor } from "../../../src/core/daemon/paths.js";
import { worktreeIdFor } from "../../../src/core/fs/git-layout.js";
import type {
  CommitAskState,
  CommitReadResponse,
  CommitSetup,
} from "../../../src/core/types/commit-ask.js";
import type { AbsolutePath, RelativePath } from "../../../src/core/types/common.js";
import { closeFakeDaemons, fakeDaemon } from "../fake-daemon.js";

/*
 * Row 023-102 (step 2): pins for the four commit-daemon polling loops
 * (`wakeCommit`, `readUntilQueued`, `serveWait`, `readyTree`) on a stepped
 * clock. Passes on step 1's ports and stays unchanged through step 3.
 */

const TREE = "/tmp/commit-tree" as AbsolutePath;
const ROOT = "/tmp/user-repo" as AbsolutePath;
const READY: CommitSetup = { phase: "ready" };
const INSTALL: CommitSetup = { phase: "install" };
const STARTING: CommitSetup = { phase: "starting" };
const COMMIT_IN: CommitDaemonInput = { root: ROOT, commit: "abc", environment: {}, note: () => {} };

type ReadAnswer = CommitReadResponse | string | Error;
type WakeAnswer = number | string | Error;
type PauseHook = (n: number) => Promise<void> | void;
type Clock = ReturnType<typeof clock>;

function clock(start = 10_000) {
  let at = start;
  const pauses: number[] = [];
  let hook: PauseHook = () => {};
  const ports = {
    now: () => at,
    pause: async (ms: number) => {
      await Promise.resolve();
      pauses.push(ms);
      at += ms;
      await hook(pauses.length);
    },
  };
  const step = (ms: number) => {
    at += ms;
  };
  const onPause = (fn: PauseHook) => {
    hook = fn;
  };
  return { start, ports, pauses, at: () => at, step, onPause };
}

const snap = (f: Partial<CommitReadResponse> = {}): CommitReadResponse => ({
  schemaVersion: 1,
  ok: true,
  type: "commit-read",
  setup: READY,
  asks: [],
  ...f,
});
const ask = (owner: string, phase: CommitAskState["phase"], text?: string): CommitAskState => ({
  owner,
  phase,
  files: [],
  readers: {},
  problems: [],
  ...(text ? { text } : {}),
});
const stop = (tree: AbsolutePath | null, setup: unknown) => ({ ready: false, tree, setup });

function client(s: {
  commit?: (i: CommitDaemonInput) => Promise<AbsolutePath | { readonly problem: string }>;
  wake?: () => Promise<WakeAnswer>;
  reads?: ReadAnswer[];
  onRead?: () => void;
  noWake?: boolean;
}) {
  const reads: Array<readonly [AbsolutePath, readonly string[] | undefined, number]> = [];
  const wakes: Array<readonly [AbsolutePath, number]> = [];
  const q = [...(s.reads ?? [])];
  const daemons: CommitDaemonClient = {
    commit: s.commit ?? (async () => TREE),
    commitAsk: async () => null,
    commitRead: async (tree, owners, bound) => {
      await Promise.resolve();
      reads.push([tree, owners, bound]);
      s.onRead?.();
      const next = q.length > 1 ? q.shift() : q[0];
      if (next instanceof Error) throw next;
      return next ?? snap();
    },
    ...(s.noWake
      ? {}
      : {
          commitWake: async (tree, bound) => {
            wakes.push([tree, bound]);
            const next = await (s.wake ? s.wake() : Promise.resolve(1));
            if (next instanceof Error) throw next;
            return next;
          },
        }),
    find: () => null,
    wait: async () => null,
  };
  return { daemons, reads, wakes };
}

const runWake = (d: CommitDaemonClient, by: number, c: Clock) => wakeCommit(d, TREE, by, c.ports);
const runRead = (
  d: CommitDaemonClient,
  owners: readonly string[] | undefined,
  askBy: number,
  by: number,
  c: Clock,
) => readUntilQueued(d, TREE, owners, askBy, by, c.ports);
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

describe("wakeCommit (row 023-102)", () => {
  it("false without reading on missing commitWake, past deadline, or refused wake", async () => {
    const c = clock();
    const by = c.start + 500;
    const absent = client({ noWake: true });
    expect(await runWake(absent.daemons, by, c)).toBe(false);
    expect(absent.reads).toEqual([]);

    const past = client({});
    expect(await runWake(past.daemons, c.start, c)).toBe(false);
    expect(await runWake(past.daemons, c.start - 1, c)).toBe(false);
    expect(past.wakes).toEqual([]);

    const ref = client({ wake: async () => "unknown request type" });
    expect(await runWake(ref.daemons, by, c)).toBe(false);
    expect(ref.wakes).toEqual([[TREE, by]]);
    expect(ref.reads).toEqual([]);

    const err = client({ wake: async () => new Error("refused") });
    expect(await runWake(err.daemons, by, c)).toBe(false);
    expect(err.reads).toEqual([]);
    expect(c.pauses).toEqual([]);
  });

  it("reads [] with deadline, pauses 250 ms capped, true on wakesEnded, false on error/deadline", async () => {
    const c = clock();
    const by = c.start + 400;
    const ok = client({
      wake: async () => 2,
      reads: [snap(), snap({ wakesEnded: 1 }), snap({ wakesEnded: 2 })],
    });
    expect(await runWake(ok.daemons, by, c)).toBe(true);
    expect(ok.reads).toEqual([
      [TREE, [], by],
      [TREE, [], by],
      [TREE, [], by],
    ]);
    expect(c.pauses).toEqual([250, 150]);

    const cErr = clock();
    expect(
      await runWake(client({ reads: ["socket closed"] }).daemons, cErr.start + 500, cErr),
    ).toBe(false);
    expect(
      await runWake(client({ reads: [new Error("eof")] }).daemons, cErr.start + 500, cErr),
    ).toBe(false);
    expect(cErr.pauses).toEqual([]);

    const cLate = clock();
    const late = client({ wake: async () => 2, reads: [snap({ wakesEnded: 1 })] });
    expect(await runWake(late.daemons, cLate.start + 350, cLate)).toBe(false);
    expect(cLate.pauses).toEqual([250, 100]);
    expect(late.reads).toHaveLength(3);
  });
});

describe("readUntilQueued (row 023-102)", () => {
  it("bounds reads by askBy, pauses 250 ms to deadline, ends on queued/failed or setup failed/changed", async () => {
    const c = clock();
    const askBy = c.start + 5_000;
    const done = [ask("o1", "queued"), ask("o2", "failed", "bad")];
    const incomplete = { p: ["a.test.ts" as RelativePath] };
    const f = client({
      reads: [
        snap({ setup: INSTALL, asks: [ask("o1", "waiting")] }),
        snap({ setup: READY, asks: [ask("o1", "selecting")] }),
        snap({ setup: READY, asks: done, incomplete, openFailed: "remote down" }),
      ],
    });
    const res = await runRead(f.daemons, ["o1"], askBy, c.start + 400, c);
    expect(res).toEqual({
      setup: READY,
      asks: done,
      problem: null,
      incomplete,
      openFailed: "remote down",
    });
    expect(f.reads).toEqual([
      [TREE, ["o1"], askBy],
      [TREE, ["o1"], askBy],
      [TREE, ["o1"], askBy],
    ]);
    expect(c.pauses).toEqual([250, 150]);

    const c2 = clock();
    const by = c2.start + 900;
    const failed: CommitSetup = { phase: "failed", text: "install failed" };
    const changed: CommitSetup = { phase: "changed", path: "a.ts" as RelativePath, by: "install" };
    const f1 = client({ reads: [snap({ setup: failed, asks: [ask("o1", "waiting")] })] });
    const r1 = await runRead(f1.daemons, undefined, by, by, c2);
    expect(r1).toEqual({ setup: failed, asks: [ask("o1", "waiting")], problem: null });
    expect(f1.reads).toEqual([[TREE, undefined, by]]);

    const f2 = client({ reads: [snap({ setup: changed, asks: [ask("o1", "selecting")] })] });
    const r2 = await runRead(f2.daemons, ["o1"], by, by, c2);
    expect(r2).toEqual({ setup: changed, asks: [ask("o1", "selecting")], problem: null });
    const rEmpty = await runRead(client({ reads: [snap()] }).daemons, undefined, by, by, c2);
    expect(rEmpty).toEqual({ setup: READY, asks: [], problem: null });
    expect(c2.pauses).toEqual([]);
  });

  it("reads once past deadline (bounded by askBy), returns last read at deadline, or problem", async () => {
    const c1 = clock();
    const askBy = c1.start + 2_000;
    const w = [ask("o1", "waiting")];
    const past = client({ reads: [snap({ setup: INSTALL, asks: w })] });
    const rPast = await runRead(past.daemons, ["o1"], askBy, c1.start - 50, c1);
    expect(rPast).toEqual({ setup: INSTALL, asks: w, problem: null });
    expect(past.reads).toEqual([[TREE, ["o1"], askBy]]);
    expect(c1.pauses).toEqual([]);

    const c2 = clock();
    const last = [ask("o1", "selecting")];
    const late = client({
      reads: [
        snap({ setup: INSTALL, asks: w }),
        snap({ setup: STARTING, asks: w }),
        snap({ setup: READY, asks: last }),
      ],
    });
    const rLate = await runRead(late.daemons, ["o1"], c2.start + 5_000, c2.start + 300, c2);
    expect(rLate).toEqual({ setup: READY, asks: last, problem: null });
    expect(c2.pauses).toEqual([250, 50]);

    for (const [ans, problem] of [
      ["daemon gone", "daemon gone"],
      [new Error("broken"), "Error: broken"],
    ] as const) {
      const r = await runRead(client({ reads: [ans] }).daemons, ["o1"], askBy, c1.start + 500, c1);
      expect(r).toEqual({ setup: null, asks: [], problem });
    }
  });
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
