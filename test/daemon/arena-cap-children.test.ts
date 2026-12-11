import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { daemonCommand } from "../../src/cli/daemon.js";
import { prepareEntry, preparesOf } from "../../src/core/code/gate/prepare.js";
import type { LintFile } from "../../src/core/lint/pass/provider.js";
import { oxlintProvider } from "../../src/core/lint/provider/oxlint/provider.js";
import { spawnRunnerHost } from "../../src/core/runner-host/channel.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import { project } from "../lint/oxlint/helpers.js";
import { tempDir } from "../store/helpers.js";
import { CAPPED, readSeen, recorder, recordStatements, setVars } from "./arena-cap-helpers.js";

/*
 * Spec 025 D26 (row 025-63): a daemon spawned with glibc's arena cap takes
 * it out of `process.env` as `squeal daemon` starts. What it starts after
 * that, through the seams that build a child's environment from
 * `process.env`, is started without the cap: the runner host (Vitest, then
 * its workers), oxlint, a code gate entry's `prepare` command. Each child
 * records what it was started with (`/proc/self/environ`, Linux only).
 */

const NO_CAP = { arena: null, mark: null, started: null };

let restore: () => void;
beforeEach(async () => {
  restore = setVars(CAPPED);
  expect(await daemonCommand([], { stdout: () => {}, stderr: () => {} })).toBe(2);
});
afterEach(() => restore());

describe.runIf(process.platform === "linux")("a capped daemon's children (025 D26)", () => {
  it("the runner host starts without the cap (spawnRunnerHost)", async () => {
    const record = recorder(tempDir("squeal-arena-host-"));
    const launch = { execPath: process.execPath, execArgv: [], cli: record.script, nice: 0 };
    const root = tempDir("squeal-arena-host-root-") as AbsolutePath;
    const host = spawnRunnerHost(launch, root, "vitest");
    try {
      expect(await record.read()).toEqual(NO_CAP);
    } finally {
      host.kill();
      await host.ended;
    }
  });

  it("oxlint starts without the cap (oxlintProvider, as squeal daemon makes it)", async () => {
    const out = join(tempDir("squeal-arena-oxlint-"), "seen.json");
    const root = project({
      "record.mjs": `${recordStatements(out)}\nexport default { meta: { name: "rec" }, rules: { r: { create() { return {}; } } } };\n`,
      ".oxlintrc.json": JSON.stringify({
        jsPlugins: ["./record.mjs"],
        rules: { "rec/r": "error" },
      }),
      "src/a.js": "export const a = 1;\n",
    });
    const lint = oxlintProvider({ root });
    try {
      await lint.open();
      const file: LintFile = { path: "src/a.js" as RelativePath, text: "export const a = 1;\n" };
      await lint.lint([file]);
      expect(await readSeen(out)).toEqual(NO_CAP);
    } finally {
      await lint.close();
    }
  }, 60_000);

  it("a spawn with no env option starts without the cap (git, ionice, docker, ps use one)", async () => {
    // Node 26 gives such a spawn the native environment block (row 018-36): the strip unset it there too.
    const record = recorder(tempDir("squeal-arena-native-"));
    expect(spawnSync(process.execPath, [record.script]).status).toBe(0);
    expect(await record.read()).toEqual(NO_CAP);
  });

  it("a code gate entry's prepare starts without the cap (prepareEntry)", async () => {
    const record = recorder(tempDir("squeal-arena-prepare-"));
    // The gate entry's type; this test runs only its prepare command.
    const entry: Parameters<typeof prepareEntry>[0] = {
      name: "package",
      argv: [],
      env: {},
      include: ["test/*.test.mjs"],
      prepare: { command: [process.execPath, record.script] },
    };
    const prepared = await prepareEntry(entry, ["test/a.test.mjs" as RelativePath], {
      root: tempDir("squeal-arena-prepare-root-") as AbsolutePath,
      deadline: performance.now() + 30_000,
      base: preparesOf([entry]),
      note: () => {},
      output: () => {},
    });
    expect(prepared?.run.outcome).toBe("passed");
    expect(await record.read()).toEqual(NO_CAP);
  });
});
