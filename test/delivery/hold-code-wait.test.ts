import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { codeStorePath } from "../../src/core/code/store/open.js";
import { codeSource, withCode } from "../../src/core/delivery/code-source.js";
import { HoldingConnection } from "../../src/core/delivery/held-connection.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { Delta } from "../../src/core/types/delivery.js";
import { openContext } from "../../src/harness/shared/context.js";
import {
  type CodeRepo,
  codeRepo,
  codeState,
  codeTransition,
  fn,
  fnCheck,
  putCursor,
  putFile,
  TIERS,
  writePolicy,
} from "../code/delivery/helpers.js";
import { commonDir } from "../code/helpers.js";
import { setKey } from "../state/helpers.js";
import { fakeCommonDir, open } from "../store/helpers.js";

/*
 * Spec 021 D3 (row 021-09): a hook's delivery waits for a busy code store
 * before it takes the main store's write lock, never inside its hold. A code
 * part the code store's lock still keeps from it is not told, and the next
 * boundary tells it (row 011-288: told only once the host has it).
 */

const register = fileURLToPath(new URL("../store/child/register-ts.mjs", import.meta.url));
const holder = fileURLToPath(new URL("./child/code-holder.ts", import.meta.url));

/** How long a hook waits for the code store here, at least. */
const WAIT_MS = 1_000;
/**
 * The main store may be taken this long at a time. A hook that waits inside its hold takes it for
 * `WAIT_MS`; its own short writes took over 150 ms on a loaded CI runner (row 032-558).
 */
const TAKEN_MS = 800;
const SELECT = fnCheck("selectTier");

interface Probes {
  readonly free: number;
  readonly longestMs: number;
}

/**
 * The daemon of `code-holder.ts`, which holds the code store for `hold` ms, or until `end`
 * (`told`). `end` resolves with its probes once it committed.
 */
async function holdCode(
  dir: string,
  hold: number | "told",
  mode: "init" | "" = "",
): Promise<{ end: () => Promise<Probes> }> {
  const child = spawn(
    process.execPath,
    [
      "--disable-warning=ExperimentalWarning",
      "--import",
      register,
      holder,
      codeStorePath(dir),
      storePaths(dir).database,
      String(hold),
      mode,
    ],
    { stdio: ["pipe", "pipe", "inherit"] },
  );
  let out = "";
  const done = new Promise<Probes>((resolve, reject) => {
    child.on("error", reject);
    child.on("close", (code) => {
      if (code !== 0) reject(new Error(`code-holder exited ${code}: ${out}`));
      else resolve(JSON.parse(out.trim().split("\n").at(-1) ?? "") as Probes);
    });
  });
  await new Promise<void>((resolve) => {
    child.stdout.setEncoding("utf8").on("data", (chunk: string) => {
      out += chunk;
      if (out.includes("held\n")) resolve();
    });
  });
  return {
    end: () => {
      child.stdin.end();
      return done;
    },
  };
}

/** A repository whose consumer registered with `selectTier` at 18, then saw it go to 23. */
async function owedCodeNews(): Promise<CodeRepo> {
  const repo = codeRepo();
  const wt = worktreeIdFor(repo.root);
  setKey(open(repo.dir), "k1", { worktreeId: wt });
  const count = (cc: number) => {
    putFile(repo.store, wt, TIERS, [fn("selectTier", cc, 120)]);
    repo.store.states.upsertMany([codeState(wt, SELECT, cc)]);
    putCursor(repo.store, wt);
  };
  count(18);
  await hook(repo, 10_000, (context) => context.delivery.register(context.consumer));
  count(23);
  repo.store.transitions.append([
    codeTransition(wt, SELECT, "pass-to-fail", { from: 18, to: 23, at: Date.now() }),
  ]);
  return repo;
}

/** Where a hook runs: the git common dir and the worktree root. */
type Repo = Pick<CodeRepo, "dir" | "root">;

/** One hook process: its context, `fn`, then the hand-off's commit. */
async function hook<T>(
  repo: Repo,
  busyTimeoutMs: number,
  fn: (context: NonNullable<ReturnType<typeof openContext>>) => Promise<T>,
): Promise<T> {
  const context = openContext(
    { session_id: "s1" },
    { root: repo.root, commonDir: repo.dir },
    { busyTimeoutMs, prepare: true },
  );
  if (context === null) throw new Error("no context");
  try {
    const result = await fn(context);
    context.prepared?.commit();
    return result;
  } finally {
    context.close();
  }
}

