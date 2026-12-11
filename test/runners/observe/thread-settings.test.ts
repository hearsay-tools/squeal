import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

/*
 * Row 018-107 (coordinator's answer A): the recorder reads its settings from
 * a thread's environment data only when the thread's env holds none, which
 * happens only in a `SHARE_ENV` Worker of a process `squeal ci record` hid
 * its recording from. Loaded as the daemon loads it, with `SQUEAL_OBSERVE`
 * in the env, it ignores any environment data: its records go where its
 * env says, never where the data says.
 */

describe("the recorder's settings in a thread (row 018-107)", () => {
  it("follow the env, not the environment data, when the env holds them", () => {
    const seen = observe({
      "main.mjs": [
        'import { once } from "node:events";',
        'import { SHARE_ENV, Worker, setEnvironmentData } from "node:worker_threads";',
        'import { join } from "node:path";',
        "const decoy = { out: join(process.cwd(), 'decoy'), root: process.cwd(), skip: [] };",
        "setEnvironmentData('squeal.observe.settings', JSON.stringify(decoy));",
        "for (const [name, env] of [['own', undefined], ['shared', SHARE_ENV]]) {",
        "  const w = new Worker('./thread.cjs', { workerData: name, ...(env ? { env } : {}) });",
        "  await once(w, 'exit');",
        "}",
        'const { readdirSync } = await import("node:fs");',
        "process.stdout.write(JSON.stringify(readdirSync('decoy')));",
      ].join("\n"),
      "thread.cjs": [
        'const { workerData } = require("node:worker_threads");',
        'require("node:fs").readFileSync(workerData + ".txt");',
      ].join("\n"),
      "own.txt": "own",
      "shared.txt": "shared",
      "decoy/.keep": "",
    });
    expect(seen.paths).toEqual(expect.arrayContaining(["own.txt", "shared.txt", "thread.cjs"]));
    expect(JSON.parse(seen.stdout)).toEqual([".keep"]);
  });
});
