import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import {
  isLocalPool,
  laneOfRecord,
  maxLeasesOf,
  stackFor,
} from "../../../src/core/runner-host/remote/pools.js";
import {
  legacyRemoteSettingsPath,
  loadRemoteSettings,
  poolsSettingsPath,
  remoteLaneFor,
  remoteSettingsPath,
} from "../../../src/core/runner-host/remote/settings.js";

/*
 * Spec 026 D18, D19.8 (row 026-49): `pools` and stacked repository entries
 * in `pools.json` (`remote.json` before spec 026 D30.1). Each problem leaves out only its pool or entry (001
 * D11). No test reads the real home: every case names its own config
 * directory.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-remote-pools-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;
function envOf() {
  const xdg = join(scratch, `xdg${++n}`);
  mkdirSync(join(xdg, "squeal"), { recursive: true });
  return { XDG_CONFIG_HOME: xdg, HOME: join(scratch, "no-home") };
}
function write(env: NodeJS.ProcessEnv, content: unknown) {
  writeFileSync(remoteSettingsPath(env), JSON.stringify(content));
}
function load(content: unknown) {
  const env = envOf();
  write(env, content);
  return loadRemoteSettings(env);
}

const AGENT37 = { provider: "agent37", providerConfig: { apiBaseUrl: "https://a37.test" } };
const POOLS = {
  local: { provider: "local", maxLeases: 2 },
  "lan-1": { target: "box", maxLeases: 4 },
  cloud: { ...AGENT37, maxLeases: 3 },
};

describe("a 0.1.670 file (spec 026 D18.4)", () => {
  it("loads to the same lanes, with no pool, no stack and no problem", () => {
    const settings = load({ repositories: { "/app": { target: "box" }, "/b": AGENT37 } });
    expect(settings.problems).toEqual([]);
    expect(Object.keys(settings.repositories)).toEqual(["/app", "/b"]);
    expect(settings.pools).toEqual({});
    expect(settings.stacks).toEqual({});
  });
});

describe("pools (spec 026 D18.1, D18.2)", () => {
  it("loads a local pool and remote pools as lanes with a name and a cap", () => {
    const settings = load({ pools: { ...POOLS, open: { target: "other" } } });
    expect(settings.problems).toEqual([]);
    expect(settings.pools.local).toEqual({ name: "local", provider: "local", maxLeases: 2 });
    const lan = settings.pools["lan-1"];
    expect(lan).toMatchObject({ name: "lan-1", provider: "ssh", target: "box", maxLeases: 4 });
    expect(lan && !isLocalPool(lan) && lan.runners).toEqual(["vitest"]);
    expect(settings.pools.cloud).toMatchObject({ provider: "agent37", keep: 1, keepHours: 8 });
    expect(settings.pools.open).not.toHaveProperty("maxLeases");
    expect(settings.pools.local && isLocalPool(settings.pools.local)).toBe(true);
  });

  it.each([
    ["a bad name", { "-x": { provider: "local" } }, "-x", "has a bad name"],
    ["a non-object", { x: 3 }, "x", "must be an object"],
    ["maxLeases 0", { x: { provider: "local", maxLeases: 0 } }, "x", '"maxLeases" must be'],
    ["maxLeases 1.5", { x: { target: "box", maxLeases: 1.5 } }, "x", '"maxLeases" must be'],
    ['maxLeases "2"', { x: { target: "box", maxLeases: "2" } }, "x", '"maxLeases" must be'],
    ["a local pool's target", { x: { provider: "local", target: "b" } }, "x", 'not "target"'],
    ["a local pool's lanes", { x: { provider: "local", lanes: "all" } }, "x", 'not "lanes"'],
    ["start on a pool", { x: { target: "box", start: "eager" } }, "x", 'names "start"'],
    ["an unknown key", { x: { target: "box", stack: [] } }, "x", 'unknown key "stack"'],
    ["an unknown provider", { x: { provider: "nope" } }, "x", '"provider" must be one of'],
    ["a bad lane key", { x: { target: "box", lanes: ["nope"] } }, "x", '"lanes" must be'],
  ])("leaves out only the pool with %s", (_, pools, name, problem) => {
    const settings = load({ pools: { ...pools, ok: { provider: "local" } } });
    expect(settings.pools).toEqual({ ok: { name: "ok", provider: "local" } });
    expect(settings.problems).toEqual([
      expect.stringMatching(
        new RegExp(`^"pools\\[${name}\\]" .*${escapeRegExp(problem)}.*left out$`),
      ),
    ]);
  });

  it("keeps a pool that names both keepHours and deleteUnusedHours, with a note", () => {
    const settings = load({ pools: { x: { target: "b", keepHours: 2, deleteUnusedHours: 9 } } });
    expect(settings.pools.x).toMatchObject({ keepHours: 2 });
    expect(settings.problems).toEqual([expect.stringContaining('"keepHours" is used')]);
  });
});

describe("stacked entries (spec 026 D18.3)", () => {
  const legacy = { "/legacy": { target: "old" } };

  it("loads a stack of kept pools in order, beside a legacy entry", () => {
    const settings = load({
      pools: POOLS,
      repositories: { ...legacy, "/app": { stack: ["local", "lan-1", "cloud"] } },
    });
    expect(settings.problems).toEqual([]);
    const stack = settings.stacks["/app"];
    expect(stack?.pools.map((p) => p.name)).toEqual(["local", "lan-1", "cloud"]);
    expect(stack).toMatchObject({ start: "on-demand", whenFull: "wait" });
    expect(Object.keys(settings.repositories)).toEqual(["/legacy"]);
  });

  it.each([
    ["an empty stack", { stack: [] }, '"stack" must be a non-empty array'],
    ["a stack that is not an array", { stack: "local" }, '"stack" must be a non-empty array'],
    ["an unknown pool", { stack: ["nowhere"] }, '"nowhere", which "pools" does not have'],
    ["a pool left out", { stack: ["broken"] }, '"broken", a pool left out for its own problem'],
    ["a pool twice", { stack: ["lan-1", "lan-1"] }, '"stack" names "lan-1" twice'],
    ["a legacy key", { stack: ["lan-1"], target: "box" }, 'names "target" beside "stack"'],
    [
      "mixed environments",
      { stack: ["matched", "keyed"] },
      'mixes pools of different "environmentMode"',
    ],
    ["local beside remote-key", { stack: ["local", "keyed"] }, 'a "local" pool beside'],
    ["a bad start", { stack: ["local"], start: "later" }, '"start" must be'],
    ["a bad whenFull", { stack: ["local"], whenFull: "spill" }, '"whenFull" must be'],
    ["a null whenFull", { stack: ["local"], whenFull: null }, '"whenFull" must be'],
    ["a null start", { stack: ["local"], start: null }, '"start" must be'],
  ])("leaves out only the entry with %s", (_, entry, problem) => {
    const settings = load({
      pools: {
        ...POOLS,
        keyed: { target: "k", environmentMode: "remote-key" },
        matched: { target: "m", environmentMode: "match-local" },
        broken: 1,
      },
      repositories: { ...legacy, "/app": entry, "/other": { stack: ["cloud"] } },
    });
    expect(Object.keys(settings.stacks)).toEqual(["/other"]);
    expect(Object.keys(settings.repositories)).toEqual(["/legacy"]);
    expect(Object.keys(settings.pools)).toContain("keyed");
    expect(settings.problems.filter((p) => p.startsWith('"repositories'))).toEqual([
      expect.stringMatching(
        new RegExp(`^"repositories\\[/app\\]" .*${escapeRegExp(problem)}.*left out$`),
      ),
    ]);
  });

  it("starts eager by default only for one ssh or command pool; whenFull keeps its value", () => {
    const settings = load({
      pools: { ...POOLS, cmd: { provider: "command", providerConfig: { acquire: ["up"] } } },
      repositories: {
        "/ssh": { stack: ["lan-1"] },
        "/cmd": { stack: ["cmd"] },
        "/two": { stack: ["lan-1", "cloud"] },
        "/cloud": { stack: ["cloud"] },
        "/local": { stack: ["local"] },
        "/lazy": { stack: ["lan-1"], start: "on-demand", whenFull: "not-run" },
        "/here": { stack: ["cloud"], start: "eager", whenFull: "local" },
      },
    });
    const start = Object.fromEntries(
      Object.entries(settings.stacks).map(([k, s]) => [k, [s.start, s.whenFull]]),
    );
    expect(settings.problems).toEqual([]);
    expect(start).toEqual({
      "/ssh": ["eager", "wait"],
      "/cmd": ["eager", "wait"],
      "/two": ["on-demand", "wait"],
      "/cloud": ["on-demand", "wait"],
      "/local": ["on-demand", "wait"],
      "/lazy": ["on-demand", "not-run"],
      "/here": ["eager", "local"],
    });
  });
});

/** A Git common directory whose config names `url` as a remote. */
function commonDir(url: string): string {
  const dir = join(scratch, `git${++n}`);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "config"), `[remote "origin"]\n\turl = ${url}\n`);
  return dir;
}

