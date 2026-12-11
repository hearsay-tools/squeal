import { createHash } from "node:crypto";
import { readPolicy } from "../../../src/core/daemon/policy.js";
import type { EnvironmentDescriptor } from "../../../src/core/keys/environment-descriptor.js";
import { markImportsWaiting } from "../../../src/core/scheduler/imports-waiting.js";
import { sharedRefusedMetaKey, writeSquealMismatch } from "../../../src/core/shared/refused.js";
import { blockingDifferences } from "../../../src/core/status/import-environment.js";
import { readImportsOf } from "../../../src/core/status/imports.js";
import { importsOf } from "../../../src/core/status/snapshot.js";
import { squealMismatchOf } from "../../../src/core/status/squeal-mismatch.js";
import { importCountsByFile } from "../../../src/core/store/status-reads.js";
import { connectionOf } from "../../../src/core/store/store.js";
import { observedHash, staticListHash } from "../../../src/core/store/transfer-bundle.js";
import { identityFor } from "../../../src/core/store/transfer-identities.js";
import type { RekeyOutcome } from "../../../src/core/store/transfer-rekey.js";
import { recordRekeys } from "../../../src/core/store/transfer-rekeys.js";
import type { Store } from "../../../src/core/types/store.js";
import { WORKTREE } from "../store/fixture.js";
import { type CaseGroup, type GoldenCase, plain } from "./case.js";
import { type CaseStores, withStores } from "./fixture.js";
import {
  adopt,
  bundle,
  COMMIT,
  descriptor,
  file,
  here,
  imported,
  ownResult,
  runtimeConflicts,
  SIX,
} from "./imports-fixture.js";

/*
 * Row 032-14: the imports fields of the snapshot, as pathless `status
 * --json` reads them (`importsOf` in `snapshot.ts`, `"newest"` detail),
 * and `squealMismatchOf`.
 *
 * Kind `importsOf`: input `stores`, `worktreeId` and `sharedRef` (the
 * policy's `shared.ref`, row 032-11's); output `fragment`, the fields
 * `importsOf` gives less `shared` (`sharedOf` and its pinned-Node probe are
 * row 032-08's), and `imports`, the list `importsOf` hands `sharedOf`: the
 * newest import with a file here, or every import when `shared.ref` is set
 * and the newest one names a Node (D19). That list's rule is mirrored here
 * from `importsOf`; the fragment is `importsOf`'s own.
 *
 * Kind `squealMismatch`: input `stores`, `worktreeId`; output
 * `squealMismatchOf`'s `{ squeal? }`.
 *
 * Kind `blockingDifferences` (review B2 of wave 2b): `blockingDifferences`
 * over two descriptors, input as the text the `environments` table stores
 * (`JSON.stringify`, `null` for none). The status path reads a project by
 * its SQLite TEXT name, where a lone surrogate is already U+FFFD, so the
 * descriptor's own strings are compared here directly.
 */

const KINDS = ["importsOf", "squealMismatch", "blockingDifferences"] as const;

const sha = (text: string) => createHash("sha256").update(text).digest("hex");

/** One `importsOf` case: `build` writes the stores, with `shared.ref` set when `ref` is. */
async function importsCase(
  name: string,
  build: (store: Store, s: CaseStores) => void,
  ref: string | null = null,
): Promise<GoldenCase> {
  const { stores, value } = await withStores(
    {},
    (s) => {
      if (ref !== null) s.config({ shared: { ref } });
      build(s.store, s);
    },
    (s) => {
      const keys = s.store.testFileKeys.list(WORKTREE);
      const sharedRef = readPolicy(s.root).shared.ref;
      if (sharedRef !== ref) throw new Error(`${name}: shared.ref ${sharedRef}, wanted ${ref}`);
      const { shared: _shared, ...fragment } = importsOf(s.store, WORKTREE, keys, s.root, "newest");
      const read = (newest: boolean) =>
        readImportsOf(s.store, WORKTREE, keys, () => importCountsByFile(s.store, WORKTREE), newest);
      const newest = read(true);
      const imports = sharedRef !== null && newest[0]?.node !== undefined ? read(false) : newest;
      const first = JSON.stringify(imports[0] ?? null);
      if (first !== JSON.stringify(fragment.newestImport ?? null)) {
        throw new Error(`${name}: the mirrored list's first is not importsOf's newestImport`);
      }
      return { fragment: plain(fragment), imports: plain(imports) };
    },
  );
  return {
    kind: "importsOf",
    name,
    input: { stores, worktreeId: WORKTREE, sharedRef: ref },
    output: value,
  };
}

