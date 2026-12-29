import { symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { unobservedEnv } from "../../../src/runners/observe/runtime.js";
import { installJest } from "../../helpers/jest-env.js";
import { jestPack } from "../../kit/packs/jest.js";
import { nodeTest } from "../../kit/packs/node-test.js";
import { vitest } from "../../kit/packs/vitest.js";
import { project, record, reporterPair, temp } from "../node-test/ci-record-kit.js";

// 032-1116: a test filtering JSON.parse calls by text saw the recorder's undefined.
const cases = [
  { pack: vitest, ext: "ts", setup: 'import { test, vi } from "vitest";', spy: "vi.spyOn" },
  {
    pack: nodeTest,
    ext: "mjs",
    setup:
      'import { test, mock } from "node:test"; import { createRequire } from "node:module"; const require = createRequire(import.meta.url);',
    spy: "mock.method",
  },
  { pack: jestPack(30, () => installJest(30)), ext: "js", setup: "", spy: "jest.spyOn" },
];

function source(setup: string, spy: string) {
  return `${setup}
const { execFile, execFileSync, spawn } = require("node:child_process");
const { once } = require("node:events");
const { Worker } = require("node:worker_threads");
test("no recorder calls", async () => {
  const parse = ${spy}(JSON, "parse");
  const stringify = ${spy}(JSON, "stringify");
  try {
    for (const options of [{}, { env: {} }]) {
      execFileSync(process.execPath, ["-e", ""], options);
      for (const start of [execFile, spawn]) {
        const [code] = await once(start(process.execPath, ["-e", ""], options), "close");
        if (code !== 0) throw new Error("child failed");
      }
      const [code] = await once(new Worker("0", { eval: true, ...options }), "exit");
      if (code !== 0) throw new Error("worker failed");
    }
    const p = parse.mock.calls.length, s = stringify.mock.calls.length;
    const missing = parse.mock.calls.filter(call => (call.arguments ?? call)[0] === undefined).length;
    if (p || s) throw new Error("parse=" + p + " undefined=" + missing + " stringify=" + s);
  } finally {
    ${spy === "mock.method" ? "mock.restoreAll()" : "parse.mockRestore(); stringify.mockRestore()"};
  }
});
`;
}

for (const { pack, ext, setup, spy } of cases) {
  describe(pack.name, { timeout: 120_000 }, () => {
    const fixture = { hooks: [] };
    const path = `test/json.test.${ext}`;
    function root() {
      const config = pack.setup?.(fixture);
      // Jest has no CI adapter. Run its command under the preload in a mixed project.
      const mixed = ext === "js" ? nodeTest.setup?.(fixture).policy : undefined;
      const dir = project({
        ...pack.project,
        ...config?.files,
        "squeal.config.json": JSON.stringify({ ...config?.policy, ...mixed }),
        [path]: source(setup, spy),
      });
      for (const [link, target] of Object.entries(config?.links ?? {})) {
        symlinkSync(target, join(dir, link));
      }
      return dir;
    }

    it("keeps observed runs out of JSON spies", async () => {
      const adapter = await pack.open(root(), temp(), fixture);
      try {
        const report = await adapter.run(await adapter.testFiles(), {
          runId: "json",
          logDir: temp(),
          timeoutMs: 60_000,
          observeIgnored: true,
        });
        expect(report.results.map((r) => [r.outcome, r.errors[0]?.message])).toEqual([
          ["pass", undefined],
        ]);
      } finally {
        await adapter.close();
      }
    });

    it("keeps ci record out of JSON spies", async () => {
      const dir = root();
      const args =
        pack === vitest
          ? ["node_modules/vitest/vitest.mjs", "run"]
          : pack === nodeTest
            ? [
                "--test",
                "--test-reporter=spec",
                "--test-reporter-destination=stdout",
                ...reporterPair(),
                path,
              ]
            : ["node_modules/jest/bin/jest.js", "--runInBand"];
      // Do not inject a second, installed recorder into the command under test.
      const result = await record(dir, [process.execPath, ...args], {
        ...process.env,
        ...unobservedEnv(process.env),
      });
      expect(result.code, result.stderr).toBe(0);
      if (pack === vitest || pack === nodeTest) expect(result.parts).toHaveLength(1);
    });
  });
}
