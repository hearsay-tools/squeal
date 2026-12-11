import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { assembleClosure } from "../../src/core/keys/closure.js";
import { listTrust, NO_WRITER_WALK } from "../../src/core/scheduler/proven-walks.js";
import { walkViews } from "../../src/core/scheduler/walk-view.js";
import { OWN_WALKS_TABLE, ownWalks, writeOwnWalks } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import type { RelativePath } from "../../src/core/types/common.js";
import type { CheckKey, TestFileRef } from "../../src/core/types/keys.js";
import type { Store } from "../../src/core/types/store.js";
import { createRepo, openRepoStore } from "./repo.js";

/*
 * Row 025-49 (spec 025 D13): the rule over this worktree's record of a list
 * its own walk returned unchanged (`provenHere` in `proven-walks.ts`), read
 * through `listTrust` with a stat cache and an index standing in for the keys.
 */

const REF = { project: "p", path: "test/t.test.ts" } as TestFileRef;
/** Two absent paths: creating one leaves the list naming an absent path, unproven by row 011-487. */
const LIST = ["src/a.ts", "src/gone.ts", "src/gone2.ts", "test/t.test.ts"] as RelativePath[];
const K = "k-walk" as CheckKey;

function setUp() {
  const repo = createRepo();
  mkdirSync(join(repo.main, "src"), { recursive: true });
  writeFileSync(join(repo.main, "src/a.ts"), "export const a = 1;\n");
  const store = openRepoStore(repo.commonDir);
  for (const id of ["A", "B"]) {
    store.worktrees.upsert({
      id: id as never,
      root: join(repo.dir, id),
      commonDir: repo.commonDir,
      isMain: false,
      registeredAt: 0 as never,
      daemon: null,
    });
  }
  const hashes = new Map<string, string | null>([
    ["src/a.ts", "h-a"],
    ["test/t.test.ts", "h-t"],
  ]);
  const state = {
    environment: "env-1",
    installed: "fp-1" as string | undefined,
    key: null as CheckKey | null,
  };
  const keys = {
    installedOf: () => state.installed,
    startTouched: () => new Set<RelativePath>(),
    cache: { hashOf: (path: RelativePath) => hashes.get(path) },
    index: {
      environment: () => state.environment,
      key: () => state.key,
    },
  };
  const context = { store, root: repo.main, keys, worktreeId: "A" } as never;
  const put = (by: string, paths = LIST) =>
    store.testFiles.put({
      testFile: REF,
      closure: assembleClosure({ testFile: REF, paths }, []),
      updatedAt: 1 as never,
      updatedBy: by as never,
    });
  const record = (worktreeId = "A", view = walkViews(context)(REF, LIST) as string) =>
    store.transaction(() =>
      writeOwnWalks(
        connectionOf(store),
        worktreeId,
        [{ testFile: REF, key: K, view }],
        [],
        2 as never,
      ),
    );
  const trust = () => listTrust(context)(REF, store.testFiles.get(REF)?.closure.paths ?? []);
  return { repo, store, hashes, state, put, record, trust };
}

function rows(store: Store): number {
  return connectionOf(store).all(`SELECT 1 FROM ${OWN_WALKS_TABLE}`).length;
}

describe("this worktree's own walk proves its list (row 025-49)", () => {
  it("proves the list before the key is assembled and at the record's key; not at another key", () => {
    const { put, record, trust, state } = setUp();
    put("A");
    expect(trust(), "a list naming an absent path, no writing walk").toBe(NO_WRITER_WALK);
    record();
    expect(trust(), "the start's first lookup, no key yet").toBeNull();
    state.key = K;
    expect(trust()).toBeNull();
    state.key = "k-other" as CheckKey;
    expect(trust(), "the key moved since the walk").toBe(NO_WRITER_WALK);
  });

  it("a moved environment, an edited, created or deleted listed path each leave it unproven", () => {
    const { put, record, trust, state, hashes, repo } = setUp();
    put("A");
    record();
    state.environment = "env-2";
    expect(trust(), "environment").toBe(NO_WRITER_WALK);
    state.environment = "env-1";
    hashes.set("src/a.ts", "h-a2");
    expect(trust(), "edited").toBe(NO_WRITER_WALK);
    hashes.set("src/a.ts", null);
    expect(trust(), "deleted").toBe(NO_WRITER_WALK);
    hashes.set("src/a.ts", "h-a");
    expect(trust()).toBeNull();
    writeFileSync(join(repo.main, "src/gone.ts"), "export {};\n");
    expect(trust(), "created, not hashed yet: no view").toBe(NO_WRITER_WALK);
    hashes.set("src/gone.ts", "h-g");
    expect(trust(), "created and hashed").toBe(NO_WRITER_WALK);
  });

  it("a moved installed fingerprint, or none read yet, leaves it unproven (review 0.1.785 B1)", () => {
    const { put, record, trust, state } = setUp();
    put("A");
    record();
    state.installed = "fp-2";
    expect(trust(), "another install, the environment unchanged").toBe(NO_WRITER_WALK);
    state.installed = undefined;
    expect(trust(), "no install read yet: no view").toBe(NO_WRITER_WALK);
    state.installed = "fp-1";
    expect(trust()).toBeNull();
  });

  it("a record made by the earlier view, without the installed fingerprint, proves nothing", () => {
    const { put, record, trust, hashes } = setUp();
    put("A");
    // The 0.1.785 view: the environment hash, then each listed path's hash or absence.
    const earlier = createHash("sha256").update("env-1\0");
    for (const path of LIST) earlier.update(`${path}\0${hashes.get(path) ?? "-"}\n`);
    record("A", earlier.digest("base64"));
    expect(trust()).toBe(NO_WRITER_WALK);
  });

  it("another worktree's write of the row, equal or not, is proven only by row 011-487's rule", () => {
    const { put, record, trust } = setUp();
    put("A");
    record();
    put("B");
    expect(trust(), "equal list, B's write").toBe(NO_WRITER_WALK);
    put("A", [...LIST, "src/more.ts" as RelativePath]);
    expect(trust(), "A's write of another list").toBe(NO_WRITER_WALK);
    put("A");
    expect(trust(), "A's own list again").toBeNull();
  });

  it("another worktree's record proves nothing here", () => {
    const { put, record, trust } = setUp();
    put("B");
    record("B");
    expect(trust()).toBe(NO_WRITER_WALK);
  });

  it("a rolled-back write records nothing; a removed worktree's records go with the next write", () => {
    const { store, put, record, trust } = setUp();
    put("A");
    expect(() =>
      store.transaction(() => {
        record();
        throw Object.assign(new Error("database is locked"), { errcode: 5 });
      }),
    ).toThrow(/database is locked/);
    expect(ownWalks(store, "A")(REF)).toBeUndefined();
    expect(trust()).toBe(NO_WRITER_WALK);
    record("gone");
    expect(rows(store)).toBe(1);
    record();
    expect(rows(store), "the record of a worktree no longer registered").toBe(1);
    expect(trust()).toBeNull();
  });
});