async function mismatchCase(name: string, build: (store: Store) => void): Promise<GoldenCase> {
  const { stores, value } = await withStores(
    {},
    (s) => build(s.store),
    (s) => plain(squealMismatchOf(s.store, WORKTREE)),
  );
  return { kind: "squealMismatch", name, input: { stores, worktreeId: WORKTREE }, output: value };
}

const run = (store: Store, sql: string, ...params: (string | number)[]) =>
  connectionOf(store).run(sql, ...params);

/** Six reasons: Node differs for project `other`, closure, observed, content, no key; one current. */
function everyReason(store: Store): void {
  here(store);
  runtimeConflicts(store);
  imported(store, bundle({ ci: { nodeVersion: "v26.13.0", ci: true } }), "imp", 5);
  adopt(store);
}

async function importsOfCases(): Promise<GoldenCase[]> {
  return [
    await importsCase("no import", (store) => here(store)),
    await importsCase("no key rows", (store) => imported(store, bundle(), "imp", 5)),
    await importsCase("every reason", everyReason),
    await importsCase("every reason, shared.ref set", everyReason, "refs/squeal"),
    await importsCase("own result kept at the same key", (store) => {
      here(store);
      ownResult(store, "fail");
      imported(store, bundle(), "imp", 5);
      adopt(store);
    }),
    await importsCase("two imports at an equal key, none adopted", (store) => {
      here(store);
      imported(store, bundle(), "imp", 5);
      imported(store, bundle(), "imp2", 6);
    }),
    await importsCase("keys pending for the import", (store) => {
      here(store);
      imported(store, bundle({ source: "local" }), "imp", 5);
      markImportsWaiting(store, WORKTREE, ["imp"]);
    }),
    await importsCase("newest has no file here, an older one has", (store) => {
      here(store);
      imported(store, bundle(), "imp", 5);
      const unlisted = [file("", "t/unlisted.test.ts", "k-u")];
      imported(
        store,
        bundle({ files: unlisted, source: { runId: null, repository: null } }),
        "imp2",
        6,
      );
    }),
    await importsCase("no import has a file here", (store) => {
      here(store);
      imported(store, bundle({ files: [file("", "t/unlisted.test.ts", "k-u")] }), "imp", 5);
    }),
    await importsCase(
      "shared.ref set, the newest differs in Node: every import read",
      (store) => {
        here(store);
        imported(store, bundle({ ci: { nodeVersion: "v26.13.0" } }), "imp", 5);
        const ci = { nodeVersion: "v22.19.0", platform: "darwin" };
        imported(store, bundle({ ci, ciHash: "env-ci-2" }), "imp2", 6);
        adopt(store);
      },
      "refs/squeal",
    ),
    await importsCase(
      "shared.ref set, the newest's Node is this one's",
      (store) => {
        here(store);
        imported(store, bundle({ ci: { nodeVersion: "v26.13.0" } }), "imp", 5);
        imported(store, bundle({ ciHash: "env-ci-2" }), "imp2", 6);
      },
      "refs/squeal",
    ),
    await importsCase("environment differs in every part", (store) => {
      here(store, { files: [["vitest.config.ts", "h1"]], env: { names: ["B", "C"], hash: "y" } });
      const ci = {
        keyFormat: 20,
        runnerVersion: "4.1.0",
        adapterVersion: "2",
        nodeVersion: "v26.13.0",
        platform: "darwin",
        arch: "arm64",
        installedDependencies: "none",
        env: { names: ["A", "B"], hash: "x" },
        config: { allowOnly: "b", a: "1", b: "1", c: "1", d: "1", e: "1", f: "1" },
        files: [
          ["vitest.config.ts", "h2"],
          ["setup.ts", null],
        ] as [string, string | null][],
        ci: true,
      };
      imported(
        store,
        bundle({ ci, mainHash: "env-main-ci", main: { platform: "win32" } }),
        "imp",
        5,
      );
    }),
    await importsCase("environment differs only in config fields CI sets", (store) => {
      here(store);
      imported(
        store,
        bundle({ ci: { config: { allowOnly: "a", pool: "x" }, ci: true } }),
        "imp",
        5,
      );
    }),
    await importsCase("environment differs only in variable values", (store) => {
      here(store, { env: { names: ["A"], hash: "1" } });
      imported(store, bundle({ ci: { env: { names: ["A"], hash: "2" } } }), "imp", 5);
    }),
    await importsCase("environment differs only where D10 tolerates it", (store) => {
      here(store, { config: { allowOnly: sha("true"), watch: "w1" }, browser: false });
      const ci = {
        config: { allowOnly: sha("false"), watch: "w2", coverage: "c" },
        browser: false,
      };
      imported(store, bundle({ ci }), "imp", 5);
    }),
    await importsCase("node:test differs in coverage and Node build", (store) => {
      here(store, { runnerName: "node-test", config: { nodeBuild: "b1", coverage: "c1" } });
      const ci = {
        runnerName: "node-test",
        nodeVersion: "v26.13.0",
        config: { nodeBuild: "b2" },
      };
      imported(store, bundle({ ci }), "imp", 5);
    }),
    await importsCase("the export's environment parts are not recorded", (store) => {
      here(store);
      imported(store, bundle({ ci: { nodeVersion: "v26.13.0" } }), "imp", 5);
      run(store, "DELETE FROM environments WHERE hash = ?", "env-ci");
    }),
    await importsCase("this worktree's re-keys", (store) => {
      here(store);
      imported(store, bundle({ commit: null }), "imp", 5);
      const outcome = (o: RekeyOutcome) => o;
      const id = (path: string, project = "") => `${project}\0${path}`;
      recordRekeys(
        store,
        WORKTREE,
        "imp",
        SIX,
        new Map([
          [
            id("t/content.test.ts"),
            outcome({
              key: "k-content-here",
              environment: "env-same",
              closure: ["t/content.test.ts"],
              observed: {},
            }),
          ],
          [id("t/closure.test.ts"), outcome({ refused: "list", list: ["t/closure.test.ts"] })],
          [id("t/env.test.ts", "other"), outcome({ refused: "environment", list: null })],
          [id("t/observed.test.ts"), outcome({ refused: "unproven", list: null })],
        ]),
      );
      run(
        store,
        "INSERT INTO import_rekeys (worktree_id, import_id, project, path, list, refused) VALUES (?, ?, ?, ?, ?, ?)",
        WORKTREE,
        "imp",
        "",
        "t/current.test.ts",
        "",
        "a-later-reason",
      );
    }),
    await importsCase("a further identity holds this worktree's key", (store) => {
      here(store);
      imported(store, bundle(), "imp", 5);
      const conn = connectionOf(store);
      const identity = identityFor(conn, "imp", "", "t/content.test.ts", "k-content-here");
      if (identity === null || identity === "imp") throw new Error("no further identity");
      run(
        store,
        "INSERT INTO import_files (import_id, project, path, key, environment, closure, observed) VALUES (?, ?, ?, ?, ?, ?, ?)",
        identity,
        "",
        "t/content.test.ts",
        "k-content-here",
        "env-same",
        staticListHash(["t/content.test.ts"]),
        observedHash({}),
      );
      store.results.putMany([
        {
          check: { kind: "test", project: "", testPath: "t/content.test.ts", fullName: "passes" },
          key: "k-content-here",
          outcome: "pass",
          durationMs: 3,
          location: null,
          fingerprint: null,
          summary: null,
          errors: [],
          provenance: {
            worktreeId: `import:${identity}`,
            revision: 1,
            commit: COMMIT,
            dirty: false,
            runId: "r",
            recordedAt: 5,
          },
        },
      ]);
      adopt(store);
    }),
    await importsCase("an import of an earlier release: no exported rows", (store) => {
      here(store);
      imported(store, bundle(), "imp", 5);
      run(store, "DELETE FROM import_exported_files");
      adopt(store);
    }),
    await importsCase("a header whose texts hold lone surrogates", (store) => {
      here(store);
      const b = bundle({ source: { runId: "7\ud800", repository: "o/\udc00" } });
      const header = { ...b.header, squealVersion: "0.\ud800", commit: "c\ud800mmit-0123" };
      imported(store, { ...b, header }, "imp", 5);
    }),
    await importsCase("headers this release cannot read are left out", (store) => {
      here(store);
      imported(store, bundle(), "imp", 5);
      const insert = "INSERT INTO imports (id, header, file_hash, imported_at) VALUES (?, ?, ?, ?)";
      run(store, insert, "bad-json", "not json", "h", 90);
      run(store, insert, "bad-shape", JSON.stringify({ squealVersion: 1 }), "h", 91);
      run(store, insert, "dated", JSON.stringify({ ...bundle().header, keyFormat: 19 }), "h", 92);
    }),
  ];
}

