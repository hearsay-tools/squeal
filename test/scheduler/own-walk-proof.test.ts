import { mkdirSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { NO_WRITER_WALK } from "../../src/core/scheduler/proven-walks.js";
import { OWN_WALKS_TABLE } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { NodeTestProject, Policy } from "../../src/core/types/policy.js";
import type { Store } from "../../src/core/types/store.js";
import { createNodeTestAdapter } from "../../src/runners/node-test/adapter.js";
import { git } from "../hash/git-repo.js";
import { RUN_MISSING } from "../helpers/baseline.js";
import { inMethod } from "../helpers/stack-frame.js";
import { SLOW } from "./cleanup.js";
import { addWorktree, createRepo, openRepoStore } from "./repo.js";
import { openHarness } from "./vitest-harness.js";

/*
 * Row 025-49 (spec 025 D13): a start trusts a stored list its own walk here
 * returned unchanged. The node:test walk below lists `helper.mjs`, a
 * resolution candidate absent here, and stores no writing walk (`old`, as
 * releases before row 011-490 did): row 011-487's rule leaves the list
 * unproven (`no-writer-walk`) at every start, as 15 of the 53 files of
 * `research/restart-profile.md` were, and the walk returns the same list.
 */

const P = "nt";
const N = `${P}/test/n.test.mjs`;
const DEP = `${P}/test/dep.mjs`;
const HELPER = `${P}/test/helper.mjs`;
const REF: TestFileRef = { project: P, path: N } as TestFileRef;
const PROJECT: NodeTestProject = {
  name: P,
  cwd: P,
  node: process.execPath,
  argv: [],
  env: {},
  include: ["test/*.test.mjs"],
};
const LOOKUP_ONLY: Partial<Policy> = { baseline: { onStart: "lookup-only" } };

const FILES = {
  [`${P}/package.json`]: '{ "type": "module" }\n',
  [`${P}/test/package.json`]: '{ "type": "module" }\n',
  [DEP]: "export const d = 1;\n",
  [N]:
    'import assert from "node:assert/strict";\nimport { test } from "node:test";\n' +
    'import { d } from "./dep.mjs";\n\n' +
    'const mod = await import("./helper.mjs").catch(() => ({ y: 1 }));\n\n' +
    'test("y", () => assert.equal(mod.y + d, 2));\n',
};

interface Start {
  readonly walked: string[];
  readonly key: string | null;
  readonly store: Store;
}

/** A start of `root` and its close; `during` runs inside each walk, after the runner read the files. */
async function start(
  root: string,
  commonDir: string,
  policy: Partial<Policy>,
  during?: () => void,
  locked = false,
): Promise<Start> {
  const store = openRepoStore(commonDir);
  if (locked) lockedOnce(store);
  store.worktrees.upsert({
    id: worktreeIdFor(root),
    root,
    commonDir,
    isMain: root === realpathSync(join(commonDir, "..")),
    registeredAt: Date.now(),
    daemon: null,
  });
  const walked: string[] = [];
  const h = await openHarness(root, store, commonDir, {
    policy,
    allowErrors: locked,
    parts: async (context) => {
      const adapter = await createNodeTestAdapter(PROJECT, {
        root: context.root,
        note: context.note,
      });
      const closure = adapter.closure.bind(adapter);
      adapter.closure = async (testFile) => {
        walked.push(testFile.path);
        const got = await closure(testFile);
        delete (got as { imports?: unknown }).imports;
        during?.();
        return got;
      };
      return [adapter];
    },
  });
  // A start whose closure write is lost to a busy store gives up; the next start does the work.
  const started = await h.scheduler.start().then(
    () => true,
    (error: unknown) => {
      if (!locked) throw error;
      return false;
    },
  );
  if (started) await h.quiet();
  const key = h.keyOf(N);
  await h.scheduler.close();
  return { walked, key, store };
}

/** The first closure write of the start gives up as on a busy store. */
function lockedOnce(store: Store): void {
  const real = store.transaction.bind(store);
  let left = 1;
  store.transaction = ((fn: () => unknown) => {
    if (left > 0 && inMethod(new Error().stack, "storeClosures", "scheduler/revision.ts")) {
      left -= 1;
      throw Object.assign(new Error("database is locked"), { errcode: 5 });
    }
    return real(fn);
  }) as typeof store.transaction;
}

function write(root: string, files: Record<string, string>): void {
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
}

/** A repository with N committed and run once, then one lookup-only start that records its walk. */
async function recorded() {
  const repo = createRepo();
  write(repo.main, FILES);
  git(repo.main, ["add", "-A"]);
  git(repo.main, ["commit", "-qm", "main: N"]);
  const first = await start(repo.main, repo.commonDir, RUN_MISSING);
  expect(first.walked, "no stored list").toEqual([N]);
  expect(first.store.testFiles.get(REF)?.closure.paths).toContain(HELPER);
  const second = await start(repo.main, repo.commonDir, LOOKUP_ONLY);
  expect(
    second.walked,
    "unproven by row 011-487's rule: walked, the list returned unchanged",
  ).toEqual([N]);
  expect(second.key).toBe(first.key);
  expect(ownRecords(second.store)).toBe(1);
  return { repo, key: first.key };
}

function ownRecords(store: Store): number {
  const conn = connectionOf(store);
  const table = conn.get("SELECT 1 AS found FROM sqlite_master WHERE name = ?", OWN_WALKS_TABLE);
  return table === null ? 0 : conn.all(`SELECT 1 FROM ${OWN_WALKS_TABLE}`).length;
}

describe("a list this worktree's own walk returned unchanged (row 025-49)", SLOW, () => {
  it("a second no-change start walks it no more, at the same key", async () => {
    const { repo, key } = await recorded();
    for (const round of [3, 4]) {
      const again = await start(repo.main, repo.commonDir, LOOKUP_ONLY);
      expect(again.walked, `start ${round}`).toEqual([]);
      expect(again.key, `start ${round}: the key the walk gave`).toBe(key);
    }
  });

  it("creating an absent listed path forces a walk", async () => {
    const { repo } = await recorded();
    write(repo.main, { [HELPER]: "export const y = 1;\n" });
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked).toEqual([N]);
  });

  it("deleting or editing a listed path forces a walk", async () => {
    const { repo } = await recorded();
    write(repo.main, { [DEP]: "export const d = 2;\n" });
    // Run here, so the next start's lookup hits at the new key: a miss is walked by its recheck.
    expect((await start(repo.main, repo.commonDir, RUN_MISSING)).walked, "edited").toEqual([N]);
    // That walk returned the list unchanged again: recorded at the new bytes.
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked).toEqual([]);
    rmSync(join(repo.main, DEP));
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked, "deleted").toEqual([N]);
  });

  it("another worktree's equal list is walked; the walk here records it again", async () => {
    const { repo } = await recorded();
    const b = addWorktree(repo.main, repo.dir, "b");
    const fromB = await start(b, repo.commonDir, RUN_MISSING);
    expect(fromB.walked).toEqual([N]);
    expect(fromB.store.testFiles.get(REF)?.updatedBy).toBe(worktreeIdFor(b));
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked, "B's write").toEqual([N]);
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked, "A's own again").toEqual(
      [],
    );
  });

  it("another branch's different list is walked", async () => {
    const { repo } = await recorded();
    const b = addWorktree(repo.main, repo.dir, "b");
    write(b, { [N]: `${FILES[N]}await import("./other.mjs").catch(() => null);\n` });
    git(b, ["commit", "-qam", "B: other"]);
    await start(b, repo.commonDir, RUN_MISSING);
    expect(openRepoStore(repo.commonDir).testFiles.get(REF)?.closure.paths).toContain(
      `${P}/test/other.mjs`,
    );
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked).toEqual([N]);
  });

  it("a store from an earlier release, with no record, walks as before", async () => {
    const { repo } = await recorded();
    connectionOf(openRepoStore(repo.commonDir)).db.exec(`DROP TABLE ${OWN_WALKS_TABLE}`);
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked).toEqual([N]);
  });

  it("a file edit landing while the recording walk runs leaves the list walked at the next start", async () => {
    const repo = createRepo();
    write(repo.main, FILES);
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: N"]);
    await start(repo.main, repo.commonDir, RUN_MISSING);
    // The walk read the old bytes; the edit lands before the start keys and records them.
    const during = await start(repo.main, repo.commonDir, LOOKUP_ONLY, () =>
      write(repo.main, { [DEP]: "export const d = 3;\n" }),
    );
    expect(during.walked).toEqual([N]);
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked).toEqual([N]);
  });

  it("an absent path created while the recording walk runs records nothing", async () => {
    const repo = createRepo();
    write(repo.main, FILES);
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: N"]);
    await start(repo.main, repo.commonDir, RUN_MISSING);
    let once = true;
    const during = await start(repo.main, repo.commonDir, LOOKUP_ONLY, () => {
      if (once) write(repo.main, { [HELPER]: "export const y = 1;\n" });
      once = false;
    });
    expect(during.walked[0]).toBe(N);
    expect(ownRecords(during.store), "the view moved during the walk").toBe(0);
  });

  it("a closure write lost to a locked store records nothing; the next start walks and records", async () => {
    const repo = createRepo();
    write(repo.main, FILES);
    git(repo.main, ["add", "-A"]);
    git(repo.main, ["commit", "-qm", "main: N"]);
    await start(repo.main, repo.commonDir, RUN_MISSING);
    const lost = await start(repo.main, repo.commonDir, LOOKUP_ONLY, undefined, true);
    expect(lost.walked[0]).toBe(N);
    expect(ownRecords(lost.store)).toBe(0);
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked).toEqual([N]);
    expect((await start(repo.main, repo.commonDir, LOOKUP_ONLY)).walked).toEqual([]);
  });

  it("is unproven by row 011-487's rule alone (the fixture's premise)", async () => {
    const { repo } = await recorded();
    connectionOf(openRepoStore(repo.commonDir)).db.exec(`DELETE FROM ${OWN_WALKS_TABLE}`);
    const { listTrust } = await import("../../src/core/scheduler/proven-walks.js");
    const store = openRepoStore(repo.commonDir);
    const trust = listTrust({
      store,
      root: repo.main,
      worktreeId: worktreeIdFor(repo.main),
      keys: {
        cache: { hashOf: () => undefined },
        index: { key: () => null },
        startTouched: () => new Set(),
      },
    } as never);
    expect(trust(REF, store.testFiles.get(REF)?.closure.paths ?? [])).toBe(NO_WRITER_WALK);
  });
});
