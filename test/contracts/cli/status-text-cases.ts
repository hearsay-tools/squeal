import { NOW } from "../../status/slow-tier-seed.js";
import type { CliCase } from "./cases.js";
import { ONE, sessionsRecipe, TWO } from "./code-sessions.js";
import { deadDaemonRecipe } from "./code-stores.js";
import {
  antigravityHome,
  deadDaemonNewFileRecipe,
  emptyRecipe,
  fallBackRecipe,
  gitOverflowRecipe,
  loneSurrogateNotesRecipe,
  outsideRecipe,
  sigtermGitPath,
} from "./status-recipes.js";

/*
 * Row 032-22: pathless text `status`, `status --full` and `status --notes`
 * (spec 032 D10), on every recipe of the `status --json` cases, then the
 * worktree states only text reads: the no-daemon notice in a dirty git
 * worktree, a harness shell of each harness, and a fall-back change in
 * Warsaw.
 */

const PLUGIN_ROOT = "/opt/squeal plugin";

const FORMS = [
  ["text", ["status"]],
  ["full", ["status", "--full"]],
  ["notes", ["status", "--notes"]],
] as const;

/**
 * Each `status --json` case's recipe in each text form, but the timed ones
 * (`hold`), whose check reads stdout as JSON (`status-holds.ts`).
 */
function fromJson(cases: readonly CliCase[]): CliCase[] {
  return cases
    .filter((c) => c.argv.length === 2 && c.hold === undefined)
    .flatMap((c) =>
      FORMS.map(([form, argv]) => ({
        ...c,
        id: c.id.replace(/^status-json-/, `status-${form}-`),
        argv,
      })),
    );
}

/** An Antigravity home made once, when a run first reads the case's environment. */
function antigravityEnv(
  ...home: Parameters<typeof antigravityHome>
): Readonly<Record<string, string>> {
  let made: string | undefined;
  return {
    ANTIGRAVITY_CONVERSATION_ID: "c-1",
    PLUGIN_ROOT,
    get HOME() {
      made ??= antigravityHome(...home);
      return made;
    },
  };
}

/** A `PATH` with a `git` that exits 0 on `SIGTERM`, made once, when a run first reads it. */
function sigtermGitEnv(): Readonly<Record<string, string>> {
  let path: string | undefined;
  return {
    get PATH() {
      path ??= sigtermGitPath();
      return path;
    },
  };
}

/** A text case in each form. */
const each = (id: string, recipe: () => string, more: Partial<CliCase> = {}): CliCase[] =>
  FORMS.map(([form, argv]) => ({ id: `status-${form}-${id}`, argv, nowMs: NOW, recipe, ...more }));

/** A text case in the default form. */
const one = (id: string, recipe: () => string, more: Partial<CliCase> = {}): CliCase => ({
  id: `status-text-${id}`,
  argv: ["status"],
  nowMs: NOW,
  recipe,
  ...more,
});

/** The text cases: `json`'s recipes (the `status --json` cases), then text's own. */
export const statusTextCases = (json: readonly CliCase[]): CliCase[] => [
  ...fromJson(json),
  // Spec 026 D2.4: no daemon, a file the stat cache holds gone, and files git lists untracked.
  ...each("dead-daemon-hashes", deadDaemonRecipe(true)),
  // Review wave-3c B2: stopped commands sorted as JavaScript strings.
  ...each("lone-surrogate-notes", loneSurrogateNotesRecipe),
  // Review wave-3c-r2 B3: git exits 0 on the deadline's SIGTERM, so its listing counts.
  one("dead-daemon-git-sigterm-exit-0", deadDaemonNewFileRecipe, {
    env: sigtermGitEnv(),
    ownProcess: true,
  }),
  // Review wave-3c B3: git's output past 1 MiB is no answer, so no notice.
  one("dead-daemon-git-overflow", gitOverflowRecipe),
  // Spec 002 D6: a Codex session no consumer registered, the command `PLUGIN_ROOT`'s CLI.
  one("codex-unregistered", emptyRecipe, {
    env: { CODEX_SESSION_ID: "s-codex", PLUGIN_ROOT },
  }),
  one("codex-registered", sessionsRecipe, { env: { CODEX_SESSION_ID: TWO, PLUGIN_ROOT } }),
  one("codex-outside", outsideRecipe, { env: { CODEX_SESSION_ID: "s-codex", PLUGIN_ROOT } }),
  // The command names TypeScript's bundle: decided at cutover (KNOWN gap).
  one("codex-bundle", emptyRecipe, { env: { CODEX_SESSION_ID: "s-codex" } }),
  one("pi", emptyRecipe, { env: { PI_SESSION_ID: "s-pi" } }),
  one("opencode-session", emptyRecipe, { env: { OPENCODE_SESSION_ID: "s-oc" } }),
  // OpenCode without its plugin: the command stays `squeal`.
  one("opencode-no-plugin", emptyRecipe, { env: { OPENCODE: "1" } }),
  one("opencode-not-set-up", outsideRecipe, { env: { OPENCODE: "1" } }),
  one("antigravity-no-plugin", emptyRecipe, {
    env: { ANTIGRAVITY_CONVERSATION_ID: "c-1", PLUGIN_ROOT, HOME: "/nonexistent-home" },
  }),
  one("antigravity-disabled", emptyRecipe, { env: antigravityEnv(false) }),
  one("antigravity-enabled", emptyRecipe, { env: antigravityEnv(true) }),
  // Review wave-3c B2: a manifest version of one lone surrogate is a nonempty string.
  one("antigravity-lone-surrogate-version", emptyRecipe, {
    env: antigravityEnv(null, { version: "\ud800", disabled: true }),
  }),
  one("claude-code-registered", sessionsRecipe, { env: { CLAUDE_CODE_SESSION_ID: ONE } }),
  // Review wave 3: each batch's end in the local zone, 02:30:00 twice in Warsaw
  // (`status-<form>-fall-back-warsaw`, from the `--json` case), 00:30:00 and 01:30:00 in UTC.
  one("fall-back-utc", fallBackRecipe, { env: { TZ: "UTC" }, ownProcess: true }),
];
