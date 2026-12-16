import { check, state } from "../../status/helpers.js";
import { FAST, NOW, SLOW_A, seed } from "../../status/slow-tier-seed.js";
import { CHECKS_CASES } from "./checks-cases.js";
import { CI_CASES } from "./ci-cases.js";
import { CI_READ_CASES } from "./ci-read-cases.js";
import {
  codeRecipe,
  coverageRecipe,
  filesRecipe,
  localeRecipe,
  sortRecipe,
} from "./code-recipes.js";
import { ONE, sessionsRecipe, TWO } from "./code-sessions.js";
import {
  codeMissingRecipe,
  codeVersionRecipe,
  complexityOffRecipe,
  deadDaemonRecipe,
  noStoreRecipe,
} from "./code-stores.js";
import type { Ran } from "./parity.js";
import { POOL_CASES } from "./pool-cases.js";
import { PUBLIC_CASES } from "./public-cases.js";
import { STATUS_CASES } from "./status-cases.js";
import type { Hold } from "./status-holds.js";
import { outsideRecipe } from "./status-recipes.js";

/*
 * Spec 032 D7: the parity cases. A case is a store recipe built with
 * today's fixtures, the argv after `squeal`, and a pinned clock. The
 * parity test runs each through TypeScript's `main()` in process and
 * through `$SQUEAL_BIN`, and compares stdout bytes and the exit code.
 * Its contract test id is `cli/<id>` (`../binary-gaps.ts`).
 */

/** Cases needing per-test paths, independent writer checkouts or side-effect checks. */
export interface CliFixture {
  readonly cwd: string;
  readonly env?: Readonly<Record<string, string>>;
  /** Supply a fresh checkout for TypeScript after the binary has run. */
  reference?(): string;
  /** Assert the fixture was exercised as intended, after each run. */
  verify?(cwd: string, result: Ran): void;
}

export interface CliCase {
  /** Unique; names the case in the gap list as `cli/<id>`. */
  readonly id: string;
  /** The arguments after `squeal`. */
  readonly argv: readonly string[];
  /** The clock both sides read: `now` in process, `SQUEAL_TEST_NOW_MS` for the binary. */
  readonly nowMs: number;
  /** Builds the fixture and returns its working directory or the full setup. */
  recipe(): string | CliFixture;
  /**
   * Variables both sides run with, beyond this process's: a harness's
   * session variable. Every one `SESSION_VARIABLES` names is unset otherwise.
   */
  readonly env?: Readonly<Record<string, string>>;
  /**
   * The locale variables ICU reads (`LOCALE_VARIABLES`): with it, both
   * sides run with exactly these set, `""` set but empty, the others unset,
   * and TypeScript runs in a process of its own (`ts-main.ts`), since ICU
   * reads them once when Node starts. Without it, both inherit this process's.
   */
  readonly locale?: Readonly<Partial<Record<LocaleVariable, string>>>;
  /**
   * TypeScript runs in a process of its own (`ts-main.ts`): for a case whose
   * child inherits stdio, needs its own environment or names this runtime's version, which TypeScript
   * in the test process reads as the fixed test version
   * (`test/fixed-version.ts`) and a process of its own reads from
   * `package.json`, as the binary does.
   */
  readonly ownProcess?: boolean;
  /** Also compare diagnostic bytes, e.g. to distinguish a usage error from missing dispatch. */
  readonly compareStderr?: boolean;
  /**
   * Timing: a lock taken before each side's run and released after it; the
   * side must end under it and leave the locked section out
   * (`status-holds.ts`).
   */
  readonly hold?: (cwd: string) => Hold;
}

/**
 * The variables Node's ICU reads for the default locale, in its order: the
 * first one set wins, and an empty one is the root locale (`und`).
 * `LC_COLLATE`, `LC_CTYPE` and `LANGUAGE` are not read (Node 22.19 and 26.13,
 * `rust/crates/squeal-code/NOTES.md`).
 */
export const LOCALE_VARIABLES = ["LC_ALL", "LC_MESSAGES", "LANG"] as const;
export type LocaleVariable = (typeof LOCALE_VARIABLES)[number];

/**
 * The variables that name the harness a shell runs in, read by
 * `waitConsumer` and `statusCommand`, and the plugin directories the
 * command names read. Both sides run with them unset unless the case sets one.
 */
export const SESSION_VARIABLES = [
  "CLAUDE_CODE_SESSION_ID",
  "CODEX_SESSION_ID",
  "ANTIGRAVITY_CONVERSATION_ID",
  "OPENCODE_SESSION_ID",
  "OPENCODE_AGENT_ID",
  "PI_SESSION_ID",
  "PLUGIN_DATA",
  "PLUGIN_ROOT",
] as const;

/**
 * The main worktree at revision 2 with a live daemon (heartbeat a second
 * before the clock), three keyed test files, one known failure and one pass.
 */
function statusRecipe(): string {
  const { repo, store } = seed();
  store.knownStates.upsertMany([
    state(repo.mainId, check(FAST, "adds"), { observedAt: NOW - 5_000 }),
    state(repo.mainId, check(SLOW_A, "settles"), {
      outcome: "fail",
      observedAt: NOW - 4_000,
      summary: "expected 401, received 500",
      fingerprint: "f1",
    }),
  ]);
  return repo.main;
}

