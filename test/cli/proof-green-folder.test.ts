import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { withGreenDaemon } from "../../src/cli/proof-green.js";
import type { AtDaemons } from "../../src/cli/status-at-daemons.js";
import { storedReason } from "../../src/core/daemon/at-asks.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import type { CommitAskState, CommitRefusal } from "../../src/core/types/commit-ask.js";
import {
  type AbsolutePath,
  type EpochMs,
  PAYLOAD_SCHEMA_VERSION,
  type RelativePath,
  type RevisionNumber,
} from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import { fixture, git, ref } from "../commit/at-keys-fixture.js";
import { result } from "../store/helpers.js";
import { withStore } from "./status-at-kit.js";

/*
 * Row 023-108 (issue #282; spec 023 D4.9, D7.6, rows 023-64, 023-70): the
 * proof's green side applies the commit daemon's folder rule before it
 * asks. A file whose stored closure lists a folder the commit tracks, and
 * whose names in the commit worktree equal the commit's, is asked of the
 * daemon instead of reading `needs <folder>/`. A folder with one more name
 * there still reads `needs <folder>/`. An admitted folder reader holds only
 * the commit worktree's result (`ownOnly`): another worktree's pass stored
 * at its key before the call is not read as green; the daemon is asked,
 * and its answer counts. A missing closure, a result the wait does not
 * bring, and a reader of tracked files only read as before.
 */

const LISTS = ref("test/lists.test.ts");
const PLAIN = ref("test/plain.test.ts");
const FOLDER = "test/fixtures/" as RelativePath;
const REASON = storedReason(FOLDER);
const CALLER = "wt-caller";

const keyOf = (r: TestFileRef): CheckKey => `key-${r.path}`;

interface Stored {
  readonly ref: TestFileRef;
  readonly by: "commit" | "caller";
  readonly outcome?: "pass" | "fail";
}

interface Case {
  /** A name the commit does not track, in the commit worktree's folder. */
  readonly extra?: string;
  /** Results at the keys before the call. */
  readonly before?: readonly Stored[];
  /** Results the daemon's wait stores. */
  readonly during?: readonly Stored[];
  /** Whether `LISTS`'s closure is stored (default true). */
  readonly closure?: boolean;
  /** The daemon's refusals of the ask, as `at-asks.ts` gives them. */
  readonly refused?: readonly CommitRefusal[];
}

/** A green side of `LISTS` (lists `test/fixtures/`) and `PLAIN` on a stand-in commit daemon. */
async function green(c: Case) {
  const f = fixture({
    "squeal.config.json": "{}\n",
    "test/fixtures/a.json": "{}\n",
    "test/fixtures/b.json": "{}\n",
    [LISTS.path]: "// lists\n",
    [PLAIN.path]: "// plain\n",
  });
  const head = git(f.root, "rev-parse", "HEAD").trim();
  // The commit worktree: the folder as the commit tracks it, plus `extra`.
  const tree = realpathSync(mkdtempSync(join(tmpdir(), "sq-green-folder-"))) as AbsolutePath;
  onTestFinished(() => rmSync(tree, { recursive: true, force: true }));
  mkdirSync(join(tree, FOLDER), { recursive: true });
  for (const name of ["a.json", "b.json", ...(c.extra === undefined ? [] : [c.extra])]) {
    writeFileSync(join(tree, FOLDER, name), "{}\n");
  }
  const treeId = idOf(tree);
  const store = (rows: readonly Stored[]) =>
    withStore(f, (s) => {
      s.results.putMany(
        rows.map(({ ref: r, by, outcome }, n) =>
          result({ kind: "test", project: r.project, testPath: r.path, fullName: "t" }, keyOf(r), {
            outcome: outcome ?? "pass",
            worktreeId: by === "commit" ? treeId : CALLER,
            runId: `run-${by}-${n}`,
          }),
        ),
      );
    });
  withStore(f, (s) => {
    s.testFileKeys.upsertMany(
      [LISTS, PLAIN].map((testFile) => ({
        worktreeId: treeId,
        testFile,
        key: keyOf(testFile),
        revision: 1 as RevisionNumber,
        pending: null,
      })),
    );
    const closures: [TestFileRef, RelativePath[]][] = [[PLAIN, [PLAIN.path]]];
    if (c.closure !== false) closures.push([LISTS, [LISTS.path, FOLDER]]);
    for (const [testFile, paths] of closures) {
      s.testFiles.put({
        testFile,
        closure: {
          testFile,
          paths,
          complete: false,
          method: "static imports plus declared inputs",
        },
        updatedAt: 1 as EpochMs,
        updatedBy: treeId,
      });
    }
  });
  store(c.before ?? []);
  let owner = "";
  let named: readonly string[] | null = null;
  const daemons = {
    commit: async () => tree,
    commitAsk: async (_tree: AbsolutePath, ask: { owner: string; named: readonly string[] }) => {
      owner = ask.owner;
      named = ask.named;
      return null;
    },
    commitRead: async () => {
      const refused = new Set((c.refused ?? []).map((r) => testFileId(r.ref)));
      const own: CommitAskState = {
        owner,
        phase: "queued",
        files: [LISTS, PLAIN].filter(
          (r) => named?.includes(r.path) === true && !refused.has(testFileId(r)),
        ),
        readers: {},
        problems: [],
        ...(c.refused === undefined ? {} : { refused: [...c.refused] }),
        ...(named?.includes(LISTS.path) === true && !refused.has(testFileId(LISTS))
          ? { ownOnly: [{ ref: LISTS, reason: REASON }] }
          : {}),
      };
      return {
        schemaVersion: PAYLOAD_SCHEMA_VERSION,
        ok: true,
        type: "commit-read" as const,
        setup: { phase: "ready" as const },
        asks: owner === "" ? [] : [own],
      };
    },
    wait: async () => {
      store(c.during ?? []);
      return null;
    },
  } as unknown as AtDaemons;
  const answer = await withGreenDaemon(
    {
      root: f.root,
      head,
      files: [LISTS, PLAIN],
      named: new Set([LISTS.path, PLAIN.path]),
      daemons,
      commit: { root: f.root, commit: head, environment: {}, note: () => {} },
      deadline: performance.now() + 60_000,
    },
    async (open) => {
      await open.admit([LISTS, PLAIN]);
      await open.run([LISTS, PLAIN]);
    },
  );
  return {
    side: (r: TestFileRef) => answer.files.get(testFileId(r)),
    asked: () => named,
  };
}

