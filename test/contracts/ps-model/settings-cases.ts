import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { daemonExits, readPolicy } from "../../../src/core/daemon/policy.js";
import { keyingDeferred } from "../../../src/core/scheduler/deferred-keying.js";
import { stringify } from "./host.js";

/*
 * Row 032-20: the daemon settings `squeal ps` shows (`settingsOf` in
 * `ps/work.ts`): the exits `daemonExits` resolves (spec 026 D2.2), which
 * read `keyingDeferred` (D1), and `runner.timeoutMs`, over a
 * `squeal.config.json` (`null`: none). Rust's `settings_of` and
 * `keying_deferred` give the same.
 */

interface SettingsCase {
  readonly name: string;
  readonly config: string | null;
}

const config = (value: unknown): string => JSON.stringify(value);
const NODE_TEST = [
  { name: "nt", include: ["nt/*.test.mjs"] },
  { name: "ns", include: ["ns/*.test.mjs"] },
];

export const SETTINGS_CASES: readonly SettingsCase[] = [
  { name: "no-config", config: null },
  { name: "not-json", config: "{ idleExitMinutes" },
  { name: "empty", config: "{}" },
  {
    name: "exits-set",
    config: config({
      daemon: { idleExitMinutes: 60, unusedExitMinutes: 30 },
      runner: { timeoutMs: null },
    }),
  },
  {
    name: "exits-bad",
    config: config({ daemon: { idleExitMinutes: "x", unusedExitMinutes: -1 } }),
  },
  { name: "timeout", config: config({ runner: { timeoutMs: 90_000 } }) },
  {
    name: "every-group-manual",
    config: config({
      checks: [
        { name: "unit", runner: "vitest", at: "manual" },
        { name: "style", lint: true, at: "edit" },
      ],
    }),
  },
  {
    name: "manual-idle-set",
    config: config({
      daemon: { idleExitMinutes: 10 },
      checks: [{ name: "unit", runner: "vitest", at: "commit" }],
    }),
  },
  {
    name: "manual-idle-below-unused",
    config: config({
      daemon: { idleExitMinutes: 1 },
      checks: [{ name: "unit", runner: "vitest", at: "stop" }],
    }),
  },
  {
    name: "edit-group-tests",
    config: config({ checks: [{ name: "fast", runner: "vitest", tests: ["src/**"], at: "edit" }] }),
  },
  {
    name: "earlier-group-takes-all",
    config: config({
      checks: [
        { name: "all", runner: "vitest", at: "manual" },
        { name: "later", runner: "vitest", at: "edit" },
      ],
    }),
  },
  {
    name: "node-test-entries-taken",
    config: config({
      nodeTest: NODE_TEST,
      checks: [
        { name: "unit", runner: "vitest", at: "manual" },
        { name: "a", runner: "nodeTest", project: "nt", at: "manual" },
        { name: "b", runner: "nodeTest", project: "ns", at: "stop" },
        { name: "c", runner: "nodeTest", at: "edit" },
      ],
    }),
  },
  {
    name: "node-test-entry-left",
    config: config({
      nodeTest: NODE_TEST,
      checks: [
        { name: "unit", runner: "vitest", at: "manual" },
        { name: "a", runner: "nodeTest", project: "nt", at: "manual" },
        { name: "c", runner: "nodeTest", at: "pause" },
      ],
    }),
  },
  {
    name: "pytest-group-at-pause",
    config: config({
      pytest: [{ name: "py", root: "." }],
      checks: [
        { name: "unit", runner: "vitest", at: "manual" },
        { name: "py", runner: "pytest", tests: ["tests/**"], at: "pause" },
      ],
    }),
  },
];

export function settingsLine(c: SettingsCase): object {
  const root = mkdtempSync(join(tmpdir(), "squeal-ps-settings-"));
  try {
    if (c.config !== null) writeFileSync(join(root, "squeal.config.json"), c.config);
    const policy = readPolicy(root);
    const output = {
      ...daemonExits(policy),
      timeoutMs: policy.runner.timeoutMs ?? Number.POSITIVE_INFINITY,
      keyingDeferred: keyingDeferred(policy),
    };
    return JSON.parse(
      stringify({ kind: "settings", name: c.name, input: { config: c.config }, output }),
    ) as object;
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}
