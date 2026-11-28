import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { remoteDormancy, runnersUsed } from "../../../src/core/runner-host/remote/dormant.js";
import {
  loadRemoteSettings,
  remoteSettingsPath,
  startOf,
} from "../../../src/core/runner-host/remote/settings.js";
import { DEFAULT_POLICY, type Policy } from "../../../src/core/types/policy.js";

/*
 * Spec 026 D14.1, D14.2 (row 026-44): a lane's `start`, `on-demand` by
 * default for agent37 and `eager` for ssh and command; an unknown value is
 * one problem and leaves the entry out (001 D11). Dormancy holds only while
 * the lane starts on demand, covers every runner the policy uses, and has
 * not been woken.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-remote-start-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;
function load(entry: Record<string, unknown>) {
  const xdg = join(scratch, `xdg${++n}`);
  mkdirSync(join(xdg, "squeal"), { recursive: true });
  const env = { XDG_CONFIG_HOME: xdg, HOME: join(scratch, "no-home") };
  writeFileSync(remoteSettingsPath(env), JSON.stringify({ repositories: { "/repo": entry } }));
  return loadRemoteSettings(env);
}

const AGENT37 = { provider: "agent37", providerConfig: { apiBaseUrl: "https://a37.test" } };

describe("the start lane field (spec 026 D14.1)", () => {
  it("defaults on-demand for agent37 and eager for ssh and command", () => {
    const agent37 = Object.values(load(AGENT37).repositories)[0];
    const ssh = Object.values(load({ target: "box" }).repositories)[0];
    expect(agent37?.start).toBeUndefined();
    expect(agent37 && startOf(agent37)).toBe("on-demand");
    expect(ssh && startOf(ssh)).toBe("eager");
    expect(startOf({ provider: "command" })).toBe("eager");
  });

  it("keeps an explicit start", () => {
    const eager = Object.values(load({ ...AGENT37, start: "eager" }).repositories)[0];
    const lazy = Object.values(load({ target: "box", start: "on-demand" }).repositories)[0];
    expect(eager && startOf(eager)).toBe("eager");
    expect(lazy && startOf(lazy)).toBe("on-demand");
  });

  it("leaves out an entry with an unknown start, with one problem", () => {
    const settings = load({ ...AGENT37, start: "later" });
    expect(settings.repositories).toEqual({});
    expect(settings.problems).toEqual([
      expect.stringContaining('"start" must be "on-demand" or "eager"'),
    ]);
  });
});

describe("remote dormancy (spec 026 D14.2)", () => {
  const root = join(scratch, "no-vitest-here");
  const withNodeTest: Policy = {
    ...DEFAULT_POLICY,
    nodeTest: [{ name: "nt", argv: [], env: {}, include: ["**/*.test.mjs"] }],
  };

  it("is dormant on demand until woken, then never again", () => {
    let woke = 0;
    const dormancy = remoteDormancy({
      lane: { provider: "agent37", runners: ["vitest"] },
      root,
      policy: () => DEFAULT_POLICY,
      woke: () => woke++,
    });
    expect(runnersUsed(root, DEFAULT_POLICY)).toEqual(["vitest"]);
    expect(dormancy.dormant()).toBe(true);
    dormancy.wake();
    dormancy.wake();
    expect(dormancy.dormant()).toBe(false);
    expect(woke).toBe(1);
  });

  it("an ssh lane stays eager", () => {
    const dormancy = remoteDormancy({
      lane: { provider: "ssh", runners: ["vitest"] },
      root,
      policy: () => DEFAULT_POLICY,
    });
    expect(dormancy.dormant()).toBe(false);
    expect(dormancy.keptEagerBy()).toBeNull();
  });

  it("is eager while the policy uses a runner the lane leaves here, and names it", () => {
    const dormancy = remoteDormancy({
      lane: { provider: "agent37", runners: ["vitest"] },
      root,
      policy: () => withNodeTest,
    });
    expect(runnersUsed(root, withNodeTest)).toEqual(["node-test"]);
    expect(dormancy.dormant()).toBe(false);
    expect(dormancy.keptEagerBy()).toBe("node-test");
    const all = remoteDormancy({
      lane: { provider: "agent37", runners: ["vitest", "node-test"] },
      root,
      policy: () => withNodeTest,
    });
    expect(all.dormant()).toBe(true);
  });
});
