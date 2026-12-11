import type { CodeStore } from "../../../src/core/code/store/types.js";
import { readPolicy } from "../../../src/core/daemon/policy.js";
import type { ShellSession } from "../../../src/core/delivery/code-since.js";
import { registeredMetaKey } from "../../../src/core/delivery/registered.js";
import { codeStatusOf } from "../../../src/core/status/code-status.js";
import type { CodeCheckId, CodeMeasure } from "../../../src/core/types/code.js";
import { at, CONSUMER, T0, WORKTREE } from "../store/fixture.js";
import type { GoldenCase } from "./case.js";
import type { CaseStores, SideStore } from "./fixture.js";
import { goldenCase, registered } from "./sections-store.js";

/*
 * Row 032-14: the `code` block (`codeStatusOf`), in every code store state.
 * The policy keys it reads are recorded as input (row 032-11's), with
 * whether `squeal.config.json` itself sets `crap.enabled` and
 * `coverage.untested` (`setWithoutCoverage` reads the file). An older store
 * TypeScript migrates in place; Rust leaves the block out (spec 032 D8),
 * recorded as `rustOutput`.
 */

const SESSION: ShellSession = { session: CONSUMER.sessionId, agent: null };

const check = (path: string, name: string): CodeCheckId => ({
  kind: "code",
  path,
  qualifiedName: name,
  occurrence: 0,
});

interface CodeCase {
  readonly name: string;
  readonly config: unknown;
  readonly store: SideStore;
  readonly shell?: ShellSession | null;
  /** `false`: the worktree resolves no common dir. */
  readonly commonDir?: boolean;
  readonly build?: (s: CaseStores) => void | Promise<void>;
  readonly rustOutput?: unknown;
}

/** The policy keys the block reads, and what the file itself sets. */
function codePolicy(root: string, config: unknown) {
  const p = readPolicy(root);
  const file =
    typeof config === "object" && config !== null
      ? (config as Record<string, Record<string, unknown>>)
      : {};
  return {
    complexityEnabled: p.complexity.enabled,
    threshold: p.complexity.threshold,
    coverageEnabled: p.coverage.enabled,
    crapEnabled: p.crap.enabled,
    coverageUntested: p.coverage.untested,
    crapThreshold: p.crap.threshold,
    notRead: [...p.vitest.exclude, ...p.vitest.excludeProjects],
    fileSetsCrap: file.crap?.enabled === true,
    fileSetsUntested: file.coverage?.untested === true,
  };
}

const codeCase = (c: CodeCase): Promise<GoldenCase> =>
  goldenCase(
    "code",
    c.name,
    { code: c.store },
    async (s) => {
      registered(s.store, 3);
      s.config(c.config);
      await c.build?.(s);
    },
    (s) => {
      const shell = c.shell ?? null;
      const at = { root: s.root, commonDir: () => (c.commonDir === false ? null : s.commonDir) };
      return {
        input: {
          policy: codePolicy(s.root, c.config),
          hasCommonDir: c.commonDir !== false,
          shell,
          ...(c.rustOutput === undefined ? {} : { rustOutput: c.rustOutput }),
        },
        output: codeStatusOf(s.store, WORKTREE, at, shell),
      };
    },
  );

/** Registers the fixture's consumer, its changes counting after revision `since`. */
function register(s: CaseStores, since: number): void {
  s.store.consumers.register(CONSUMER, at(1));
  const slot = `${CONSUMER.sessionId}\n${CONSUMER.agentId}`;
  s.store.meta.set(
    registeredMetaKey(WORKTREE),
    JSON.stringify({ [slot]: { since, gaps: [], scanned: T0 } }),
  );
}

function file(code: CodeStore, path: string, blob: string, how: { tooBig?: boolean } = {}) {
  code.files.upsertMany(WORKTREE, [
    {
      path,
      blob,
      language: "typescript",
      counterVersion: 1,
      size: 100,
      revision: 1,
      ...(how.tooBig ? { tooBig: true } : {}),
    },
  ]);
}

