import { copyFileSync, existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import type { TracedCall } from "../../src/harness/pi/host.js";

/*
 * Review 0.1.669 B1: what a real-Pi test needs to tell the `tool_call` gate's
 * two documented paths apart (spec 009 D4, row 011-438) from the host's own
 * record, never from whether the edit landed.
 */

/** The variable that makes the Pi host trace its calls (`callTrace` in `host.ts`). */
export const CALL_TRACE_ENV = "SQUEAL_TEST_PI_CALLS";

/** The host's trace at `path`: one line per call posted, one per deadline missed. */
export function tracedCalls(path: string): TracedCall[] {
  if (!existsSync(path)) return [];
  return readFileSync(path, "utf8")
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line) as TracedCall);
}

/**
 * The first gate call the host posted for `toolName`, and whether that call
 * missed its deadline; `undefined` when the host never asked about one.
 */
export function firstGate(
  calls: readonly TracedCall[],
  toolName: string,
): { id: number; missed: boolean } | undefined {
  const asked = calls.find(
    (call) => call.event === "asked" && call.kind === "toolCall" && call.toolName === toolName,
  );
  if (asked === undefined) return undefined;
  return {
    id: asked.id,
    missed: calls.some((call) => call.event === "missed" && call.id === asked.id),
  };
}

/**
 * A copy of the extension bundle at `extension` whose delivery worker blocks
 * `ms` before it handles each `write` gate request, as a starved worker
 * thread does (research `ci-flake-remaining.md`, 011-438). The copy's
 * `worker.mjs` wraps the bundle's own, which still resolves its CLI beside
 * the original; the product deadline is unchanged. Lives in the bundle's
 * directory, so the bundle's cleanup removes it.
 */
export function stallingWrites(extension: string, ms: number): string {
  const dir = mkdtempSync(join(dirname(extension), "stalled-"));
  const real = pathToFileURL(join(dirname(extension), "worker.mjs")).href;
  copyFileSync(extension, join(dir, "extension.mjs"));
  writeFileSync(
    join(dir, "worker.mjs"),
    `import { parentPort } from "node:worker_threads";
const on = parentPort.on.bind(parentPort);
parentPort.on = (name, listener) =>
  on(name, name !== "message" ? listener : (message) => {
    const request = message?.request;
    if (request?.kind === "toolCall" && request.toolName === "write") {
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ${ms});
    }
    listener(message);
  });
await import(${JSON.stringify(real)});
`,
  );
  return join(dir, "extension.mjs");
}
