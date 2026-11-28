import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { spawnRunnerHost } from "../../src/core/runner-host/channel.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { WORKERS_CEILING_VARIABLE, WORKERS_VARIABLE } from "../../src/runners/vitest/width.js";

/*
 * Row 011-442, option C: a runner host's environment is the daemon's without
 * the user's `VITEST_MAX_WORKERS`, so no Vitest it starts reads it; the host
 * gets the value as Squeal's ceiling. The "host" here is a script that
 * prints the two variables and exits.
 */

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** The two variables as a host started with `env` sees them. */
async function hostSees(env: NodeJS.ProcessEnv): Promise<Record<string, string | null>> {
  const dir = mkdtempSync(join(tmpdir(), "squeal-channel-env-"));
  dirs.push(dir);
  const cli = join(dir, "host.mjs");
  writeFileSync(
    cli,
    `const at = (name) => process.env[name] ?? null;
process.stdout.write(JSON.stringify({ user: at(${JSON.stringify(WORKERS_VARIABLE)}), ceiling: at(${JSON.stringify(WORKERS_CEILING_VARIABLE)}) }));
`,
  );
  const channel = spawnRunnerHost(
    { execPath: process.execPath, execArgv: [], cli },
    dir as AbsolutePath,
    "vitest",
    env,
  );
  let out = "";
  channel.output.on("data", (chunk: string) => {
    out += chunk;
  });
  expect(await channel.ended).toBe("code 0");
  return JSON.parse(out) as Record<string, string | null>;
}

describe("runner host channel: the user's VITEST_MAX_WORKERS (011-442)", () => {
  it("removes the variable from the host's environment and passes it as the ceiling", async () => {
    const env = { PATH: process.env.PATH, [WORKERS_VARIABLE]: "3" };
    expect(await hostSees(env)).toEqual({ user: null, ceiling: "3" });
    // The daemon's own environment is left as it was: the next host takes it again.
    expect(env[WORKERS_VARIABLE]).toBe("3");
  });

  it("removes a value that is no number of workers and passes no ceiling", async () => {
    expect(await hostSees({ PATH: process.env.PATH, [WORKERS_VARIABLE]: "many" })).toEqual({
      user: null,
      ceiling: null,
    });
  });

  it("passes neither without the variable", async () => {
    expect(await hostSees({ PATH: process.env.PATH })).toEqual({ user: null, ceiling: null });
  });
});