function counted(code: CodeStore, blob: string, errors: unknown[] = []) {
  code.counts.put(
    { blob, language: "typescript", counterVersion: 1, functions: [], errors } as never,
    at(2),
  );
}

function codeState(
  code: CodeStore,
  id: CodeCheckId,
  measure: CodeMeasure,
  outcome: "pass" | "fail" | "unknown" | "pending",
) {
  code.states.upsertMany([
    {
      worktreeId: WORKTREE,
      check: id,
      measure,
      outcome,
      value: outcome === "fail" ? 30 : 1,
      threshold: 20,
      countedAt: 1,
      blob: "b1",
      changedAt: 1,
    },
  ]);
}

function wentTo(code: CodeStore, id: CodeCheckId, to: "fail" | "pass", revision: number) {
  code.transitions.append([
    {
      worktreeId: WORKTREE,
      check: id,
      measure: "complexity",
      threshold: 20,
      at: at(revision),
      kind: to === "fail" ? "pass-to-fail" : "fail-to-pass",
      from: to === "fail" ? "pass" : "fail",
      to,
      fromValue: 1,
      toValue: 30,
      revision,
    },
  ]);
}

/** Files counted, to count, too big and one the counter failed on; states over and in parse errors. */
function judged(s: CaseStores): void {
  const code = s.code();
  file(code, "src/a.ts", "b1");
  file(code, "src/b.ts", "b2");
  file(code, "src/c.ts", "b3");
  file(code, "src/big.ts", "b4", { tooBig: true });
  file(code, "src/broken.ts", "b5");
  counted(code, "b1");
  counted(code, "b2", [{ message: "parse error" }]);
  code.meta.set(
    `uncountable:${WORKTREE}`,
    JSON.stringify({ "src/broken.ts": { blob: "b5", error: "boom", retryAt: null } }),
  );
  const early = check("src/a.ts", "early");
  const late = check("src/a.ts", "late");
  const passed = check("src/a.ts", "passed");
  codeState(code, early, "complexity", "fail");
  codeState(code, late, "complexity", "fail");
  codeState(code, passed, "complexity", "pass");
  codeState(code, check("src/b.ts", "unknown"), "complexity", "unknown");
  wentTo(code, early, "fail", 1);
  wentTo(code, late, "fail", 3);
  wentTo(code, passed, "fail", 3);
  wentTo(code, passed, "pass", 3);
}

const COVERAGE_ON = { complexity: { enabled: true }, coverage: { enabled: true } };

function summary(
  s: CaseStores,
  files: Record<string, unknown>,
  extra: Record<string, unknown> = {},
) {
  s.code().meta.set(`coverage:${WORKTREE}`, JSON.stringify({ v: 1, since: 2, files, ...extra }));
}

function covered(s: CaseStores): void {
  judged(s);
  const code = s.code();
  codeState(code, check("src/a.ts", "crappy"), "crap", "fail");
  codeState(code, check("src/a.ts", "bare"), "uncovered", "fail");
  codeState(code, check("src/a.ts", "bare2"), "uncovered", "fail");
  codeState(code, check("src/a.ts", "ok"), "uncovered", "pass");
  summary(
    s,
    {
      "src/a.ts": { state: "judged" },
      "src/b.ts": { state: "pending", reason: "run" },
      "src/c.ts": { state: "pending", reason: "imports" },
      "src/d.ts": { state: "pending", reason: "imports" },
      "src/e.ts": { state: "pending", reason: "record" },
      "src/f.ts": { state: "unknown", cause: "skipped" },
      "src/g.ts": { state: "unknown", cause: "no-record" },
      "src/h.ts": { state: "unknown", cause: "skipped" },
      "src/i.ts": { state: "unknown" },
      "src/j.ts": "not an object",
    },
    { withoutImports: 4 },
  );
}

