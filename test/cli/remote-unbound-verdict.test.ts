import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { type CliIo, main } from "../../src/cli/main.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { RemoteUnbound } from "../../src/core/scheduler/remote-unbound.js";
import { squealRepo } from "../harness/helpers.js";
import { closeFakeDaemons, fakeDaemon } from "./fake-daemon.js";

/*
 * Spec 026 D21.4, D29.2 (row 026-70): the scheduler's refusal of a request
 * over a worktree bound to no pool (`RemoteUnbound`), listed or not, reaches
 * `run --all --wait` and `run <group> --wait` as the stack line and exit 3:
 * no verdict, never a completed run. The scheduler's side is
 * `test/scheduler/lease-wait-listed.test.ts`.
 */

const WAIT = "stack dormant: waiting for lease: local 1/1";
const REFUSED = String(
  new RemoteUnbound(`remote ${WAIT}; the request runs once a lease is claimed`),
);

const saved = { ...process.env };
let runtimeDir: string;
beforeEach(() => {
  runtimeDir = mkdtempSync("/tmp/sq-");
  process.env.XDG_RUNTIME_DIR = runtimeDir;
});
afterEach(() => {
  closeFakeDaemons();
  rmSync(runtimeDir, { recursive: true, force: true });
  process.env = { ...saved };
});

async function run(argv: string[], cwd: string) {
  let stdout = "";
  const io: CliIo = {
    stdout: (text) => {
      stdout += text;
    },
    stderr: () => {},
    cwd,
  };
  return { code: await main(argv, io), stdout };
}

describe("a request refused for a stack bound to no pool (spec 026 D29.2)", () => {
  it("run --all --wait and run <group> --wait give no verdict, the stack line, exit 3", async () => {
    const r = squealRepo();
    writeFileSync(
      join(r.root, "squeal.config.json"),
      JSON.stringify({
        checks: [{ name: "unit", runner: "vitest", tests: ["test/**"], at: "edit" }],
      }),
    );
    expect(REFUSED).toBe(`remote ${WAIT}; the request runs once a lease is claimed`);
    await fakeDaemon(socketPathFor(r.worktreeId), {
      "run-all": [{ ok: true, type: "run-all", requestId: "r1", checkpoint: null, error: REFUSED }],
      "run-group": [
        {
          ok: true,
          type: "run-group",
          requestId: "g1",
          group: "unit",
          requested: null,
          unknown: false,
          error: REFUSED,
        },
      ],
    });
    expect(await run(["run", "--all", "--wait", "5000"], r.root)).toEqual({
      code: 3,
      stdout: `No verdict: run --all failed: ${REFUSED}\n`,
    });
    expect(await run(["run", "unit", "--wait", "5000"], r.root)).toEqual({
      code: 3,
      stdout: `No verdict: squeal run unit failed: ${REFUSED}\n`,
    });
  });
});
