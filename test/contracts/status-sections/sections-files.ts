import { loadPolicy, readPolicy } from "../../../src/core/daemon/policy.js";
import { testFileId } from "../../../src/core/keys/reverse-index.js";
import {
  runtimeFilesMetaKey,
  runtimePolicySignature,
} from "../../../src/core/keys/runtime-applied.js";
import { worktreeStatesOf } from "../../../src/core/state/file-class.js";
import { claimantOf } from "../../../src/core/status/open-runs.js";
import { writeRemoteSummary } from "../../../src/core/status/remote-status.js";
import { runtimeFilesStatus } from "../../../src/core/status/runtime-files.js";
import { unknownTestFilesOf } from "../../../src/core/status/unknown-files.js";
import type { CheckId } from "../../../src/core/types/check.js";
import type { KnownState } from "../../../src/core/types/state.js";
import { type Store, worktreeMetaKey } from "../../../src/core/types/store.js";
import type { TestFileKeyRecord } from "../../../src/core/types/store-records.js";
import { at, OTHER, WORKTREE } from "../store/fixture.js";
import type { GoldenCase } from "./case.js";
import type { CaseStores } from "./fixture.js";
import { goldenCase, registered } from "./sections-store.js";

/*
 * Row 032-14: `runtimeFiles` (`runtimeFilesStatus`) and `unknownTestFiles`
 * (`unknownTestFilesOf`), as `snapshot()` spreads them. The policy keys
 * each reads are recorded as input (row 032-11's); so are the states
 * (`worktreeStatesOf`, row 032-13's) and each keyed file's claimant
 * (`claimantOf`, row 032-13's).
 */

/** The moment the reads take: the claimant's heartbeat is fresh then. */
const NOW = at(3);

type Key = Pick<TestFileKeyRecord, "key" | "pending"> & { revision?: number; project?: string };

function keys(store: Store, files: Record<string, Key>): void {
  store.testFileKeys.upsertMany(
    Object.entries(files).map(([path, k]) => ({
      worktreeId: WORKTREE,
      testFile: { project: k.project ?? "", path },
      key: k.key,
      revision: k.revision ?? 1,
      pending: k.pending,
    })),
  );
}

/** The policy keys `runtimeFilesStatus` reads, as `loadPolicy` gives them. */
function runtimePolicy(root: string) {
  const { runtimeFiles, inputs } = loadPolicy(root).policy;
  return { runtimeFiles, inputs };
}

const runtime = (name: string, config: unknown, build: (s: CaseStores) => void) =>
  goldenCase(
    "runtimeFiles",
    name,
    {},
    (s) => {
      registered(s.store);
      if (config !== undefined) s.config(config);
      build(s);
    },
    ({ store, root }) => {
      const status = runtimeFilesStatus(store, WORKTREE, root);
      return {
        input: { policy: runtimePolicy(root) },
        output: status === undefined ? {} : { runtimeFiles: status },
      };
    },
  );

const RULE = {
  project: "",
  tests: ["e2e/*.e2e.ts", "e2e/*.e2e.ts"],
  paths: [".ai/b.json", ".ai/a.json"],
};
const CREATED = { project: "web", tests: ["w/*.ts"], paths: ["tmp/port"], createdByRun: true };

const reader = (path: string, key: string | null, verified: unknown) => ({
  testFile: { project: "", path },
  key,
  paths: [".ai/a.json"],
  conflicts: [{ path: ".ai/b.json", reason: "missing" }],
  verified,
});

/** The applied record, signed with the signature `runtimePolicySignature` gives the case's policy now. */
function applied(s: CaseStores, readers: unknown[], sign: "now" | string, notes: string[] = []) {
  const signature = sign === "now" ? runtimePolicySignature(loadPolicy(s.root).policy) : sign;
  s.store.meta.set(runtimeFilesMetaKey(WORKTREE), JSON.stringify({ signature, readers, notes }));
}

