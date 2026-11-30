import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import {
  isLocalPool,
  type RemotePool,
  stackFor,
} from "../../../src/core/runner-host/remote/pools.js";
import {
  loadRemoteSettings,
  type RemoteSettings,
  remoteSettingsPath,
} from "../../../src/core/runner-host/remote/settings.js";

/*
 * Spec 026 D25 (row 026-64): a legacy entry and a stack with no `local`
 * pool key to the remote machine by default; a stack with `local` keys
 * with this machine. `listWhenDormant` sits on both entry shapes, never on
 * a pool. No test reads the real home: every case names its own config
 * directory.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-remote-defaults-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;
function load(content: unknown): RemoteSettings {
  const xdg = join(scratch, `xdg${++n}`);
  mkdirSync(join(xdg, "squeal"), { recursive: true });
  const env = { XDG_CONFIG_HOME: xdg, HOME: join(scratch, "no-home") };
  writeFileSync(remoteSettingsPath(env), JSON.stringify(content));
  return loadRemoteSettings(env);
}

const none = join(scratch, "no-git");
const AGENT37 = { provider: "agent37", providerConfig: { apiBaseUrl: "https://a37.test" } };
const POOLS = {
  local: { provider: "local" },
  lan: { target: "box" },
  cloud: { ...AGENT37 },
  matched: { target: "m", environmentMode: "match-local" },
  keyed: { target: "k", environmentMode: "remote-key" },
};

/** Each remote pool's `environmentMode` in the stack `stackFor` answers for `root`. */
function modes(settings: RemoteSettings, root: string): Record<string, string> {
  const pools = stackFor(settings, root, none)?.stack.pools ?? [];
  return Object.fromEntries(
    pools
      .filter((pool): pool is Exclude<RemotePool, { provider: "local" }> => !isLocalPool(pool))
      .map((pool) => [pool.name ?? "(legacy)", pool.environmentMode]),
  );
}

describe("the environmentMode default (spec 026 D25.1)", () => {
  it('reads "remote-key" for a legacy entry that sets none, and keeps an explicit value', () => {
    const settings = load({
      repositories: {
        "/plain": { target: "box" },
        "/cloud": AGENT37,
        "/matched": { target: "box", environmentMode: "match-local" },
        "/keyed": { target: "box", environmentMode: "remote-key" },
      },
    });
    expect(settings.problems).toEqual([]);
    expect(settings.repositories["/plain"]?.environmentMode).toBe("remote-key");
    expect(settings.repositories["/cloud"]?.environmentMode).toBe("remote-key");
    expect(settings.repositories["/matched"]?.environmentMode).toBe("match-local");
    expect(settings.repositories["/keyed"]?.environmentMode).toBe("remote-key");
    expect(modes(settings, "/plain")).toEqual({ "(legacy)": "remote-key" });
    expect(modes(settings, "/matched")).toEqual({ "(legacy)": "match-local" });
  });

  it('fills "remote-key" in a stack with no local pool and "match-local" beside one, for one shared pool', () => {
    const settings = load({
      pools: POOLS,
      repositories: {
        "/remote": { stack: ["lan", "cloud"] },
        "/beside": { stack: ["local", "lan", "cloud"] },
      },
    });
    expect(settings.problems).toEqual([]);
    expect(modes(settings, "/remote")).toEqual({ lan: "remote-key", cloud: "remote-key" });
    expect(modes(settings, "/beside")).toEqual({ lan: "match-local", cloud: "match-local" });
  });

  it("keeps an explicit value that agrees with the stack's default", () => {
    const settings = load({
      pools: POOLS,
      repositories: {
        "/keyed": { stack: ["keyed", "lan"] },
        "/matched-alone": { stack: ["matched"] },
        "/matched-local": { stack: ["local", "matched", "lan"] },
      },
    });
    expect(settings.problems).toEqual([]);
    expect(modes(settings, "/keyed")).toEqual({ keyed: "remote-key", lan: "remote-key" });
    expect(modes(settings, "/matched-alone")).toEqual({ matched: "match-local" });
    expect(modes(settings, "/matched-local")).toEqual({
      matched: "match-local",
      lan: "match-local",
    });
  });

  it.each([
    [
      "an explicit match-local beside a pool that takes remote-key",
      ["matched", "lan"],
      '"stack" mixes pools of different "environmentMode"',
    ],
    [
      "explicit values that disagree",
      ["matched", "keyed"],
      '"stack" mixes pools of different "environmentMode"',
    ],
    [
      "an explicit remote-key beside a local pool",
      ["local", "keyed"],
      '"stack" has a "local" pool beside pools of "environmentMode" "remote-key"',
    ],
    [
      "an explicit remote-key beside a local pool and a pool that sets none",
      ["local", "lan", "keyed"],
      '"stack" mixes pools of different "environmentMode"',
    ],
  ])("still leaves out a stack with %s (D18.3)", (_, stack, problem) => {
    const settings = load({ pools: POOLS, repositories: { "/app": { stack } } });
    expect(settings.stacks).toEqual({});
    expect(settings.problems).toEqual([expect.stringContaining(problem)]);
  });
});

describe("listWhenDormant (spec 026 D25.2)", () => {
  it("is true by default and false when an entry says so, on both entry shapes", () => {
    const settings = load({
      pools: POOLS,
      repositories: {
        "/legacy": { target: "box" },
        "/legacy-off": { target: "box", listWhenDormant: false },
        "/stack": { stack: ["cloud"] },
        "/stack-off": { stack: ["cloud"], listWhenDormant: false },
      },
    });
    expect(settings.problems).toEqual([]);
    expect(settings.repositories["/legacy"]?.listWhenDormant).toBe(true);
    expect(settings.repositories["/legacy-off"]?.listWhenDormant).toBe(false);
    const listing = (root: string) => stackFor(settings, root, none)?.stack.listWhenDormant;
    expect(listing("/legacy")).toBe(true);
    expect(listing("/legacy-off")).toBe(false);
    expect(listing("/stack")).toBe(true);
    expect(listing("/stack-off")).toBe(false);
  });

  it.each([
    ["a string on a legacy entry", { target: "box", listWhenDormant: "no" }],
    ["null on a legacy entry", { target: "box", listWhenDormant: null }],
    ["a number on a stacked entry", { stack: ["cloud"], listWhenDormant: 0 }],
    ["null on a stacked entry", { stack: ["cloud"], listWhenDormant: null }],
  ])("leaves out the entry with %s", (_, entry) => {
    const settings = load({
      pools: POOLS,
      repositories: { "/app": entry, "/ok": { target: "b" } },
    });
    expect(Object.keys(settings.repositories)).toEqual(["/ok"]);
    expect(settings.stacks).toEqual({});
    expect(settings.problems).toEqual([
      expect.stringMatching(
        /^"repositories\[\/app\]" "listWhenDormant" must be true or false; it is left out$/,
      ),
    ]);
  });

  it.each([
    ["a remote pool", { target: "box", listWhenDormant: false }],
    ["a local pool", { provider: "local", listWhenDormant: true }],
  ])("leaves out %s that names it", (_, pool) => {
    const settings = load({ pools: { x: pool, ok: { provider: "local" } } });
    expect(Object.keys(settings.pools)).toEqual(["ok"]);
    expect(settings.problems).toEqual([
      expect.stringMatching(/^"pools\[x\]" .*"listWhenDormant".*left out$/),
    ]);
  });
});
