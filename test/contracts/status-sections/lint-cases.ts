import { DatabaseSync } from "node:sqlite";
import type { ShellSession } from "../../../src/core/delivery/code-since.js";
import { registeredMetaKey } from "../../../src/core/delivery/registered.js";
import { cpuWaitKey } from "../../../src/core/lint/pass/cpu-wait.js";
import { markHeld } from "../../../src/core/lint/pass/moment.js";
import {
  failedKey,
  releaseKey,
  writeBlobs,
  writeCursor,
  writeKeying,
  writeOff,
  writeQuiet,
  writeReason,
} from "../../../src/core/lint/pass/records.js";
import { lintStorePath } from "../../../src/core/lint/store/open.js";
import type { LintStore } from "../../../src/core/lint/store/types.js";
import { lintStatusOf } from "../../../src/core/status/lint-status.js";
import type { LintKnownState, LintTool, LintTransitionKind } from "../../../src/core/types/lint.js";
import { at, CONSUMER, T0, WORKTREE } from "../store/fixture.js";
import { type CaseGroup, type GoldenCase, plain } from "./case.js";
import { type CaseStores, type SideStore, withStores } from "./fixture.js";

/*
 * Row 032-14: the snapshot's `lint` block (`lintStatusOf`, spec 017 D8),
 * from the real function over lint stores written through the real
 * repositories and the pass's record writers. The main store holds only the
 * consumer registration "since this session started" counts from.
 */

/**
 * What Rust gives for an older store (`user_version` 0), which TypeScript
 * migrates in place and reads: spec 032 D8 forbids the migration, so the
 * block says the store cannot be read yet (`squeal_sections::lint::older_store`).
 */
function lintClosedOlder(since: "session" | "oldest" | null): unknown {
  return {
    lint: {
      v: 1,
      files: 0,
      failing: 0,
      sinceRegistration: 0,
      since,
      pending: 0,
      stale: 0,
      unknown: 0,
      reasons: [],
      unreadable:
        "an older Squeal made it (schema 0; this one reads 1); a daemon start migrates it",
    },
  };
}

const ESLINT_SCOPE = WORKTREE;
const OXLINT_SCOPE = `${WORKTREE}:oxlint`;

/** A wait for CPU written far after any real moment, so `Date.now()` reads it fresh. */
const FRESH_AT = 7_000_000_000_000;

const SESSION: ShellSession = { session: CONSUMER.sessionId, agent: null };
const OTHER_SESSION: ShellSession = { session: "session-elsewhere", agent: null };

interface LintCase {
  readonly name: string;
  readonly enabled?: boolean;
  readonly store?: SideStore;
  readonly shell?: ShellSession | null;
  readonly build?: (s: CaseStores) => void;
  /** What Rust gives where it differs from TypeScript by spec 032 D8. */
  readonly rustOutput?: (since: "session" | "oldest" | null) => unknown;
}

/** Registers the fixture's consumer, its changes counting after `since` with `gaps` left out. */
function register(s: CaseStores, since: number, gaps: [number, number][] = []): void {
  s.store.consumers.register(CONSUMER, at(1));
  const slot = `${CONSUMER.sessionId}\n${CONSUMER.agentId}`;
  s.store.meta.set(
    registeredMetaKey(WORKTREE),
    JSON.stringify({ [slot]: { since, gaps, scanned: T0 } }),
  );
}

type Outcome = LintKnownState["outcome"];

function state(
  path: string,
  outcome: Outcome,
  how: { tool?: LintTool; stale?: boolean; reason?: string | null } = {},
): LintKnownState {
  const judged =
    outcome === "pass" || outcome === "fail"
      ? { key: `key-${path}`, outcome, fingerprint: null, blob: `blob-${path}`, revision: 1 }
      : null;
  return {
    worktreeId: WORKTREE,
    check: { kind: "lint", path, tool: how.tool ?? "eslint" },
    outcome,
    judged,
    stale: how.stale ?? false,
    reason: how.reason ?? null,
    changedAt: 1,
  };
}