async function runtimeCases(): Promise<GoldenCase[]> {
  const twoRules = { runtimeFiles: [RULE, CREATED, RULE], inputs: ["fixtures/**"] };
  // UTF-16 order puts a lone surrogate and an astral character's pair before U+E000.
  const lone = {
    runtimeFiles: [
      {
        project: "\ud800",
        tests: ["\ue000.ts", "\ud800", "\ud83d\ude00.ts", "\ud800"],
        paths: ["tmp/\ud800", "tmp/\udc00"],
      },
      { project: "\udc00", tests: ["a"], paths: ["b"] },
    ],
  };
  const keyed = (s: CaseStores) =>
    keys(s.store, {
      "e2e/a.e2e.ts": { key: "k-a", pending: null },
      "e2e/b.e2e.ts": { key: "k-b", pending: null },
    });
  return [
    await runtime("no rule and no record", undefined, () => {}),
    await runtime("a rule, nothing applied yet", { runtimeFiles: [RULE] }, () => {}),
    await runtime("applied as configured: not pending", twoRules, (s) => {
      keyed(s);
      applied(s, [reader("e2e/a.e2e.ts", "k-a", true), reader("e2e/b.e2e.ts", "k-b", 1)], "now", [
        "runtime note",
      ]);
    }),
    await runtime("a rule changed since: pending", twoRules, (s) => {
      keyed(s);
      applied(s, [reader("e2e/a.e2e.ts", "k-a", true)], "[[],[]]");
    }),
    await runtime(
      "lone surrogates in a rule's project, tests and paths: applied, not pending",
      lone,
      (s) => applied(s, [], "now"),
    ),
    await runtime("lone surrogates in a rule: a signature of other ones is pending", lone, (s) =>
      applied(
        s,
        [],
        runtimePolicySignature(loadPolicy(s.root).policy).replaceAll("ud800", "ud801"),
      ),
    ),
    await runtime("a reader not verified: pending", twoRules, (s) => {
      keyed(s);
      applied(s, [reader("e2e/a.e2e.ts", "k-a", "")], "now");
    }),
    await runtime("a reader at another key: pending", twoRules, (s) => {
      keyed(s);
      applied(s, [reader("e2e/a.e2e.ts", "k-old", true)], "now");
    }),
    await runtime("a reader of an unlisted file with no key: not pending", twoRules, (s) => {
      keyed(s);
      const unkeyed = { ...reader("e2e/gone.e2e.ts", null, true) } as Record<string, unknown>;
      delete unkeyed.key;
      applied(s, [unkeyed], "now");
    }),
    await runtime("no rule left, the record's readers still shown", undefined, (s) => {
      keyed(s);
      applied(s, [reader("e2e/a.e2e.ts", "k-a", true)], "x");
    }),
    await runtime("a record missing its notes reads as none", { runtimeFiles: [RULE] }, (s) => {
      s.store.meta.set(
        runtimeFilesMetaKey(WORKTREE),
        JSON.stringify({ signature: "x", readers: [] }),
      );
    }),
    await runtime("a record that is not JSON reads as none", { runtimeFiles: [RULE] }, (s) => {
      s.store.meta.set(runtimeFilesMetaKey(WORKTREE), "{");
    }),
  ];
}

const testCheck = (path: string, fullName: string, project = ""): CheckId => ({
  kind: "test",
  project,
  testPath: path,
  fullName,
});

function state(check: CheckId, overrides: Partial<KnownState> = {}): KnownState {
  return {
    worktreeId: WORKTREE,
    check,
    outcome: "pass",
    validity: "current",
    pendingPhase: null,
    observedAt: 1,
    commit: null,
    origin: { kind: "own" },
    durationMs: 5,
    location: null,
    summary: null,
    fingerprint: null,
    ...overrides,
  };
}

interface UnknownSetup {
  readonly keys: Record<string, Key>;
  readonly states?: readonly KnownState[];
  readonly config?: unknown;
  readonly build?: (s: CaseStores) => void;
  readonly revisions?: number;
}

const unknownFiles = (name: string, setup: UnknownSetup) =>
  goldenCase(
    "unknownTestFiles",
    name,
    {},
    (s) => {
      registered(s.store, setup.revisions ?? 1);
      if (setup.config !== undefined) s.config(setup.config);
      keys(s.store, setup.keys);
      setup.build?.(s);
    },
    ({ store, root }) => {
      const states = worktreeStatesOf(setup.states ?? []);
      const rows = store.testFileKeys.list(WORKTREE);
      const claimants: Record<string, string> = {};
      for (const row of rows) {
        if (row.key === null) continue;
        const claimant = claimantOf(store, WORKTREE, row.testFile, row.key, NOW);
        if (claimant !== null) claimants[testFileId(row.testFile)] = claimant.worktree.root;
      }
      const files: Record<string, unknown> = {};
      for (const [id, file] of states.files) {
        const { count, validity } = file.all;
        files[id] = { count, pending: validity.pending, unknown: validity.unknown };
      }
      const notable = states.notable.map((s) => ({
        kind: s.check.kind,
        project: s.check.project,
        testPath: s.check.testPath,
        outcome: s.outcome,
        validity: s.validity,
        summary: s.summary,
      }));
      return {
        input: {
          states: { files, notable },
          lookupOnly: readPolicy(root).baseline.onStart === "lookup-only",
          claimants,
        },
        output: unknownTestFilesOf(store, WORKTREE, states, rows, root, NOW),
      };
    },
  );