async function mismatchCases(): Promise<GoldenCase[]> {
  const build = (version: string, keyFormat: number) => ({ version, keyFormat });
  return [
    await mismatchCase("none recorded", () => {}),
    await mismatchCase("CI ran another key format", (store) =>
      writeSquealMismatch(store, WORKTREE, {
        ci: build("0.1.700", 20),
        here: build("0.1.800", 21),
        commit: COMMIT,
        at: 1_765_402_400_000,
      }),
    ),
    await mismatchCase("recorded by a daemon of another format", (store) =>
      writeSquealMismatch(store, WORKTREE, {
        ci: build("0.1.700", 19),
        here: build("0.1.750", 20),
        commit: COMMIT,
        at: 1_765_402_400_000,
      }),
    ),
    await mismatchCase("CI's format is this one's", (store) =>
      writeSquealMismatch(store, WORKTREE, {
        ci: build("0.1.801", 21),
        here: build("0.1.800", 21),
        commit: COMMIT,
        at: 1_765_402_400_000,
      }),
    ),
    await mismatchCase("a record that cannot be read", (store) =>
      store.meta.set(sharedRefusedMetaKey(WORKTREE), JSON.stringify({ ci: { version: 1 } })),
    ),
    await mismatchCase("a record that is not JSON", (store) =>
      store.meta.set(sharedRefusedMetaKey(WORKTREE), "{"),
    ),
  ];
}

