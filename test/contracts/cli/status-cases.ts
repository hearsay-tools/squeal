import { NOW, SLOW_POLICY } from "../../status/slow-tier-seed.js";
import type { CliCase } from "./cases.js";
import { ONE, sessionsRecipe } from "./code-sessions.js";
import { codeVersionRecipe, noStoreRecipe } from "./code-stores.js";
import { holdOptionalStore } from "./status-holds.js";
import { statusTextCases } from "./status-text-cases.js";
import {
  codeLintRecipe,
  configRecipe,
  damagedStoreRecipe,
  deadMarksRecipe,
  emptyRecipe,
  fallBackRecipe,
  failuresRecipe,
  heldLockRecipe,
  lintOlderRecipe,
  localeRecipe,
  noStoreConfigRecipe,
  notesRecipe,
  outsideRecipe,
  recoveredRecipe,
  sharedRecipe,
  storeVersionRecipe,
  unreadableHeadRecipe,
  unregisteredRecipe,
} from "./status-recipes.js";

/*
 * Row 032-08: pathless `status --json` in each worktree state the brief
 * lists (spec 032 D7, D10 1b). The seeded slow-tier worktree is
 * `status-json` in `cases.ts`.
 */

const argv = ["status", "--json"];
const at = (id: string, recipe: () => string, more: Partial<CliCase> = {}): CliCase => ({
  id: `status-json-${id}`,
  argv,
  nowMs: NOW,
  recipe,
  ...more,
});

const JSON_CASES: readonly CliCase[] = [
  at("empty", emptyRecipe),
  at("unregistered", unregisteredRecipe),
  at("outside", outsideRecipe),
  at("no-store", noStoreRecipe),
  // `ignoredConfig` names this runtime's version: TypeScript reads it in a process of its own.
  at("no-store-config-problems", noStoreConfigRecipe, { ownProcess: true }),
  at("newer-store", storeVersionRecipe(2)),
  at("older-store", storeVersionRecipe(0)),
  at("held-lock", heldLockRecipe),
  // The heartbeat is past its grace: presence asks the lock, which this process holds.
  at("held-lock-late-heartbeat", heldLockRecipe, { nowMs: NOW + 60_000 }),
  at("dead-marks", deadMarksRecipe),
  at("failures", failuresRecipe),
  at("recovered", recoveredRecipe),
  at("daemon-notes", notesRecipe),
  at("code-lint", codeLintRecipe),
  at("config-problems", configRecipe({ ...SLOW_POLICY, runner: { timeoutMs: "soon" } })),
  at("unknown-key", configRecipe({ ...SLOW_POLICY, nope: true }), { ownProcess: true }),
  at("locale-pl", localeRecipe, { locale: { LC_ALL: "pl_PL.UTF-8" } }),
  at("locale-en", localeRecipe, { locale: { LC_ALL: "en_US.UTF-8" } }),
  at("claude-code", sessionsRecipe, { env: { CLAUDE_CODE_SESSION_ID: ONE } }),
  // Spec 032 D8: TypeScript migrates an older code or lint store and reads it; Rust writes none.
  at("code-store-older", codeVersionRecipe(null)),
  at("lint-store-older", lintOlderRecipe),
  // Review wave 2d B1: what TypeScript's read throws, as `String(error)` words it.
  at("unreadable-head", unreadableHeadRecipe),
  at(
    "malformed-run",
    damagedStoreRecipe("UPDATE runs SET test_files = 'not JSON' WHERE id = 'r'", {
      inFlight: true,
    }),
  ),
  // Review wave 2d round 2: V8 quotes half the emoji, a lone surrogate `JSON.stringify` escapes.
  at(
    "malformed-run-surrogate",
    damagedStoreRecipe("UPDATE runs SET test_files = '💥' WHERE id = 'r'", { inFlight: true }),
  ),
  at("missing-runs-table", damagedStoreRecipe("DROP TABLE runs")),
  // A prepare error: SQLite's message alone, without the SQL and offset.
  at(
    "renamed-runs-column",
    damagedStoreRecipe("ALTER TABLE runs RENAME COLUMN worktree_id TO hidden_worktree_id", {
      inFlight: true,
    }),
  ),
  at("unknown-trigger", damagedStoreRecipe("UPDATE revisions SET trigger = 'bogus'")),
  // Review wave 2d B2, timing: an optional store locked past its busy timeout is left out.
  at("lint-store-locked", codeLintRecipe, { hold: holdOptionalStore("lint") }),
  at("code-store-locked", codeLintRecipe, { hold: holdOptionalStore("code") }),
  at("shared", sharedRecipe(false)),
  // Spec 032 D10: TypeScript reads the pinned Node (`pinnedNode`, which may start Node binaries).
  at("shared-node-differs", sharedRecipe(true)),
  // Row 032-22 (review wave 3): two batches ending at 02:30 in Warsaw across the fall-back
  // change group as one; TypeScript reads `TZ` at its start, so it runs in a process of its own.
  at("fall-back-warsaw", fallBackRecipe, { env: { TZ: "Europe/Warsaw" }, ownProcess: true }),
  // `--full` reads every import (`importsDetail("all")`), which `--json` prints as `imports`.
  { ...at("full-shared", sharedRecipe(false)), argv: ["status", "--json", "--full"] },
];

/** The `status --json` cases, then the text cases on their recipes and text's own (row 032-22). */
export const STATUS_CASES: readonly CliCase[] = [...JSON_CASES, ...statusTextCases(JSON_CASES)];
