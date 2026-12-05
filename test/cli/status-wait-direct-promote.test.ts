import { describe, expect, it } from "vitest";
import { printNamed } from "../../src/cli/named-print.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { type NamedWaitOptions, waitForNamed } from "../../src/cli/status-wait-paths.js";
import { DIRECT_PROMOTE_CAP, SOURCE_PROMOTE_CAP } from "../../src/cli/wait/named.js";
import { directPromotion } from "../../src/cli/wait/promotion.js";
import { writeImportGraph } from "../../src/core/store/import-edges.js";
import { connectionOf } from "../../src/core/store/store.js";
import type {
  AbsolutePath,
  EpochMs,
  RelativePath,
  RevisionNumber,
} from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { A, NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Rows 011-446 and 011-445 (gh-338): past `SOURCE_PROMOTE_CAP`, a named wait
 * on a source path still promotes the selected files that directly import it
 * (as the stored import graph splits them, row 021-30), at most
 * `DIRECT_PROMOTE_CAP`, and wakes catch-up for the rest; at its deadline,
 * the selected files it did not move up say so, with the count and the
 * limit, in text and JSON.
 */

const SOURCE = "src/foo.ts";
const OTHER = "src/bar.ts";
const files = (prefix: string, n: number) =>
  Array.from({ length: n }, (_, i) => `src/${prefix}${i}.test.ts`);

interface Sent {
  readonly files: string[];
  readonly wakeCatchUp: boolean;
  readonly selected: number | undefined;
}

/**
 * Walks stored at each file's current key: each of `direct` imports its
 * source itself, each of `through` imports it through a helper.
 */
function storeWalks(
  store: Store,
  worktreeId: string,
  direct: ReadonlyMap<string, string>,
  through: ReadonlyMap<string, string>,
) {
  const rows = store.testFileKeys.list(worktreeId as never);
  const keyOf = (path: string) => rows.find((r) => r.testFile.path === path)?.key as CheckKey;
  const walk = (path: string, source: string, own: boolean) =>
    own
      ? [
          { path, sha1: "t", static: [source], dynamic: [] },
          { path: source, sha1: "s", static: [], dynamic: [] },
        ]
      : [
          { path, sha1: "t", static: ["src/helper.ts"], dynamic: [] },
          { path: "src/helper.ts", sha1: "h", static: [source], dynamic: [] },
          { path: source, sha1: "s", static: [], dynamic: [] },
        ];
  const walks = [
    ...[...direct].map(([path, source]) => [path, walk(path, source, true)] as const),
    ...[...through].map(([path, source]) => [path, walk(path, source, false)] as const),
  ];
  const conn = connectionOf(store);
  conn.transaction(() =>
    writeImportGraph(conn, {
      now: NOW as EpochMs,
      walks: walks.map(([path, imports]) => ({
        testFile: ref(path),
        key: keyOf(path),
        environment: "env" as never,
        imports: imports as never,
      })),
      environments: [],
    }),
  );
}

/** A synced daemon whose answer names each source's readers. */
function options(readers: ReadonlyMap<string, readonly string[]>, sent: Sent[]): NamedWaitOptions {
  const current: SyncState = {
    state: "synced",
    revision: 4 as RevisionNumber,
    incarnation: null,
    readers: new Map([...readers].map(([path, r]) => [path as RelativePath, r.map(ref)])),
  };
  return {
    timeoutMs: 300,
    pollMs: 20,
    settleMs: 100,
    now: () => NOW as EpochMs,
    sync: (): DaemonSync => ({ current: () => current, stop: () => {} }),
    promote: (_root, promoted: readonly TestFileRef[], _within, opts) =>
      sent.push({
        files: promoted.map((f) => f.path),
        wakeCatchUp: opts?.wakeCatchUp === true,
        selected: opts?.selected,
      }),
  };
}

/** A worktree whose `direct` files import `SOURCE` and `through` files reach it through a helper. */
function worktree(direct: readonly string[], through: readonly string[], own: string[] = []) {
  const { repo, store } = repoWith([...own, ...direct, ...through]);
  storeWalks(
    store,
    repo.mainId,
    new Map(direct.map((p) => [p, SOURCE])),
    new Map(through.map((p) => [p, SOURCE])),
  );
  return { root: repo.main as AbsolutePath, readers: new Map([[SOURCE, [...direct, ...through]]]) };
}

describe("past the cap, a source path's direct importers are still promoted (011-446)", () => {
  it("promotes the own file and the 12 direct importers, not the 50 readers through a helper", async () => {
    const direct = files("d", 12);
    const { root, readers } = worktree(direct, files("t", 50), [A]);
    const sent: Sent[] = [];

    await waitForNamed(root, [A, SOURCE], options(readers, sent));

    expect(sent).toHaveLength(1);
    expect(sent[0]?.files[0]).toBe(A);
    expect(sent[0]?.files.slice(1).sort()).toEqual([...direct].sort());
    expect(sent[0]?.wakeCatchUp).toBe(true);
    expect(sent[0]?.selected).toBe(63);
  });

  it(`bounds the direct importers at ${DIRECT_PROMOTE_CAP}`, async () => {
    const direct = files("d", DIRECT_PROMOTE_CAP + 20);
    const { root, readers } = worktree(direct, []);
    const sent: Sent[] = [];

    await waitForNamed(root, [SOURCE], options(readers, sent));

    expect(sent[0]?.files).toHaveLength(DIRECT_PROMOTE_CAP);
    expect(new Set(sent[0]?.files).size).toBe(DIRECT_PROMOTE_CAP);
    expect(sent[0]?.wakeCatchUp).toBe(true);
  });

  it("under the cap nothing changes: every selected file, no wake", async () => {
    const direct = files("d", 5);
    const through = files("t", 10);
    const { root, readers } = worktree(direct, through);
    const sent: Sent[] = [];

    await waitForNamed(root, [SOURCE], options(readers, sent));

    expect(sent[0]?.files.sort()).toEqual([...direct, ...through].sort());
    expect(sent[0]?.wakeCatchUp).toBe(false);
    expect(sent[0]?.selected).toBe(15);
  });

  it("with no walk stored, past the cap promotes only the own files, as before", async () => {
    const readers = files("r", SOURCE_PROMOTE_CAP + 1);
    const { repo } = repoWith(readers);
    const sent: Sent[] = [];

    await waitForNamed(
      repo.main as AbsolutePath,
      [SOURCE],
      options(new Map([[SOURCE, readers]]), sent),
    );

    expect(sent).toEqual([{ files: [], wakeCatchUp: true, selected: SOURCE_PROMOTE_CAP + 1 }]);
  });

  it("takes each source's importers in turn, so a widely read source leaves room for the others", () => {
    const wide = files("w", 10).map(ref);
    const narrow = files("n", 2).map(ref);
    const importers = (source: RelativePath) => (source === SOURCE ? wide : narrow);
    const taken = directPromotion(
      [SOURCE, OTHER] as RelativePath[],
      [...wide, ...narrow],
      importers,
      5,
    );
    expect(taken.map((f) => f.path)).toEqual([
      "src/w0.test.ts",
      "src/n0.test.ts",
      "src/w1.test.ts",
      "src/n1.test.ts",
      "src/w2.test.ts",
    ]);
  });

  it("promotes only selected files: an importer outside the selection is left out", () => {
    const importers = () => [ref("src/x.test.ts"), ref("src/y.test.ts")];
    const taken = directPromotion([SOURCE] as RelativePath[], [ref("src/y.test.ts")], importers, 5);
    expect(taken.map((f) => f.path)).toEqual(["src/y.test.ts"]);
  });
});

/*
 * Row 011-491 (gh-353, `research/issue-353-recurrence.md` "What fits the
 * approved scope" 2): past the cap, a direct importer that already has a
 * current result takes no place under `DIRECT_PROMOTE_CAP`, so the readers
 * still without one all move up.
 */
describe("past the cap, only direct importers without a current result count (011-491)", () => {
  it("60 direct importers, 55 current and 5 queued: all 5 promoted", async () => {
    const current = files("c", 55);
    const queued = files("q", 5);
    const { repo, store } = repoWith(queued, current);
    const direct = [...current, ...queued];
    storeWalks(store, repo.mainId, new Map(direct.map((p) => [p, SOURCE])), new Map());
    const sent: Sent[] = [];

    await waitForNamed(
      repo.main as AbsolutePath,
      [SOURCE],
      options(new Map([[SOURCE, direct]]), sent),
    );

    expect(sent).toHaveLength(1);
    expect(sent[0]?.files.sort()).toEqual([...queued].sort());
    expect(sent[0]?.wakeCatchUp).toBe(true);
    expect(sent[0]?.selected).toBe(60);
  });
});

describe("at the deadline, the files the cap left out say they were not moved up (011-445)", () => {
  async function capped() {
    const direct = files("d", 3);
    const through = files("t", 55);
    const { root, readers } = worktree(direct, through);
    const wait = await waitForNamed(root, [SOURCE], options(readers, []));
    if (wait.outcome === "unavailable") throw new Error("unavailable");
    return { wait, through };
  }

  it("names them in text with the count and the limit", async () => {
    const { wait } = await capped();
    expect(wait.outcome).toBe("timeout");

    const text = namedText(wait, NOW as EpochMs);

    expect(text).toContain(
      "Not moved up (55): the change selects 58 test files, over the limit of 50; " +
        "Squeal moved up the named test files and 3 direct importers of the named source paths " +
        "and runs these in queue order: src/t0.test.ts, src/t1.test.ts,",
    );
    expect(text).toContain("and 45 more");
  });

  it("names them in JSON under `promotion`", async () => {
    const { wait, through } = await capped();
    let out = "";
    const io = { stdout: (t: string) => (out += t), stderr: () => {}, env: {} };

    expect(await printNamed(Promise.resolve(wait), { json: true }, io, () => NOW as EpochMs)).toBe(
      3,
    );

    const promotion = JSON.parse(out).selection.promotion;
    expect(promotion).toMatchObject({
      selected: 58,
      limit: 50,
      capped: true,
      movedUp: 3,
      directImporters: 3,
    });
    expect(promotion.notMovedUp.map((f: TestFileRef) => f.path).sort()).toEqual(through.sort());
  });

  it("under the cap there is no promotion field and no line", async () => {
    const { root, readers } = worktree(files("d", 2), files("t", 3));
    const wait = await waitForNamed(root, [SOURCE], options(readers, []));
    if (wait.outcome === "unavailable") throw new Error("unavailable");

    expect(wait.promotion).toBeUndefined();
    expect(namedText(wait, NOW as EpochMs)).not.toContain("Not moved up");
  });
});