describe("stackFor (spec 026 D18.4)", () => {
  const settings = load({
    pools: POOLS,
    repositories: {
      "/stacked": { stack: ["local", "cloud"], whenFull: "local" },
      "/legacy": { ...AGENT37 },
      "git@host:stacked.git": { stack: ["lan-1"] },
      "git@host:legacy.git": { target: "old" },
    },
  });
  const none = commonDir("git@host:none.git");

  it("answers a stacked entry by root, then by remote URL", () => {
    expect(stackFor(settings, "/stacked", none)).toEqual({
      key: "/stacked",
      stack: settings.stacks["/stacked"],
    });
    const byUrl = stackFor(settings, "/elsewhere", commonDir("git@host:stacked.git"));
    expect(byUrl?.key).toBe("git@host:stacked.git");
    expect(byUrl?.stack.pools.map((p) => p.name)).toEqual(["lan-1"]);
    expect(byUrl?.stack.start).toBe("eager");
  });

  it("answers a legacy entry as one pool with no name and no cap, start from startOf", () => {
    const byRoot = stackFor(settings, "/legacy", none);
    expect(byRoot?.stack).toEqual({
      pools: [settings.repositories["/legacy"]],
      start: "on-demand",
      whenFull: "wait",
      listWhenDormant: true,
    });
    expect(byRoot?.stack.pools[0]).not.toHaveProperty("name");
    expect(byRoot?.stack.pools[0]).not.toHaveProperty("maxLeases");
    const byUrl = stackFor(settings, "/elsewhere", commonDir("git@host:legacy.git"));
    expect(byUrl?.stack).toMatchObject({ start: "eager", whenFull: "wait" });
    expect(stackFor(settings, "/elsewhere", none)).toBeNull();
  });

  it("leaves remoteLaneFor on legacy entries only", () => {
    expect(remoteLaneFor(settings, "/stacked", none)).toBeNull();
    expect(remoteLaneFor(settings, "/legacy", none)?.lane.provider).toBe("agent37");
  });
});