const boundary = (repo: Repo, busyTimeoutMs: number): Promise<Delta | null> =>
  hook(repo, busyTimeoutMs, (context) => context.delivery.onToolBoundary(context.consumer));

// Each starts a process and waits out a bound of a second or two; on a busy machine that is
// more than Vitest's 5 s. What is measured has limits of its own.
const HANG = { timeout: 60_000 };

describe("a hook beside a daemon that holds the code store (spec 021 D3)", HANG, () => {
  it("waits for the code store holding no store lock, then tells its code news", async () => {
    const repo = await owedCodeNews();
    const daemon = await holdCode(repo.dir, 2 * WAIT_MS);
    const started = performance.now();
    const delta = await boundary(repo, 10_000);
    const waited = performance.now() - started;
    const probes = await daemon.end();
    expect(probes.longestMs).toBeLessThan(TAKEN_MS);
    expect(probes.free).toBeGreaterThan(0);
    // It told the code part, which it could write only after the daemon committed.
    expect(waited).toBeGreaterThanOrEqual(WAIT_MS);
    expect(delta?.code?.entries.map((e) => e.check.qualifiedName)).toEqual(["selectTier"]);
  });

  it("past its bound, tells no code part, holds no store lock, and the next boundary tells it", async () => {
    const repo = await owedCodeNews();
    const daemon = await holdCode(repo.dir, "told");
    const delta = await boundary(repo, WAIT_MS);
    expect(delta?.code ?? null).toBeNull();
    const probes = await daemon.end();
    expect(probes.longestMs).toBeLessThan(TAKEN_MS);
    const later = await boundary(repo, 300);
    expect(later?.code?.entries.map((e) => e.check.qualifiedName)).toEqual(["selectTier"]);
  });

  it("waits for a daemon that initializes a new code store holding no store lock (review 0.1.434, B5)", async () => {
    const dir = commonDir();
    const repo = { dir, root: dirname(dir) };
    writePolicy(repo.root, { enabled: true });
    open(dir);
    await hook(repo, 10_000, (context) => context.delivery.register(context.consumer));
    const daemon = await holdCode(dir, "told", "init");
    const delta = await boundary(repo, WAIT_MS);
    expect(delta?.code ?? null).toBeNull();
    const probes = await daemon.end();
    expect(probes.longestMs).toBeLessThan(TAKEN_MS);
    expect(probes.free).toBeGreaterThan(0);
  });
});

/** A main store on a `HoldingConnection`, held as a delivery holds it. */
function mainHold() {
  let connection: HoldingConnection | null = null;
  const store = openStore(fakeCommonDir(), {
    connection: (db) => {
      connection = new HoldingConnection(db);
      return connection;
    },
  });
  if (isStoreOpenFailure(store) || connection === null) throw new Error("open failed");
  const held = (connection as HoldingConnection).hold();
  return {
    end: () => {
      held?.rollback();
      store.close();
    },
  };
}

describe("opening a code store a daemon still initializes, inside a main hold (review 0.1.434, B5)", () => {
  it.each([
    ["switches it into WAL", "delete"],
    ["migrates it from schema 0", "wal"],
  ])("never waits where the open %s, and opens it once nothing is held", (_, journal) => {
    const dir = commonDir();
    const root = dirname(dir);
    writePolicy(root, { enabled: true });
    mkdirSync(dirname(codeStorePath(dir)), { recursive: true });
    const daemon = new DatabaseSync(codeStorePath(dir));
    daemon.exec(`PRAGMA journal_mode = ${journal}`);
    daemon.exec("BEGIN IMMEDIATE");
    daemon.exec("CREATE TABLE initializing (x)");
    const source = codeSource(dir, root, { busyTimeoutMs: 3_000, holding: true });
    const main = mainHold();
    const started = performance.now();
    // A wait would be the 3 s busy timeout, holding the main store's lock all along.
    expect(withCode(source, () => "opened")).toBeNull();
    expect(performance.now() - started).toBeLessThan(1_500);
    main.end();
    daemon.exec("COMMIT");
    daemon.close();
    expect(withCode(source, () => "opened")).toBe("opened");
  });
});
