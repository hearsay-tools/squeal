import { describe, expect, it } from "vitest";
import { main } from "../../../src/cli/main.js";
import { NOW, seed } from "../../status/slow-tier-seed.js";

/*
 * Spec 032 D7: with no clock given in process, `main` reads it from
 * `SQUEAL_TEST_NOW_MS`, so a CLI in a process of its own can be pinned.
 */

/** `status --json` in the seeded worktree, the clock from `env` alone. */
async function statusJson(cwd: string, env: Record<string, string>) {
  let out = "";
  const code = await main(["status", "--json"], {
    stdout: (text) => {
      out += text;
    },
    stderr: () => {},
    cwd,
    env,
  });
  return { code, out, payload: JSON.parse(out) as { daemon: { state: string } } };
}

describe("SQUEAL_TEST_NOW_MS (spec 032 D7)", () => {
  it("moves status --json's clock fields as an in-process clock would", async () => {
    const s = seed();
    const at = (ms: number) => statusJson(s.repo.main, { SQUEAL_TEST_NOW_MS: String(ms) });
    const fresh = await at(NOW);
    const late = await at(NOW + 60 * 60 * 1000);
    expect(fresh.payload.daemon.state).toBe("alive");
    expect(late.payload.daemon.state).not.toBe("alive");

    let pinned = "";
    await main(["status", "--json"], {
      stdout: (text) => {
        pinned += text;
      },
      stderr: () => {},
      cwd: s.repo.main,
      env: {},
      now: () => NOW,
    });
    expect(fresh.out).toBe(pinned);
  });

  it("is ignored when it is not a whole number of milliseconds", async () => {
    const s = seed();
    for (const text of ["soon", "-1", "1.5", ""]) {
      const { payload } = await statusJson(s.repo.main, { SQUEAL_TEST_NOW_MS: text });
      // The real clock is years past NOW, so the seeded heartbeat is not alive.
      expect(payload.daemon.state, text).not.toBe("alive");
    }
  });

  it("gives way to a clock the caller passes", async () => {
    const s = seed();
    let out = "";
    await main(["status", "--json"], {
      stdout: (text) => {
        out += text;
      },
      stderr: () => {},
      cwd: s.repo.main,
      env: { SQUEAL_TEST_NOW_MS: String(NOW + 60 * 60 * 1000) },
      now: () => NOW,
    });
    expect((JSON.parse(out) as { daemon: { state: string } }).daemon.state).toBe("alive");
  });
});
