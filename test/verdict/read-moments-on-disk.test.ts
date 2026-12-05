import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { DORMANT_TEXT } from "../../src/core/runner-host/remote/daemon-lane.js";
import { writeRemoteSummary } from "../../src/core/status/remote-status.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { A, B, NOW, repoWith } from "../cli/status-wait-fixture.js";

/*
 * Row 025-47 (findings `research/status-wait-cpu.md`, options A and B): a
 * pending named wait whose named test files exist on disk reads no state of
 * the whole worktree in any read. Before the row, each read built the whole
 * status header (every known state) once per named test-file path, to ask
 * whether it is a test file Squeal does not run. `read-moments.test.ts`
 * never wrote its named files, so it never reached that header.
 */

const recorder = vi.hoisted(() => ({
  reads: [] as string[][],
  current: [] as string[],
  patched: new WeakSet<object>(),
}));

function wrapStore(store: Store): Store {
  if (recorder.patched.has(store)) return store;
  recorder.patched.add(store);
  const list = store.knownStates.list.bind(store.knownStates);
  store.knownStates.list = (worktreeId, files) => {
    recorder.current.push(files === undefined ? "whole" : `files:${files.length}`);
    return list(worktreeId, files);
  };
  return store;
}

vi.mock("../../src/core/status/open.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/status/open.js")>();
  return {
    ...actual,
    withStatusStore: ((cwd, options, fn) => {
      const bucket: string[] = [];
      recorder.current = bucket;
      recorder.reads.push(bucket);
      return actual.withStatusStore(cwd, options, (context) =>
        fn({ ...context, store: wrapStore(context.store) }),
      );
    }) as typeof actual.withStatusStore,
  };
});

const synced = (): DaemonSync => ({
  current: (): SyncState => ({
    state: "synced",
    revision: 4 as RevisionNumber,
    incarnation: null,
  }),
  stop: () => {},
});

const NEW = "src/new.test.ts";

function onDisk(root: string, paths: readonly string[]) {
  for (const path of paths) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), "test('x', () => {});\n");
  }
}

const wait = (root: string, paths: readonly string[]) =>
  waitForNamed(root as never, paths, {
    timeoutMs: 60,
    pollMs: 5,
    settleMs: 0,
    now: () => NOW,
    sync: synced,
    promote: () => {},
    ask: async () => [],
  });

describe("a pending named wait reads no whole-worktree states (row 025-47)", () => {
  it("listed and new unlisted test files on disk: no read lists every state", async () => {
    const { repo } = repoWith([A], [B]);
    onDisk(repo.main, [A, B, NEW]);
    recorder.reads = [];

    const got = await wait(repo.main, [A, B, NEW]);

    if (got.outcome === "unavailable") throw new Error("unavailable");
    expect(got.outcome, "A stays queued").toBe("timeout");
    expect(recorder.reads.length).toBeGreaterThan(1);
    expect(recorder.reads.flat()).not.toContain("whole");
    // The new file is still read as a new test file the daemon has not listed.
    expect(got.selection.paths.find((p) => p.path === NEW)?.kind).toBe("pending-discovery");
    expect(got.selection.paths.filter((p) => p.kind === "test-file")).toHaveLength(2);
  });

  it("a test file on disk while the remote is dormant: no read lists every state", async () => {
    const { repo, store } = repoWith([]);
    writeRemoteSummary(store, repo.mainId, `agent37 ${DORMANT_TEXT}`);
    onDisk(repo.main, [NEW]);
    recorder.reads = [];

    const got = await wait(repo.main, [NEW]);

    if (got.outcome === "unavailable") throw new Error("unavailable");
    expect(recorder.reads.length).toBeGreaterThan(0);
    expect(recorder.reads.flat()).not.toContain("whole");
    expect(got.selection.paths.map((p) => p.kind)).toEqual(["pending-discovery"]);
  });
});