describe("laneOfRecord (spec 026 D19.8)", () => {
  const settings = load({
    pools: POOLS,
    repositories: {
      "/stacked": { stack: ["local", "lan-1", "cloud"] },
      "/legacy": { target: "old" },
    },
  });

  it("reads a record's pool", () => {
    const slot = { pool: "local", repositoryKey: "/stacked", provider: "slot" };
    expect(laneOfRecord(settings, slot)).toBe(settings.pools.local);
    const machine = { pool: "cloud", repositoryKey: "/anything", provider: "agent37" };
    expect(laneOfRecord(settings, machine)).toBe(settings.pools.cloud);
  });

  it("reads a record with no pool by its repository's legacy entry", () => {
    const record = { repositoryKey: "/legacy", provider: "ssh" };
    expect(laneOfRecord(settings, record)).toBe(settings.repositories["/legacy"]);
  });

  it("reads a legacy record under a now-stacked repository by the first pool of its provider", () => {
    // D25.1: the stack's pools, which carry the stack's environmentMode default.
    const pools = settings.stacks["/stacked"]?.pools;
    const record = { repositoryKey: "/stacked", provider: "agent37" };
    expect(laneOfRecord(settings, record)).toBe(pools?.[2]);
    expect(pools?.[2]).toMatchObject({ name: "cloud", environmentMode: "match-local" });
    expect(laneOfRecord(settings, { repositoryKey: "/stacked", provider: "ssh" })).toBe(pools?.[1]);
    expect(pools?.[1]).toMatchObject({ name: "lan-1", environmentMode: "match-local" });
  });

  it("answers null for an orphan", () => {
    expect(
      laneOfRecord(settings, { pool: "gone", repositoryKey: "/stacked", provider: "slot" }),
    ).toBeNull();
    expect(laneOfRecord(settings, { repositoryKey: "/nowhere", provider: "ssh" })).toBeNull();
    expect(laneOfRecord(settings, { repositoryKey: "/stacked", provider: "command" })).toBeNull();
    // A machine whose pool now names another provider is not read by that pool's settings.
    expect(
      laneOfRecord(settings, { pool: "lan-1", repositoryKey: "/x", provider: "agent37" }),
    ).toBeNull();
  });
});