const recordKey = worktreeMetaKey("unknownFiles", WORKTREE);

async function unknownCases(): Promise<GoldenCase[]> {
  const unknownState = (path: string, summary: string | null) =>
    state(testCheck(path, "t"), { outcome: "unknown", validity: "unknown", summary });
  return [
    await unknownFiles("every file current or on the way: none", {
      keys: {
        "test/a.test.ts": { key: "k-a", pending: null },
        "test/b.test.ts": { key: "k-b", pending: "queued" },
        "test/c.test.ts": { key: "k-c", pending: null },
      },
      states: [
        state(testCheck("test/a.test.ts", "t")),
        state(testCheck("test/c.test.ts", "t"), { validity: "pending", pendingPhase: "queued" }),
      ],
    }),
    await unknownFiles("each reason the store keeps", {
      config: { baseline: { onStart: "lookup-then-run-missing" } },
      keys: {
        "test/no-key.test.ts": { key: null, pending: null },
        "test/setup.test.ts": { key: "k-s", pending: null, project: "web" },
        "test/timeout.test.ts": { key: "k-t", pending: null },
        "test/legacy.test.ts": { key: "k-l", pending: null },
        "test/no-summary.test.ts": { key: "k-n", pending: null },
        "test/recorded.test.ts": { key: "k-r", pending: null },
        "test/recorded-old.test.ts": { key: "k-new", pending: null },
        "test/claimed.test.ts": { key: "k-shared", pending: null },
        "test/passes.test.ts": { key: "k-p", pending: null },
        "test/never.test.ts": { key: "k-v", pending: null },
      },
      states: [
        state({ kind: "setup", project: "web", testPath: "vitest.setup.ts" }, { outcome: "fail" }),
        unknownState("test/timeout.test.ts", "timed out after 600 s"),
        unknownState(
          "test/legacy.test.ts",
          'remote lan-1 refused (old); not run here (whenLost "not-run")',
        ),
        unknownState("test/no-summary.test.ts", null),
        state(testCheck("test/passes.test.ts", "t"), { validity: "stale" }),
      ],
      build: ({ store }) => {
        store.meta.set(
          "unknown-runs",
          JSON.stringify([
            {
              worktreeId: WORKTREE,
              testFile: { project: "", path: "test/timeout.test.ts" },
              runId: "run-1",
              revision: 1,
              reason: "timed out after 600 s",
              at: at(1),
              notRun: { kind: "cancelled" },
            },
            {
              worktreeId: OTHER,
              testFile: { project: "", path: "test/legacy.test.ts" },
              runId: null,
              revision: 1,
              reason: 'remote lan-1 refused (old); not run here (whenLost "not-run")',
              at: at(1),
              notRun: null,
            },
          ]),
        );
        store.meta.set(
          recordKey,
          JSON.stringify([
            {
              testFile: { project: "", path: "test/recorded.test.ts" },
              key: "k-r",
              reason: "3 runs in a row read paths no earlier run had read",
              ran: true,
              samples: ["src/x.ts", "src/y.ts"],
              revision: 1,
              at: at(1),
              cause: "timeout",
              notRun: { kind: "lane-closed", remote: "lan-1" },
            },
            {
              testFile: { project: "", path: "test/recorded-old.test.ts" },
              key: "k-old",
              reason: "an older key's",
              ran: false,
              samples: [],
              revision: 1,
              at: at(1),
            },
            { testFile: { project: "", path: "test/never.test.ts" }, key: "k-v", reason: 5 },
          ]),
        );
        store.worktrees.upsert({
          id: OTHER,
          root: "/home/user/project-other",
          commonDir: "/home/user/project/.git",
          isMain: false,
          registeredAt: at(0),
          daemon: {
            socketPath: "/home/user/project/.git/squeal/other.sock",
            startedAt: at(0),
            heartbeatAt: at(2),
            heartbeatIntervalMs: 5_000,
            squealVersion: "0.0.0-contract",
            token: "token-0002",
          },
        });
        store.testFileKeys.upsertMany([
          {
            worktreeId: OTHER,
            testFile: { project: "", path: "test/claimed.test.ts" },
            key: "k-shared",
            revision: 1,
            pending: "running",
          },
        ]);
      },
    }),
    await unknownFiles("a recorded cause this reader does not know, and an old record's sentence", {
      keys: {
        "test/a.test.ts": { key: "k-a", pending: null },
        "test/b.test.ts": { key: "k-b", pending: null },
      },
      build: ({ store }) =>
        store.meta.set(
          recordKey,
          JSON.stringify([
            {
              testFile: { project: "", path: "test/a.test.ts" },
              key: "k-a",
              reason: "runner crashed",
              ran: false,
              samples: [],
              revision: 1,
              at: 1,
              cause: "meteor",
              notRun: null,
            },
            {
              testFile: { project: "", path: "test/b.test.ts" },
              key: "k-b",
              reason: 'remote lan-1 unreachable; not run here (whenLost "not-run")',
              ran: false,
              samples: [],
              revision: 1.5,
              at: 1,
            },
          ]),
        ),
    }),
    await unknownFiles("recorded texts with lone surrogates", {
      keys: {
        "test/a.test.ts": { key: "k-a", pending: null },
        "test/c.test.ts": { key: null, pending: null },
      },
      build: ({ store }) =>
        store.meta.set(
          recordKey,
          JSON.stringify([
            {
              testFile: { project: "", path: "test/a.test.ts" },
              key: "k-a",
              reason: 'remote r\ud800 unreachable; not run here (whenLost "not-run")',
              ran: false,
              samples: ["\udc00"],
              revision: 1,
              at: 1,
            },
            {
              // A key no listed file holds: not this file's record.
              testFile: { project: "", path: "test/c.test.ts" },
              key: "\ud800",
              reason: "recorded",
              ran: true,
              samples: [],
              revision: 1,
              at: 1,
            },
          ]),
        ),
    }),
    await unknownFiles("keyed after the last listing", {
      revisions: 4,
      keys: {
        "test/at-latest.test.ts": { key: "k-1", pending: null, revision: 4 },
        "test/earlier.test.ts": { key: "k-2", pending: null, revision: 3 },
        "test/listed.test.ts": { key: "k-3", pending: null, revision: 2 },
      },
      build: ({ store }) => store.meta.set(worktreeMetaKey("refined", WORKTREE), "2"),
    }),
    await unknownFiles("a refined revision that is not a whole number", {
      revisions: 4,
      keys: { "test/a.test.ts": { key: "k-1", pending: null, revision: 4 } },
      build: ({ store }) => store.meta.set(worktreeMetaKey("refined", WORKTREE), "2.5"),
    }),
    await unknownFiles("a dormant remote", {
      keys: { "test/a.test.ts": { key: "k-1", pending: null } },
      build: ({ store }) =>
        writeRemoteSummary(store, WORKTREE, "agent37 dormant: starts on first code edit"),
    }),
    await unknownFiles("a dormant stack waiting for a lease", {
      keys: { "test/a.test.ts": { key: "k-1", pending: null } },
      build: ({ store }) =>
        writeRemoteSummary(store, WORKTREE, "stack dormant: waiting for lease: local 2/2"),
    }),
    await unknownFiles("a dormant stack with no pool free", {
      keys: { "test/a.test.ts": { key: "k-1", pending: null } },
      build: ({ store }) =>
        writeRemoteSummary(
          store,
          WORKTREE,
          'stack dormant: no pool free (local 2/2; lan-1 unreachable); not run until the next code edit or squeal run (whenFull "not-run")',
        ),
    }),
    await unknownFiles("a lookup-only baseline", {
      config: { baseline: { onStart: "lookup-only" } },
      keys: { "test/a.test.ts": { key: "k-1", pending: null } },
    }),
    await unknownFiles("more than twenty, sorted by localeCompare", {
      keys: Object.fromEntries(
        [
          ...Array.from({ length: 22 }, (_, i) => `test/f${String(i).padStart(2, "0")}.test.ts`),
          "test/B.test.ts",
          "test/a.test.ts",
        ].map((path) => [path, { key: null, pending: null }]),
      ),
    }),
  ];
}

export async function filesCases(): Promise<GoldenCase[]> {
  return [...(await runtimeCases()), ...(await unknownCases())];
}