describe("the proof's green side admits a folder the commit tracks (row 023-108, gh-282)", () => {
  it("asks the daemon for a file that lists a folder whose names equal the commit's, and reads its run", async () => {
    const g = await green({ during: [{ ref: LISTS, by: "commit" }] });
    expect(g.asked()).toContain(LISTS.path);
    expect(g.side(LISTS)).toMatchObject({ end: { end: "pass" }, from: "run", runs: 1 });
  });

  it("reads the commit worktree's own stored pass of an admitted folder reader, with no ask of it", async () => {
    const g = await green({ before: [{ ref: LISTS, by: "commit" }] });
    expect(g.asked() ?? []).not.toContain(LISTS.path);
    expect(g.side(LISTS)).toMatchObject({ end: { end: "pass" }, from: "store", runs: 0 });
  });

  it("reads needs <folder>/ when the commit worktree lists one name more, and asks nothing for it", async () => {
    const g = await green({ extra: "extra.log", during: [{ ref: LISTS, by: "commit" }] });
    expect(g.asked() ?? []).not.toContain(LISTS.path);
    expect(g.side(LISTS)).toMatchObject({
      end: { end: "unknown", reason: `needs ${FOLDER}` },
      from: null,
      runs: 0,
    });
  });

  it("asks the daemon, and does not read green, when only another worktree stored a pass for an admitted folder reader", async () => {
    const g = await green({
      before: [{ ref: LISTS, by: "caller" }],
      refused: [{ ref: LISTS, reason: REASON }],
    });
    expect(g.asked()).toContain(LISTS.path);
    expect(g.side(LISTS)).toMatchObject({
      end: { end: "unknown", reason: REASON },
      from: null,
      runs: 0,
    });
  });

  it("reads a result the wait does not bring as a plain reader's", async () => {
    const g = await green({});
    expect(g.asked()).toEqual([LISTS.path, PLAIN.path]);
    const lists = g.side(LISTS);
    expect(lists).toMatchObject({ from: null, runs: 0 });
    expect(lists).toEqual(g.side(PLAIN));
  });

  it("reads a missing closure as before", async () => {
    const g = await green({ closure: false, during: [{ ref: PLAIN, by: "commit" }] });
    expect(g.side(LISTS)).toMatchObject({ end: { end: "unknown" }, from: null, runs: 0 });
    expect(g.side(LISTS)?.end).not.toMatchObject({ reason: `needs ${FOLDER}` });
  });

  it("reads another worktree's stored pass of a reader of tracked files only as before", async () => {
    const g = await green({ before: [{ ref: PLAIN, by: "caller" }] });
    expect(g.asked() ?? []).not.toContain(PLAIN.path);
    expect(g.side(PLAIN)).toMatchObject({ end: { end: "pass" }, from: "store", runs: 0 });
  });
});