function blockingCase(
  name: string,
  exported: EnvironmentDescriptor | null,
  local: EnvironmentDescriptor | null,
): GoldenCase {
  const stored = (d: EnvironmentDescriptor | null) => (d === null ? null : JSON.stringify(d));
  return {
    kind: "blockingDifferences",
    name,
    input: { exported: stored(exported), local: stored(local) },
    output: plain(blockingDifferences(exported, local)),
  };
}

function blockingCases(): GoldenCase[] {
  const lone = descriptor("\ud800", {
    runnerVersion: "4.\udc00",
    env: { names: ["\ud800", "A"], hash: "x" },
    config: { allowOnly: "a", "\ud800": "1" },
    files: [["setup-\ud800.ts", "h1"]],
  });
  return [
    blockingCase(
      "projects that differ only in a lone surrogate",
      descriptor("\ud800"),
      descriptor("\ud801"),
    ),
    blockingCase(
      "lone surrogates in every part: each difference keeps them",
      lone,
      descriptor("\ud801", {
        runnerVersion: "4.\udc01",
        env: { names: ["\udc00", "A"], hash: "y" },
        config: { allowOnly: "a", "\ud801": "1" },
        files: [["setup-\ud801.ts", "h1"]],
      }),
    ),
    blockingCase("the same lone surrogates on both sides: no difference", lone, lone),
    blockingCase("no descriptor here", lone, null),
  ];
}

export const importsGroup: CaseGroup = {
  group: "imports",
  kinds: KINDS,
  cases: async () => [...(await importsOfCases()), ...(await mismatchCases()), ...blockingCases()],
};