const CASES: readonly CodeCase[] = [
  {
    name: "complexity off: no block, the store unread",
    config: { complexity: { enabled: false } },
    store: "current",
    build: judged,
  },
  {
    name: "no common dir: no block",
    config: { complexity: { enabled: true } },
    store: "current",
    commonDir: false,
    build: judged,
  },
  {
    name: "store missing: the zero block",
    config: { complexity: { enabled: true, threshold: 15 } },
    store: "missing",
    shell: SESSION,
    build: (s) => register(s, 2),
  },
  {
    name: "store missing, coverage off with its checks set: withoutCoverage",
    config: {
      complexity: { enabled: true },
      coverage: { enabled: false, untested: true },
      crap: { enabled: true },
    },
    store: "missing",
  },
  { name: "store newer: no block", config: { complexity: { enabled: true } }, store: "newer" },
  {
    name: "store older: TypeScript migrates it, Rust cannot (D8)",
    config: { complexity: { enabled: true } },
    store: "older",
    rustOutput: {},
  },
  { name: "an empty store", config: { complexity: { enabled: true } }, store: "current" },
  {
    name: "counts, files and could not count, no session",
    config: { complexity: { enabled: true } },
    store: "current",
    build: judged,
  },
  {
    name: "went over in this session",
    config: { complexity: { enabled: true } },
    store: "current",
    shell: SESSION,
    build: (s) => {
      judged(s);
      register(s, 2);
    },
  },
  {
    name: "another shell: since the oldest registration",
    config: { complexity: { enabled: true } },
    store: "current",
    shell: { session: "session-elsewhere", agent: null },
    build: (s) => {
      judged(s);
      register(s, 0);
    },
  },
  { name: "coverage on, no summary yet", config: COVERAGE_ON, store: "current", build: judged },
  {
    name: "coverage on: crap, untested, waits, unknown causes, not read",
    config: {
      ...COVERAGE_ON,
      crap: { threshold: 25 },
      vitest: { exclude: ["e2e/**"], excludeProjects: ["slow"] },
    },
    store: "current",
    build: covered,
  },
  {
    name: "coverage on, crap off: its checks named",
    config: { ...COVERAGE_ON, crap: { enabled: false } },
    store: "current",
    build: covered,
  },
  {
    name: "coverage on, both checks off",
    config: {
      complexity: { enabled: true },
      coverage: { enabled: true, untested: false },
      crap: { enabled: false },
    },
    store: "current",
    build: covered,
  },
  {
    name: "lone surrogates in vitest.exclude and excludeProjects show in notRead",
    config: {
      ...COVERAGE_ON,
      vitest: { exclude: ["\ud800", "e2e/**"], excludeProjects: ["\udc00"] },
    },
    store: "current",
    build: (s) => {
      judged(s);
      summary(s, {});
    },
  },
  {
    name: "a lone surrogate as an unknown cause is its own key",
    config: COVERAGE_ON,
    store: "current",
    build: (s) => {
      judged(s);
      summary(s, {
        "src/a.ts": { state: "unknown", cause: "\ud800" },
        "src/b.ts": { state: "unknown", cause: "\ud801" },
        "src/c.ts": { state: "unknown", cause: ["x", null, "\ud800"] },
      });
    },
  },
  {
    name: "a summary this release cannot read: no coverage part",
    config: COVERAGE_ON,
    store: "current",
    build: (s) => {
      judged(s);
      s.code().meta.set(`coverage:${WORKTREE}`, JSON.stringify({ v: 2, since: 1, files: {} }));
    },
  },
  {
    name: "a summary entry that is null loses the block",
    config: COVERAGE_ON,
    store: "current",
    build: (s) => {
      judged(s);
      summary(s, { "src/a.ts": null });
    },
  },
];

export async function codeCases(): Promise<GoldenCase[]> {
  const out: GoldenCase[] = [];
  for (const c of CASES) out.push(await codeCase(c));
  return out;
}
