import { shareRecord } from "../../../src/core/code/coverage/parts.js";
import { COVERAGE_RECORD_VERSION } from "../../../src/core/code/coverage/record.js";
import { lintFingerprint } from "../../../src/core/lint/fingerprint.js";
import type { CodeCheckId } from "../../../src/core/types/code.js";
import type { LintCheckId, LintFinding } from "../../../src/core/types/lint.js";
import { at, CONSUMER, KEY, WORKTREE } from "./fixture.js";
import type { OpenedStores } from "./stores.js";

/* Row 032-03: `code.sqlite` and `lint.sqlite` rows, through their stores' repositories. */

const CODE_CHECK: CodeCheckId = {
  kind: "code",
  path: "src/ledger.ts",
  qualifiedName: "Ledger.settle",
  occurrence: 0,
};

export async function writeCodeRows({ code }: OpenedStores): Promise<void> {
  code.files.upsertMany(WORKTREE, [
    {
      path: "src/ledger.ts",
      blob: "b1",
      language: "typescript",
      counterVersion: 1,
      size: 120,
      revision: 1,
    },
  ]);
  code.counts.put(
    {
      blob: "b1",
      language: "typescript",
      counterVersion: 1,
      functions: [
        {
          qualifiedName: "Ledger.settle",
          occurrence: 0,
          range: { startLine: 2, startColumn: 3, endLine: 9, endColumn: 4 },
          bodyHash: "body-b1",
          complexity: 23,
          decisions: { if: 22 },
        },
      ],
      errors: [],
    },
    at(14),
  );
  code.states.upsertMany([
    {
      worktreeId: WORKTREE,
      check: CODE_CHECK,
      measure: "complexity",
      outcome: "fail",
      value: 23,
      threshold: 20,
      countedAt: 1,
      blob: "b1",
      changedAt: 1,
    },
  ]);
  code.transitions.append([
    {
      worktreeId: WORKTREE,
      check: CODE_CHECK,
      measure: "complexity",
      threshold: 20,
      at: at(15),
      kind: "first-seen-fail",
      from: null,
      to: "fail",
      fromValue: null,
      toValue: 23,
      revision: 1,
    },
  ]);
  const consumer = CONSUMER;
  code.views.writeMany(consumer, [
    {
      check: CODE_CHECK,
      measure: "complexity",
      outcome: "fail",
      threshold: 20,
      told: "full",
      toldAt: at(16),
    },
  ]);
  const bits = (lines: number[]) => {
    const bytes = new Uint8Array(2);
    for (const line of lines) {
      const i = (line - 1) >> 3;
      bytes[i] = (bytes[i] ?? 0) | (1 << ((line - 1) & 7));
    }
    return Buffer.from(bytes).toString("base64");
  };
  const record = {
    v: 1,
    sources: [
      {
        path: "src/ledger.ts",
        blob: "b1",
        lines: bits([1, 2, 3, 4]),
        covered: bits([1, 2]),
        functions: [[2, 3, 9, 4, 1]],
      },
    ],
    unread: ["src/unread.ts"],
  } as const;
  const key = { resultKey: KEY, providerVersion: COVERAGE_RECORD_VERSION };
  await code.coverage.putParts(key, shareRecord(record, COVERAGE_RECORD_VERSION), at(17));
}

const LINT_CHECK: LintCheckId = { kind: "lint", path: "src/ledger.ts", tool: "eslint" };

export function writeLintRows({ lint }: OpenedStores): void {
  const finding: LintFinding = {
    rule: "no-unused-vars",
    message: "'count' is assigned a value but never used.",
    severity: "error",
    line: 4,
    column: 1,
    lineHash: "line-hash-4",
  };
  const fingerprint = lintFingerprint([finding]);
  lint.results.put(
    {
      check: LINT_CHECK,
      key: "lint-key-1",
      outcome: "fail",
      findings: [finding],
      fingerprint,
      toolVersion: "10.13.0",
      lintedAt: at(18),
    },
    at(18),
  );
  lint.states.upsertMany([
    {
      worktreeId: WORKTREE,
      check: LINT_CHECK,
      outcome: "fail",
      judged: { key: "lint-key-1", outcome: "fail", fingerprint, blob: "b1", revision: 1 },
      stale: false,
      reason: null,
      changedAt: 1,
    },
  ]);
  lint.transitions.append([
    {
      worktreeId: WORKTREE,
      check: LINT_CHECK,
      kind: "first-seen-fail",
      added: [finding],
      removed: [],
      revision: 1,
      at: at(19),
    },
  ]);
  const consumer = CONSUMER;
  lint.views.writeMany(consumer, [
    { check: LINT_CHECK, outcome: "fail", fingerprint, told: "full", toldAt: at(19) },
  ]);
}