function transition(
  lint: LintStore,
  path: string,
  kind: LintTransitionKind,
  revision: number,
  tool: LintTool = "eslint",
): void {
  lint.transitions.append([
    {
      worktreeId: WORKTREE,
      check: { kind: "lint", path, tool },
      kind,
      added: [],
      removed: [],
      revision,
      at: at(revision),
    },
  ]);
}

const keyed = (lint: LintStore, scope: string) =>
  writeCursor(lint.meta, scope, { revision: 1, environment: "env-1" });

const CASES: readonly LintCase[] = [
  {
    name: "policy off: no block, the store unread",
    enabled: false,
    store: "current",
    build: (s) => s.lint().states.upsertMany([state("src/a.ts", "fail")]),
  },
  { name: "store missing: not started", store: "missing" },
  {
    name: "store missing, a consumer registered: since the oldest",
    store: "missing",
    build: (s) => register(s, 2),
  },
  {
    name: "store newer: unreadable",
    store: "newer",
    shell: SESSION,
    build: (s) => register(s, 2),
  },
  {
    name: "store older: TypeScript migrates it, Rust cannot (D8)",
    store: "older",
    rustOutput: lintClosedOlder,
  },
  { name: "store empty: nothing keyed yet", store: "current" },
  {
    name: "counts and unknown reasons by count, then localeCompare",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      keyed(lint, ESLINT_SCOPE);
      lint.states.upsertMany([
        state("src/a.ts", "fail"),
        state("src/a.ts", "fail", { tool: "oxlint" }),
        state("src/b.ts", "pass"),
        state("src/c.ts", "fail", { stale: true }),
        state("src/d.ts", "unknown", { reason: "b crashed" }),
        state("src/e.ts", "unknown", { reason: "C lost" }),
        state("src/f.ts", "unknown", { reason: "a timeout" }),
        state("src/g.ts", "unknown", { reason: "a timeout" }),
        state("src/h.ts", "unknown"),
        state("src/i.ts", "pending"),
      ]);
    },
  },
  {
    name: "linting progress: quiet files wait, a commit hold leaves the total",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      keyed(lint, OXLINT_SCOPE);
      lint.states.upsertMany([
        state("src/a.ts", "pass"),
        state("src/b.ts", "pending"),
        state("src/c.ts", "pending"),
        state("src/b.ts", "pending", { tool: "oxlint" }),
        state("src/c.ts", "pending", { tool: "oxlint" }),
      ]);
      writeQuiet(lint.meta, ESLINT_SCOPE, new Set(["src/b.ts", "src/z.ts"]));
      // A bare group name, as 0.1.402 wrote it: a group at `commit`.
      lint.meta.set(`lint-held:${OXLINT_SCOPE}`, "precommit");
      writeBlobs(lint.meta, releaseKey(OXLINT_SCOPE), new Map([["src/c.ts", "blob-c"]]));
    },
  },
  {
    name: "holds: awaiting the pause and a manual run",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      keyed(lint, ESLINT_SCOPE);
      keyed(lint, OXLINT_SCOPE);
      lint.states.upsertMany([
        state("src/p1.ts", "pending"),
        state("src/p2.ts", "pending"),
        state("src/p3.ts", "fail"),
        state("src/q1.ts", "pending", { tool: "oxlint" }),
        state("src/q2.ts", "pending", { tool: "oxlint" }),
      ]);
      markHeld(lint.meta, ESLINT_SCOPE, { group: "lint-at-pause", at: "pause" });
      writeBlobs(lint.meta, releaseKey(ESLINT_SCOPE), new Map([["src/p2.ts", "blob-p2"]]));
      markHeld(lint.meta, OXLINT_SCOPE, { group: "lint-by-hand", at: "manual" });
      writeQuiet(lint.meta, ESLINT_SCOPE, new Set(["src/p1.ts"]));
    },
  },
  {
    name: "holds released by a quiet file: linting with holds left out",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      keyed(lint, ESLINT_SCOPE);
      lint.states.upsertMany([
        state("src/p1.ts", "pending"),
        state("src/p2.ts", "pending"),
        state("src/p3.ts", "pass"),
      ]);
      markHeld(lint.meta, ESLINT_SCOPE, { group: "lint-at-stop", at: "stop" });
      writeBlobs(lint.meta, releaseKey(ESLINT_SCOPE), new Map([["src/p2.ts", "blob-p2"]]));
      writeQuiet(lint.meta, ESLINT_SCOPE, new Set(["src/p2.ts"]));
    },
  },
  {
    name: "waiting for CPU: the earlier wait, stale ones dropped",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      lint.states.upsertMany([state("src/a.ts", "pending")]);
      const wait = (scope: string, record: unknown) =>
        lint.meta.set(cpuWaitKey(scope), JSON.stringify(record));
      wait(ESLINT_SCOPE, { since: 300, at: FRESH_AT, busy: 21, limit: 18, cause: "ceiling" });
      wait(OXLINT_SCOPE, { since: 200.5, at: FRESH_AT, busy: null, limit: 18, cause: "share" });
    },
  },
  {
    name: "waiting for CPU: a stale wait and one of an unknown cause",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      lint.states.upsertMany([state("src/a.ts", "pending")]);
      const wait = (scope: string, record: unknown) =>
        lint.meta.set(cpuWaitKey(scope), JSON.stringify(record));
      wait(ESLINT_SCOPE, { since: 100, at: T0, busy: 21, limit: 18, cause: "ceiling" });
      wait(OXLINT_SCOPE, { since: 200, at: FRESH_AT, busy: 3, limit: 18, cause: "later" });
    },
  },
  {
    name: "went to fail in the session: after the keying's cut, outside the gaps",
    store: "current",
    shell: SESSION,
    build: (s) => {
      register(s, 2, [[4, 6]]);
      const lint = s.lint();
      keyed(lint, ESLINT_SCOPE);
      transition(lint, "src/f3.ts", "first-seen-fail", 3);
      writeKeying(lint.meta, WORKTREE, { mode: "config", revision: 3, at: at(3), transition: 1 });
      transition(lint, "src/f1.ts", "pass-to-fail", 3);
      transition(lint, "src/f2.ts", "first-seen-fail", 5);
      transition(lint, "src/f4.ts", "pass-to-fail", 7);
      transition(lint, "src/f4.ts", "fail-changed", 8);
      transition(lint, "src/f5.ts", "pass-to-fail", 2);
      transition(lint, "src/f1.ts", "first-seen-fail", 7, "oxlint");
      transition(lint, "src/f6.ts", "pass-to-fail", 7);
      transition(lint, "src/f7.ts", "pass-to-fail", 7);
      transition(lint, "src/f7.ts", "fail-to-pass", 8);
      lint.states.upsertMany([
        state("src/f1.ts", "fail"),
        state("src/f1.ts", "fail", { tool: "oxlint" }),
        state("src/f2.ts", "fail"),
        state("src/f3.ts", "fail"),
        state("src/f4.ts", "fail"),
        state("src/f5.ts", "fail"),
        state("src/f6.ts", "fail", { stale: true }),
        state("src/f7.ts", "fail"),
      ]);
    },
  },
  {
    name: "went to fail: another shell's session reads the oldest registration",
    store: "current",
    shell: OTHER_SESSION,
    build: (s) => {
      register(s, 5);
      const lint = s.lint();
      keyed(lint, ESLINT_SCOPE);
      transition(lint, "src/f1.ts", "pass-to-fail", 6);
      transition(lint, "src/f2.ts", "pass-to-fail", 5);
      lint.states.upsertMany([state("src/f1.ts", "fail"), state("src/f2.ts", "fail")]);
    },
  },
  {
    name: "reasons: no tool lints, the shown reason off, not installed left out",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      writeOff(lint.meta, ESLINT_SCOPE, "no ESLint installed in .");
      writeOff(lint.meta, OXLINT_SCOPE, "oxlint 0.9 is older than 1.0", "oxlint");
      writeReason(lint.meta, failedKey(OXLINT_SCOPE), "oxlint config does not load");
    },
  },
  {
    name: "reasons: both off and shown, the second in toolsOff",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      writeOff(lint.meta, ESLINT_SCOPE, "ESLint 8 is not supported");
      writeOff(lint.meta, OXLINT_SCOPE, "oxlint failed 3 times", "oxlint");
      writeReason(lint.meta, failedKey(ESLINT_SCOPE), "eslint.config.js does not load");
      writeReason(lint.meta, failedKey(OXLINT_SCOPE), "oxlint config does not load");
    },
  },
  {
    name: "reasons: ESLint lints, oxlint's off reasons in toolsOff",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      keyed(lint, ESLINT_SCOPE);
      writeOff(lint.meta, OXLINT_SCOPE, "oxlint failed 3 times", "oxlint");
      lint.states.upsertMany([state("src/a.ts", "pass")]);
    },
  },
  {
    name: "reasons: ESLint lints, oxlint not installed is left out",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      keyed(lint, ESLINT_SCOPE);
      writeOff(lint.meta, OXLINT_SCOPE, "no oxlint installed in .", "oxlint");
    },
  },
  {
    name: "malformed records read as absent",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      lint.states.upsertMany([state("src/a.ts", "pending"), state("src/b.ts", "fail")]);
      lint.meta.set(
        `lint-cursor:${ESLINT_SCOPE}`,
        JSON.stringify({ revision: "1", environment: "e" }),
      );
      lint.meta.set(`lint-cursor:${OXLINT_SCOPE}`, "not json");
      lint.meta.set(`lint-keying:${WORKTREE}`, JSON.stringify({ seq: 1, mode: "later" }));
      lint.meta.set(`lint-quiet:${ESLINT_SCOPE}`, JSON.stringify({ "src/a.ts": true }));
      lint.meta.set(`lint-held:${ESLINT_SCOPE}`, JSON.stringify({ group: "g", at: "later" }));
      lint.meta.set(`lint-release:${ESLINT_SCOPE}`, JSON.stringify(["src/a.ts"]));
      lint.meta.set(cpuWaitKey(ESLINT_SCOPE), "null");
      lint.meta.set(
        cpuWaitKey(OXLINT_SCOPE),
        JSON.stringify({ since: 1, at: FRESH_AT, limit: 18 }),
      );
    },
  },
  {
    name: "a hold whose group holds a lone surrogate",
    store: "current",
    build: (s) => {
      const lint = s.lint();
      keyed(lint, ESLINT_SCOPE);
      lint.states.upsertMany([state("src/p1.ts", "pending")]);
      markHeld(lint.meta, ESLINT_SCOPE, { group: "lint-\ud800", at: "manual" });
      lint.meta.set(`lint-release:${ESLINT_SCOPE}`, JSON.stringify({ "src/p\ud800.ts": "b" }));
    },
  },
  {
    name: "a damaged state row loses the block",
    store: "current",
    build: (s) => {
      s.lint().states.upsertMany([state("src/a.ts", "pass")]);
      const db = new DatabaseSync(lintStorePath(s.commonDir));
      db.exec("UPDATE states SET outcome = 'weird'");
      db.close();
    },
  },
];

async function lintCase(c: LintCase): Promise<GoldenCase> {
  const enabled = c.enabled ?? true;
  const shell = c.shell ?? null;
  const { stores, value } = await withStores(
    { lint: c.store ?? "missing" },
    (s) => {
      s.config({ lint: { enabled } });
      c.build?.(s);
    },
    (s) => lintStatusOf(s.store, WORKTREE, { root: s.root, commonDir: () => s.commonDir }, shell),
  );
  const output = plain(value) as { lint?: { since?: "session" | "oldest" | null } };
  const rust = c.rustOutput?.(output.lint?.since ?? null);
  return {
    kind: "lintStatus",
    name: c.name,
    input: {
      stores,
      worktreeId: WORKTREE,
      lintEnabled: enabled,
      shell,
      ...(rust === undefined ? {} : { rustOutput: rust }),
    },
    output,
  };
}

export const lintGroup: CaseGroup = {
  group: "lint",
  kinds: ["lintStatus"],
  cases: async () => {
    const out: GoldenCase[] = [];
    for (const c of CASES) out.push(await lintCase(c));
    return out;
  },
};
