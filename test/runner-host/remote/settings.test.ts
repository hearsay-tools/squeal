import { chmodSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import {
  deleteUnusedHoursOf,
  idleSleepMinutesOf,
  keepHoursOf,
  keepOf,
  LANE_DEFAULTS,
  legacyRemoteSettingsPath,
  loadRemoteSettings,
  POOLS_FILE,
  poolsSettingsPath,
  REMOTE_FILE,
  type RemoteLane,
  remoteLaneFor,
  remoteSettingsPath,
  settingsNote,
} from "../../../src/core/runner-host/remote/settings.js";

/*
 * Spec 021 D9 (row 021-13): the remote lane is the user's setting, per
 * repository, off until named, in `$XDG_CONFIG_HOME/squeal/pools.json`
 * (spec 026 D30.1; `remote.json` before it, still read as a fallback).
 * No test reads the real home: every case names its own config directory.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-remote-settings-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;
function settings(content: unknown) {
  const xdg = join(scratch, `xdg${++n}`);
  mkdirSync(join(xdg, "squeal"), { recursive: true });
  const env = { XDG_CONFIG_HOME: xdg, HOME: join(scratch, "no-home") };
  if (content !== undefined) {
    writeFileSync(
      remoteSettingsPath(env),
      typeof content === "string" ? content : JSON.stringify(content),
    );
  }
  return loadRemoteSettings(env);
}

/** A Git common directory whose config names `urls` as remotes. */
function commonDir(urls: readonly string[]): string {
  const dir = join(scratch, `git${++n}`);
  mkdirSync(dir, { recursive: true });
  writeFileSync(
    join(dir, "config"),
    [
      "[core]",
      "\tbare = false",
      ...urls.flatMap((url, i) => [`[remote "r${i}"]`, `\turl = ${url}`]),
      "",
    ].join("\n"),
  );
  return dir;
}

describe("the remote lane setting (row 021-13)", () => {
  it("is off without the file, and names none", () => {
    const loaded = settings(undefined);
    expect(loaded.repositories).toEqual({});
    expect(loaded.problems).toEqual([]);
    expect(remoteLaneFor(loaded, "/repo", commonDir([]))).toBeNull();
  });

  it("names a lane by the repository's root, with the defaults filled in", () => {
    const root = join(scratch, "repo");
    mkdirSync(root, { recursive: true });
    const loaded = settings({ repositories: { [root]: { target: "build-box" } } });
    expect(remoteLaneFor(loaded, root, commonDir([]))).toEqual({
      key: root,
      lane: {
        ...LANE_DEFAULTS,
        planning: "local",
        coverage: "off",
        target: "build-box",
        providerConfig: { target: "build-box", node: "node", cache: ".squeal-remote" },
      },
    });
    expect(LANE_DEFAULTS.whenLost).toBe("local");
  });

  it("keeps the remote cache outside .cache, which hosts such as boat.dev drop (row 021-25)", () => {
    const loaded = settings({ repositories: { "/r": { target: "box" } } });
    const { cache } = loaded.repositories["/r"] ?? LANE_DEFAULTS;
    expect(cache).toBe(".squeal-remote");
    expect(cache.split("/")[0]).not.toBe(".cache");
  });

  it("names a lane by one of the repository's remote URLs", () => {
    const url = "git@github.com:org/app.git";
    const loaded = settings({
      repositories: {
        [url]: { target: "me@host", whenLost: "not-run", node: "/opt/node/bin/node" },
      },
    });
    const found = remoteLaneFor(loaded, "/elsewhere", commonDir(["https://x/y.git", url]));
    expect(found?.lane).toMatchObject({
      target: "me@host",
      whenLost: "not-run",
      node: "/opt/node/bin/node",
    });
  });

  it("leaves out a bad entry with one problem each, and keeps the good ones", () => {
    const loaded = settings({
      repositories: {
        "/a": { target: "-oProxyCommand=evil" },
        "/b": { target: "box", runner: "mocha" },
        "/c": { target: "box", lanes: ["nightly"] },
        "/d": { target: "box", whenLost: "fail" },
        "/e": { target: "box", colour: "red" },
        "/f": { target: "has space" },
        "/g": { target: "box" },
      },
    });
    expect(Object.keys(loaded.repositories)).toEqual(["/g"]);
    expect(loaded.problems).toHaveLength(6);
    expect(settingsNote(loaded)).toMatch(/pools\.json: "repositories\[\/a\]" "target" must be/);
  });

  it("is the defaults with one problem when the file is not JSON", () => {
    const loaded = settings("{ not json");
    expect(loaded.repositories).toEqual({});
    expect(loaded.problems[0]).toMatch(/not valid JSON/);
  });
});

describe("remote.json under spec 026 D6.4 (row 026-10)", () => {
  it("reads a { target } entry as the ssh provider with 021's defaults, keyed to the remote since D25.1", () => {
    const lane = settings({ repositories: { "/r": { target: "box" } } }).repositories["/r"];
    expect(lane).toMatchObject({
      provider: "ssh",
      target: "box",
      runners: ["vitest"],
      lanes: ["background"],
      planning: "local",
      coverage: "off",
      environmentMode: "remote-key",
      listWhenDormant: true,
      diskCheck: { enabled: true, maxWriteMs: 10, onSlowDisk: "warn" },
    });
    expect(lane?.idleSleepMinutes).toBeUndefined();
  });

  it("takes the singular runner as an alias, and all lanes and runners by name", () => {
    const loaded = settings({
      repositories: {
        "/a": { target: "box", runner: "pytest" },
        "/b": { target: "box", runners: "all", lanes: "all" },
      },
    });
    expect(loaded.problems).toEqual([]);
    expect(loaded.repositories["/a"]?.runners).toEqual(["pytest"]);
    expect(loaded.repositories["/b"]).toMatchObject({
      runners: ["vitest", "node-test", "pytest", "jest"],
      lanes: ["background", "edit", "slow", "group"],
      // D6.4: an edit tier plans and maps coverage remotely by default.
      planning: "remote",
      coverage: "remote",
    });
  });

  it("keeps explicit planning, coverage, environment mode, idle sleep and disk check", () => {
    const lane = settings({
      repositories: {
        "/r": {
          target: "box",
          lanes: ["edit"],
          planning: "local",
          coverage: "off",
          environmentMode: "remote-key",
          idleSleepMinutes: 0,
          diskCheck: { onSlowDisk: "refuse" },
        },
      },
    }).repositories["/r"];
    expect(lane).toMatchObject({
      planning: "local",
      coverage: "off",
      environmentMode: "remote-key",
      idleSleepMinutes: 0,
      diskCheck: { enabled: true, maxWriteMs: 10, onSlowDisk: "refuse" },
    });
  });

  it("reads keepHours, 8 by default and 0 for never, with deleteUnusedHours its alias; leaves out a bad one (rows 026-43, 026-45)", () => {
    const loaded = settings({
      repositories: {
        "/default": { target: "box" },
        "/short": { target: "box", keepHours: 2.5 },
        "/alias": { target: "box", deleteUnusedHours: 3 },
        "/never": { target: "box", deleteUnusedHours: 0 },
        "/both": { target: "box", keepHours: 1, deleteUnusedHours: 30 },
        "/negative": { target: "box", deleteUnusedHours: -1 },
        "/text": { target: "box", keepHours: "24" },
      },
    });
    const hours = (key: string) => keepHoursOf(loaded.repositories[key] as RemoteLane);
    expect(["/default", "/short", "/alias", "/never", "/both"].map(hours)).toEqual([
      8, 2.5, 3, 0, 1,
    ]);
    expect(deleteUnusedHoursOf(loaded.repositories["/alias"] as RemoteLane)).toBe(3);
    expect(Object.keys(loaded.repositories)).toEqual([
      "/default",
      "/short",
      "/alias",
      "/never",
      "/both",
    ]);
    expect(loaded.problems).toEqual([
      '"repositories[/both]" names both "keepHours" and "deleteUnusedHours"; "keepHours" is used',
      '"repositories[/negative]" "deleteUnusedHours" must be a number of 0 or more (0: never delete); it is left out',
      '"repositories[/text]" "keepHours" must be a number of 0 or more (0: never delete by age); it is left out',
    ]);
  });

  it("reads keep, 1 by default and 0 for none; leaves out one not a whole number (row 026-45, D15.7)", () => {
    const loaded = settings({
      repositories: {
        "/default": { provider: "agent37" },
        "/none": { provider: "agent37", keep: 0 },
        "/three": { provider: "agent37", keep: 3 },
        "/half": { provider: "agent37", keep: 1.5 },
        "/negative": { provider: "agent37", keep: -1 },
      },
    });
    const keep = (key: string) => keepOf(loaded.repositories[key] as RemoteLane);
    expect(["/default", "/none", "/three"].map(keep)).toEqual([1, 0, 3]);
    expect(loaded.problems).toEqual([
      '"repositories[/half]" "keep" must be a whole number of 0 or more; it is left out',
      '"repositories[/negative]" "keep" must be a whole number of 0 or more; it is left out',
    ]);
  });

  it("sleeps a machine that sleeps on idle after 5 minutes by default (row 026-45, D15.5)", () => {
    const lane = settings({ repositories: { "/r": { provider: "agent37" } } }).repositories[
      "/r"
    ] as RemoteLane;
    expect([idleSleepMinutesOf(lane, true), idleSleepMinutesOf(lane, false)]).toEqual([5, 0]);
    expect(idleSleepMinutesOf({ ...lane, idleSleepMinutes: 12 }, true)).toBe(12);
  });

  it("defaults onSlowDisk to warn for ssh and command, refuse for agent37, and keeps an explicit one (D11.2)", () => {
    const loaded = settings({
      repositories: {
        "/ssh": { target: "box" },
        "/cmd": { provider: "command", providerConfig: { acquire: ["/bin/lan-up"] } },
        "/a37": { provider: "agent37" },
        "/a37-warn": { provider: "agent37", diskCheck: { onSlowDisk: "warn", maxWriteMs: 20 } },
        "/a37-off": { provider: "agent37", diskCheck: { enabled: false } },
        "/ssh-refuse": { target: "box", diskCheck: { onSlowDisk: "refuse" } },
      },
    });
    expect(loaded.problems).toEqual([]);
    const check = (key: string) => loaded.repositories[key]?.diskCheck;
    expect(check("/ssh")).toEqual({ enabled: true, maxWriteMs: 10, onSlowDisk: "warn" });
    expect(check("/cmd")).toEqual({ enabled: true, maxWriteMs: 10, onSlowDisk: "warn" });
    expect(check("/a37")).toEqual({ enabled: true, maxWriteMs: 10, onSlowDisk: "refuse" });
    expect(check("/a37-warn")).toEqual({ enabled: true, maxWriteMs: 20, onSlowDisk: "warn" });
    expect(check("/a37-off")).toEqual({ enabled: false, maxWriteMs: 10, onSlowDisk: "refuse" });
    expect(check("/ssh-refuse")).toEqual({ enabled: true, maxWriteMs: 10, onSlowDisk: "refuse" });
  });

  it("passes ssh args and a providerConfig target to the ssh provider", () => {
    const lane = settings({
      repositories: { "/r": { providerConfig: { target: "me@host", args: ["-p", "2222"] } } },
    }).repositories["/r"];
    expect(lane?.target).toBe("me@host");
    expect(lane?.providerConfig).toEqual({
      node: "node",
      cache: ".squeal-remote",
      target: "me@host",
      args: ["-p", "2222"],
    });
  });

  it("reads a command entry with its hooks and no target", () => {
    const lane = settings({
      repositories: {
        "/r": {
          provider: "command",
          providerConfig: { acquire: ["/bin/lan-up"], sleep: ["/bin/lan-sleep", "now"] },
          cache: "/srv/cache",
        },
      },
    }).repositories["/r"];
    expect(lane).toMatchObject({ provider: "command", cache: "/srv/cache" });
    expect(lane?.target).toBeUndefined();
    expect(lane?.providerConfig).toMatchObject({ acquire: ["/bin/lan-up"], cache: "/srv/cache" });
  });

  it("leaves out a provider it does not have, a bad hook, and a target on a command lane", () => {
    const loaded = settings({
      repositories: {
        "/a": { provider: "boat" },
        "/b": { provider: "command", providerConfig: { acquire: "lan-up --now" } },
        "/c": { provider: "command", target: "box", providerConfig: { acquire: ["x"] } },
        "/d": { provider: "command", providerConfig: { acquire: ["x"], extra: 1 } },
        "/e": { target: "box", runner: "vitest", runners: ["pytest"] },
        "/f": { target: "box", idleSleepMinutes: -1 },
        "/g": { target: "box", diskCheck: { maxWriteMs: 0 } },
        "/h": { target: "box", providerConfig: { args: "-p 22" } },
        "/i": { target: "box", environmentMode: "darwin" },
      },
    });
    expect(loaded.repositories).toEqual({});
    expect(loaded.problems).toHaveLength(9);
    expect(loaded.problems[0]).toMatch(/"provider" must be one of "ssh", "command", "agent37"/);
    expect(loaded.problems[1]).toMatch(/"acquire" must be a non-empty argument list/);
    expect(loaded.problems[2]).toMatch(/"target" applies to provider "ssh" only/);
  });
});

describe("pools.json, with remote.json as its fallback (spec 026 D30.1)", () => {
  /** A config directory of its own with `files` written into it. */
  function user(files: { pools?: unknown; remote?: unknown }) {
    const xdg = join(scratch, `xdg${++n}`);
    mkdirSync(join(xdg, "squeal"), { recursive: true });
    const env = { XDG_CONFIG_HOME: xdg, HOME: join(scratch, "no-home") };
    const text = (content: unknown) =>
      typeof content === "string" ? content : JSON.stringify(content);
    if (files.pools !== undefined) writeFileSync(poolsSettingsPath(env), text(files.pools));
    if (files.remote !== undefined) {
      writeFileSync(legacyRemoteSettingsPath(env), text(files.remote));
    }
    return env;
  }
  const A = { repositories: { "/a": { target: "box-a" } } };
  const B = { repositories: { "/b": { target: "box-b" } } };
  const BOTH_NOTE = "remote.json also exists and is ignored while pools.json is present";

  it("names pools.json beside config.json, and remote.json as the legacy file", () => {
    const env = { XDG_CONFIG_HOME: "/xdg", HOME: "/nohome" };
    expect(POOLS_FILE).toBe("pools.json");
    expect(REMOTE_FILE).toBe("remote.json");
    expect(poolsSettingsPath(env)).toBe("/xdg/squeal/pools.json");
    expect(legacyRemoteSettingsPath(env)).toBe("/xdg/squeal/remote.json");
    expect(remoteSettingsPath(env)).toBe(poolsSettingsPath(env));
    expect(poolsSettingsPath({ HOME: "/h" })).toBe("/h/.config/squeal/pools.json");
  });

  it("reads pools.json alone", () => {
    const env = user({ pools: A });
    const loaded = loadRemoteSettings(env);
    expect(loaded.path).toBe(poolsSettingsPath(env));
    expect(Object.keys(loaded.repositories)).toEqual(["/a"]);
    expect(loaded.problems).toEqual([]);
  });

  it("falls back to remote.json alone, with no problem", () => {
    const env = user({ remote: B });
    const loaded = loadRemoteSettings(env);
    expect(loaded.path).toBe(legacyRemoteSettingsPath(env));
    expect(Object.keys(loaded.repositories)).toEqual(["/b"]);
    expect(loaded.problems).toEqual([]);
    expect(settingsNote(loaded)).toBeNull();
  });

  it("reads pools.json when both exist, and notes remote.json is ignored", () => {
    const env = user({ pools: A, remote: B });
    const loaded = loadRemoteSettings(env);
    expect(loaded.path).toBe(poolsSettingsPath(env));
    expect(Object.keys(loaded.repositories)).toEqual(["/a"]);
    expect(loaded.problems).toEqual([BOTH_NOTE]);
    expect(settingsNote(loaded)).toContain(poolsSettingsPath(env));
  });

  it("keeps pools.json's own problems before the both-exist note", () => {
    const env = user({ pools: { repositories: { "/a": { provider: "boat" } } }, remote: B });
    const loaded = loadRemoteSettings(env);
    expect(loaded.repositories).toEqual({});
    expect(loaded.problems).toHaveLength(2);
    expect(loaded.problems[1]).toBe(BOTH_NOTE);
  });

  it("names pools.json with no lane and no problem when neither exists", () => {
    const env = user({});
    const loaded = loadRemoteSettings(env);
    expect(loaded.path).toBe(poolsSettingsPath(env));
    expect(loaded.repositories).toEqual({});
    expect(loaded.problems).toEqual([]);
  });

  it("never falls back while pools.json is invalid, a dangling link or unreadable", () => {
    const invalid = user({ pools: "{ not json", remote: B });
    const bad = loadRemoteSettings(invalid);
    expect(bad.path).toBe(poolsSettingsPath(invalid));
    expect(bad.repositories).toEqual({});
    expect(bad.problems[0]).toMatch(/^not valid JSON/);
    expect(bad.problems.at(-1)).toBe(BOTH_NOTE);

    const dangling = user({ remote: B });
    symlinkSync(join(scratch, "nowhere.json"), poolsSettingsPath(dangling));
    const linked = loadRemoteSettings(dangling);
    expect(linked.path).toBe(poolsSettingsPath(dangling));
    expect(linked.repositories).toEqual({});
    expect(linked.problems).toEqual([BOTH_NOTE]);

    if (process.getuid?.() === 0) return;
    const locked = user({ pools: A, remote: B });
    chmodSync(poolsSettingsPath(locked), 0o000);
    try {
      const read = loadRemoteSettings(locked);
      expect(read.path).toBe(poolsSettingsPath(locked));
      expect(read.repositories).toEqual({});
      expect(read.problems[0]).toMatch(/^could not be read: /);
      expect(read.problems.at(-1)).toBe(BOTH_NOTE);
    } finally {
      chmodSync(poolsSettingsPath(locked), 0o600);
    }
  });

  it("reads remote.json again once pools.json is removed", () => {
    const env = user({ pools: A, remote: B });
    expect(Object.keys(loadRemoteSettings(env).repositories)).toEqual(["/a"]);
    rmSync(poolsSettingsPath(env));
    expect(Object.keys(loadRemoteSettings(env).repositories)).toEqual(["/b"]);
  });
});
