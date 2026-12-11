import { describeEnvironment } from "../../../src/core/keys/environment-descriptor.js";
import { KEY_FORMAT_VERSION } from "../../../src/core/keys/key-format.js";
import { writeCoveredFiles } from "../../../src/core/store/covered-files.js";
import { recordWorktreeEnvironments } from "../../../src/core/store/environments.js";
import { writeImportGraph } from "../../../src/core/store/import-edges.js";
import { writeListPackages } from "../../../src/core/store/list-packages.js";
import { walkHash, writeOwnWalks } from "../../../src/core/store/list-walks.js";
import { writeListingViews } from "../../../src/core/store/listing-views.js";
import { connectionOf } from "../../../src/core/store/store.js";
import type { RelativePath } from "../../../src/core/types/common.js";
import { at, ENV_HASH, KEY, PROJECT, TEST_FILE, WORKTREE } from "./fixture.js";
import type { OpenedStores } from "./stores.js";

/* Row 032-03: the `store.sqlite` tables a first write makes, each through its real writer. */

export function writeLazyRows({ store }: OpenedStores): void {
  const conn = connectionOf(store);
  recordWorktreeEnvironments(store, WORKTREE, [environment(PROJECT, ENV_HASH)], at(11));
  const imports = [
    { path: TEST_FILE.path, sha1: "s1", static: ["src/ledger.ts"], dynamic: [] },
    { path: "src/ledger.ts", sha1: "s2", static: [], dynamic: [] },
  ];
  const listed = [TEST_FILE.path, "src/ledger.ts"];
  conn.transaction(() => {
    writeImportGraph(conn, {
      now: at(12),
      walks: [{ testFile: TEST_FILE, key: KEY, environment: ENV_HASH, imports }],
      environments: [
        {
          project: PROJECT,
          hash: ENV_HASH,
          files: ["package.json"],
          roots: ["vitest.config.ts"],
          imports: [{ path: "vitest.config.ts", sha1: "s3", static: [], dynamic: [] }],
        },
      ],
      closurePaths: [
        {
          worktreeId: WORKTREE,
          testFile: { ...TEST_FILE, path: "test/b.test.ts" },
          key: "k-b",
          paths: listed,
        },
      ],
      lists: [
        {
          testFile: TEST_FILE,
          key: KEY,
          walkHash: walkHash(JSON.stringify(imports.map((f) => [f.path, f.static, f.dynamic]))),
          paths: listed,
          updatedAt: at(3),
          updatedBy: WORKTREE,
        },
      ],
    });
    writeOwnWalks(
      conn,
      WORKTREE,
      [{ testFile: TEST_FILE, key: KEY, view: "view-own" }],
      [],
      at(12),
    );
    writeListPackages(conn, [
      {
        testFile: TEST_FILE,
        packages: { imports: [{ from: "", name: "vitest" }], builtins: ["node:fs"] },
        view: "view-pkg",
      },
    ]);
    writeListingViews(
      conn,
      WORKTREE,
      [
        {
          path: "data/" as RelativePath,
          identity: "dev:1:ino:2",
          trusted: true,
          listed: true,
          view: "view-listing",
        },
        {
          path: "./" as RelativePath,
          identity: "dev:1:ino:1",
          trusted: false,
          listed: false,
          view: null,
        },
      ],
      at(14),
    );
  });
  writeCoveredFiles(
    store,
    {
      id: "covered-0001",
      worktreeId: WORKTREE,
      revision: 1,
      recordedAt: at(13),
      files: [{ testFile: TEST_FILE, state: "current" }],
    },
    { listed: () => true, pending: () => false, leftAt: () => null, knownSince: at(13) },
  );
}

/** One environment record, its descriptor built by the real `describeEnvironment`. */
function environment(project: string, hash: string) {
  const descriptor = describeEnvironment(
    KEY_FORMAT_VERSION,
    {
      squealVersion: "0.0.0-contract",
      nodeVersion: "v22.19.0",
      platform: "linux",
      arch: "x64",
      installedDependencies: "none",
      env: { CI: "1" },
    },
    {
      project,
      runnerName: "vitest",
      runnerVersion: "4.0.0",
      adapterVersion: "1",
      resolvedConfig: JSON.stringify({ test: { include: ["test/**"] } }),
      files: ["vitest.config.ts"],
    },
    [["vitest.config.ts", "h-config"]],
    false,
  );
  return { hash, descriptor };
}