describe("maxLeasesOf (spec 026 D18.6)", () => {
  it("follows an edit of the file", () => {
    const env = envOf();
    write(env, { pools: POOLS });
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(4);
    write(env, { pools: { ...POOLS, "lan-1": { target: "box", maxLeases: 1 } } });
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(1);
    write(env, { pools: { ...POOLS, "lan-1": { target: "box" } } });
    expect(maxLeasesOf(env, "lan-1", 4)).toBeUndefined();
  });

  it("falls back to the loaded value when the pool is gone or the file unreadable", () => {
    const env = envOf();
    write(env, { pools: { local: POOLS.local } });
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(4);
    write(env, { pools: { "lan-1": { target: "box", maxLeases: 0 } } });
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(4);
    writeFileSync(remoteSettingsPath(env), "{ not json");
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(4);
    rmSync(remoteSettingsPath(env));
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(4);
    if (process.getuid?.() !== 0) {
      write(env, { pools: { "lan-1": { target: "box", maxLeases: 1 } } });
      chmodSync(remoteSettingsPath(env), 0o000);
      expect(maxLeasesOf(env, "lan-1", 4)).toBe(4);
      chmodSync(remoteSettingsPath(env), 0o600);
    }
  });

  it("follows an edit of remote.json while it is the fallback, and of pools.json once present (D30.1)", () => {
    const env = envOf();
    const legacy = (content: unknown) =>
      writeFileSync(legacyRemoteSettingsPath(env), JSON.stringify(content));
    legacy({ pools: { ...POOLS, "lan-1": { target: "box", maxLeases: 2 } } });
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(2);
    legacy({ pools: { ...POOLS, "lan-1": { target: "box", maxLeases: 3 } } });
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(3);
    // pools.json wins once written; remote.json's edits no longer count.
    writeFileSync(
      poolsSettingsPath(env),
      JSON.stringify({ pools: { ...POOLS, "lan-1": { target: "box", maxLeases: 1 } } }),
    );
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(1);
    legacy({ pools: { ...POOLS, "lan-1": { target: "box", maxLeases: 5 } } });
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(1);
    rmSync(poolsSettingsPath(env));
    expect(maxLeasesOf(env, "lan-1", 4)).toBe(5);
  });
});

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}
