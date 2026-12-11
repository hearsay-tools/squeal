import { realpathSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import {
  DAEMON_START_GRACE_MS,
  DAEMON_START_SLOW_MS,
  HEARTBEAT_GRACE_INTERVALS,
} from "../../../src/core/presence/heartbeat.js";
import { HANDOFF_BOUND_MS } from "../../../src/core/presence/stored.js";
import { FEED_LATE_MS } from "../../../src/core/status/feed-late.js";
import { MAX_PERSISTED_NOTES } from "../../../src/core/types/scheduler.js";
import { DAEMON_CASES } from "./daemon-cases.js";
import { daemonLine } from "./fixture.js";
import { gitHeadLines } from "./git-cases.js";
import { identityLines } from "./identity-cases.js";
import { startProcesses } from "./processes.js";

/*
 * Row 032-12 (spec 032 Wave 2b): `presence.jsonl`, the golden presence and
 * identity cases `rust/crates/squeal-presence` must reproduce. The first
 * line is the header with the constants the rules read; each further line is
 * `{"kind","name","input","output"}`. `presence.test.ts` regenerates them and
 * fails on any difference; after a deliberate change, rewrite the file with
 * `pnpm exec tsx test/contracts/presence/generate.ts --write`.
 */

export const PRESENCE_FILE = fileURLToPath(new URL("presence.jsonl", import.meta.url));

function header(): string {
  return JSON.stringify({
    contract: "squeal-presence",
    constants: {
      HEARTBEAT_GRACE_INTERVALS,
      DAEMON_START_GRACE_MS,
      DAEMON_START_SLOW_MS,
      HANDOFF_BOUND_MS,
      FEED_LATE_MS,
      MAX_PERSISTED_NOTES,
    },
  });
}

/** The lines of `presence.jsonl`, header first, each without its newline. */
export async function generatePresence(): Promise<string[]> {
  const real = await startProcesses();
  try {
    const daemon = DAEMON_CASES.map((c) => daemonLine(c, real));
    const lines = [...daemon, ...gitHeadLines(), ...identityLines()];
    return [header(), ...lines.map((line) => JSON.stringify(line))];
  } finally {
    await real.stop();
  }
}

/** The file's text for `lines`. */
export function presenceText(lines: readonly string[]): string {
  return `${lines.join("\n")}\n`;
}

const invoked = process.argv[1] === undefined ? "" : realpathSync(process.argv[1]);
if (invoked === fileURLToPath(import.meta.url)) {
  const lines = await generatePresence();
  if (process.argv.includes("--write")) {
    writeFileSync(PRESENCE_FILE, presenceText(lines));
    console.log(`wrote ${lines.length - 1} cases to test/contracts/presence/presence.jsonl`);
  } else {
    process.stdout.write(presenceText(lines));
  }
}
