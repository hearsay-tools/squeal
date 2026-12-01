import { describe, expect, it } from "vitest";
import { squealVersion } from "../../src/core/daemon/version.js";
import { slot } from "../../src/core/delivery/slots.js";
import { stopWaitMetaKey } from "../../src/core/slow/stop-wait.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { runAntigravityHook } from "../../src/harness/antigravity/hooks.js";
import { runHook } from "../../src/harness/claude-code/hooks.js";
import { runCodexHook } from "../../src/harness/codex/hooks.js";
import { antigravityRecorded } from "./antigravity/helpers.js";
import { codexRecorded } from "./codex/helpers.js";
import { FILE, recorded, type SquealRepo, squealRepo } from "./helpers.js";
import { mainConsumer, SLOW_FILE } from "./stop-slow-helpers.js";

/*
 * Row 011-470 (P3): the literal JSON of the worktree's `stopWait` meta slot
 * after each adapter's waiting Stop entry (`stop-slow`) calls `recordStopWait`.
 * Older hooks and daemons read this slot directly, so its record key and key
 * order (`registeredAt`, then `<harness>`) must stay byte-for-byte identical.
 */

const baseDeps = () => ({
  env: {},
  ensureDaemon: async () => "alive" as const,
  pollIntervalMs: 20,
});

interface WaitingEntryCase {
  readonly key: "claude-code" | "codex" | "antigravity";
  runWaitingStop(r: SquealRepo): Promise<void>;
}

const CASES: readonly WaitingEntryCase[] = [
  {
    key: "claude-code",
    async runWaitingStop(r) {
      await runHook("session-start", recorded("session-start", r.root), baseDeps());
      await runHook("user-prompt-submit", recorded("user-prompt-submit", r.root), baseDeps());
      await runHook("stop", recorded("stop", r.root), baseDeps());
      await runHook("stop-slow", recorded("stop", r.root), baseDeps());
    },
  },
  {
    key: "codex",
    async runWaitingStop(r) {
      await runCodexHook(
        "session-start",
        codexRecorded("exec", "session-start", r.root),
        baseDeps(),
      );
      await runCodexHook(
        "user-prompt-submit",
        codexRecorded("exec", "user-prompt-submit", r.root),
        baseDeps(),
      );
      await runCodexHook("stop", codexRecorded("exec", "stop", r.root), baseDeps());
      await runCodexHook("stop-slow", codexRecorded("exec", "stop", r.root), baseDeps());
    },
  },
  {
    key: "antigravity",
    async runWaitingStop(r) {
      await runAntigravityHook(
        "session-start",
        antigravityRecorded("session-start", r.root),
        baseDeps(),
      );
      await runAntigravityHook(
        "pre-invocation",
        antigravityRecorded("pre-invocation-first", r.root),
        baseDeps(),
      );
      await runAntigravityHook("stop", antigravityRecorded("stop", r.root), baseDeps());
      await runAntigravityHook("stop-slow", antigravityRecorded("stop", r.root), baseDeps());
    },
  },
];

describe("stopWait meta slot literal JSON after each waiting Stop entry (P3)", () => {
  it.each(CASES)(
    "writes { registeredAt, $key } in exact key order for $key",
    async ({ key, runWaitingStop }) => {
      const r = squealRepo();
      r.policy({
        slow: { ...DEFAULT_POLICY.slow, include: [SLOW_FILE.path, FILE.path] },
        stop: { requireSlowSuite: true },
      });
      await runWaitingStop(r);

      const consumer = mainConsumer(r);
      const registeredAt = r.store.consumers.get(consumer)?.registeredAt;
      expect(registeredAt).toEqual(expect.any(Number));

      const raw = r.store.meta.get(stopWaitMetaKey(r.worktreeId));
      expect(raw).not.toBeNull();
      const consumerSlot = slot(consumer);
      const expectedEntry = { registeredAt, [key]: squealVersion() };
      const expected = { [consumerSlot]: expectedEntry };

      const parsed = JSON.parse(raw as string) as Record<string, Record<string, unknown>>;
      expect(parsed).toEqual(expected);
      expect(Object.keys(parsed)).toEqual([consumerSlot]);
      expect(Object.keys(parsed[consumerSlot] ?? {})).toEqual(["registeredAt", key]);
      expect(raw).toBe(JSON.stringify(expected));
    },
  );
});