/** `code` and `code --json` on one recipe, as `code-<id>` and `code-<id>-json`. */
function both(id: string, recipe: () => string, more: Partial<CliCase> = {}): CliCase[] {
  const argv = more.argv ?? [];
  return [
    { id: `code-${id}`, nowMs: NOW, recipe, ...more, argv: ["code", ...argv] },
    { id: `code-${id}-json`, nowMs: NOW, recipe, ...more, argv: ["code", ...argv, "--json"] },
  ];
}

export const CASES: readonly CliCase[] = [
  ...PUBLIC_CASES,
  ...POOL_CASES,
  { id: "status-json", argv: ["status", "--json"], nowMs: NOW, recipe: statusRecipe },
  ...STATUS_CASES,
  { id: "code-json", argv: ["code", "--json"], nowMs: NOW, recipe: codeRecipe },
  { id: "code", argv: ["code"], nowMs: NOW, recipe: codeRecipe },
  ...both("files", filesRecipe),
  ...both("sort", sortRecipe),
  ...both("coverage", () => coverageRecipe()),
  // Review wave 2, B1: an empty `LC_ALL` or `LC_MESSAGES` is the root locale and hides `LANG`.
  ...both("locale-pl", localeRecipe, { locale: { LANG: "pl_PL.UTF-8" } }),
  ...both("locale-empty-lc-all", localeRecipe, { locale: { LC_ALL: "", LANG: "pl_PL.UTF-8" } }),
  ...both("locale-empty-lc-messages", localeRecipe, {
    locale: { LC_MESSAGES: "", LANG: "pl_PL.UTF-8" },
  }),
  {
    id: "code-coverage-untested",
    argv: ["code"],
    nowMs: NOW,
    recipe: () => coverageRecipe(["uncovered"], false),
  },
  {
    id: "code-coverage-none-on",
    argv: ["code"],
    nowMs: NOW,
    recipe: () => coverageRecipe([], false),
  },
  {
    id: "code-coverage-older",
    argv: ["code"],
    nowMs: NOW,
    recipe: () => coverageRecipe(undefined, false),
  },
  ...both("changed", sessionsRecipe, { argv: ["--changed"] }),
  ...both("told", sessionsRecipe, { argv: ["--told"] }),
  { id: "code-changed-no-session", argv: ["code", "--changed"], nowMs: NOW, recipe: codeRecipe },
  {
    id: "code-told-no-session-json",
    argv: ["code", "--told", "--json"],
    nowMs: NOW,
    recipe: codeRecipe,
  },
  // Spec 032 D10: a harness's session variable picks the shell's session.
  {
    id: "code-told-claude-code",
    argv: ["code", "--told"],
    nowMs: NOW,
    recipe: sessionsRecipe,
    env: { CLAUDE_CODE_SESSION_ID: ONE },
  },
  {
    id: "code-told-codex-json",
    argv: ["code", "--told", "--json"],
    nowMs: NOW,
    recipe: sessionsRecipe,
    env: { CODEX_SESSION_ID: TWO },
  },
  {
    id: "code-changed-codex",
    argv: ["code", "--changed"],
    nowMs: NOW,
    recipe: sessionsRecipe,
    env: { CODEX_SESSION_ID: TWO },
  },
  {
    id: "code-changed-antigravity-json",
    argv: ["code", "--changed", "--json"],
    nowMs: NOW,
    recipe: sessionsRecipe,
    env: { ANTIGRAVITY_CONVERSATION_ID: TWO },
  },
  {
    id: "code-told-unregistered",
    argv: ["code", "--told"],
    nowMs: NOW,
    recipe: sessionsRecipe,
    env: { CLAUDE_CODE_SESSION_ID: "s-gone" },
  },
  ...both("no-store", noStoreRecipe),
  ...both("outside", outsideRecipe),
  ...both("complexity-off", complexityOffRecipe),
  ...both("code-store-missing", codeMissingRecipe),
  ...both("code-store-newer", codeVersionRecipe(2)),
  { id: "code-code-store-older", argv: ["code"], nowMs: NOW, recipe: codeVersionRecipe(null) },
  { id: "code-dead-daemon", argv: ["code"], nowMs: NOW, recipe: deadDaemonRecipe(false) },
  { id: "code-dead-daemon-hashes", argv: ["code"], nowMs: NOW, recipe: deadDaemonRecipe(true) },
  {
    id: "code-dead-daemon-hashes-json",
    argv: ["code", "--json"],
    nowMs: NOW,
    recipe: deadDaemonRecipe(true),
  },
  { id: "code-stale-heartbeat", argv: ["code"], nowMs: NOW + 11_000, recipe: codeRecipe },
  { id: "code-unknown-option", argv: ["code", "--nope"], nowMs: NOW, recipe: codeRecipe },
  {
    id: "code-changed-and-told",
    argv: ["code", "--changed", "--told"],
    nowMs: NOW,
    recipe: codeRecipe,
  },
  ...CI_CASES,
  ...CI_READ_CASES,
  ...CHECKS_CASES,
];

/** The case's contract test id in `BINARY_GAPS`. */
export const caseTestId = (c: CliCase): string => `cli/${c.id}`;
