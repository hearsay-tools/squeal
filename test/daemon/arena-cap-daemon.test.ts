import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ensureDaemonProcess } from "../../src/core/daemon/ensure.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { tempDir } from "../store/helpers.js";
import { readSeen, recordStatements, type Seen } from "./arena-cap-helpers.js";
import { daemonSuite, SLOW, spawnCli, waitReady } from "./helpers.js";

/*
 * Spec 025 D26 (row 025-63) end to end: the daemon a hook starts runs with
 * glibc's arena cap, and the Vitest it runs the project's tests in starts
 * without it; a user's own MALLOC_ARENA_MAX reaches both unchanged. The
 * daemon's `/proc/<pid>/environ` is what it was started with; a test file
 * records its own process's.
 */

const suite = daemonSuite();

/** `MALLOC_ARENA_MAX` and `SQUEAL_ARENA_CAP` in the environment process `pid` was started with. */
function startedWith(pid: number): { arena: string | null; mark: string | null } {
  const lines = readFileSync(`/proc/${pid}/environ`, "utf8").split("\0");
  const value = (name: string) =>
    lines.find((line) => line.startsWith(`${name}=`))?.slice(name.length + 1) ?? null;
  return { arena: value("MALLOC_ARENA_MAX"), mark: value("SQUEAL_ARENA_CAP") };
}

describe.runIf(process.platform === "linux")("a capped daemon's test runs (025 D26)", () => {
  it.each<[string, string | undefined, { arena: string | null; mark: string | null }, Seen]>([
    [
      "no arena count of the user's",
      undefined,
      { arena: "2", mark: "1" },
      { arena: null, mark: null, started: null },
    ],
    [
      "a user's MALLOC_ARENA_MAX=8",
      "8",
      { arena: "8", mark: null },
      { arena: "8", mark: null, started: "8" },
    ],
  ])(
    "with %s",
    async (_, user, daemonHeld, testHeld) => {
      const out = join(tempDir("squeal-arena-e2e-"), "seen.json");
      const repo = suite.fixture({
        "test/arena.test.ts": `${recordStatements(out)}\nimport { it } from "vitest";\nit("records", () => {});\n`,
      });
      const { MALLOC_ARENA_MAX: _a, SQUEAL_ARENA_CAP: _m, GLIBC_TUNABLES: _t, ...env } = repo.env;
      const caller = { ...env, ...(user === undefined ? {} : { MALLOC_ARENA_MAX: user }) };
      // A hook's start: the daemon inherits this process's environment.
      const saved = process.env;
      process.env = { ...caller, SQUEAL_CLI: suite.cli };
      let pid: number | null;
      try {
        ({ pid } = await ensureDaemonProcess(repo.root as AbsolutePath, { env: process.env }));
      } finally {
        process.env = saved;
      }
      expect(pid).not.toBeNull();
      await waitReady(repo);
      expect(startedWith(pid as number)).toEqual(daemonHeld);

      const run = spawnCli(suite.cli, ["run", "--all", "--force", "--wait"], {
        cwd: repo.root,
        env: caller,
      });
      expect(await run.exited, run.stderr()).toEqual({ code: 0, signal: null });
      expect(await readSeen(out)).toEqual(testHeld);
    },
    SLOW.timeout,
  );
});
