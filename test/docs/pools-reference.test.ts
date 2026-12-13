/**
 * Row 005-169 (spec 005 D6, `tasks/wave-48.md`): `reference/pools.json`
 * names every key the user's `pools.json` loader accepts, at the path it is
 * accepted, with the defaults the loader fills. The keys come from the
 * validators (`pools-inventory.ts`), the top level from the loader's shape.
 * Offline: no provider, command or secret is reached.
 */
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, vi } from "vitest";
import * as configFile from "../../src/core/daemon/config-file.js";
import {
  loadRemoteSettings,
  poolsSettingsPath,
} from "../../src/core/runner-host/remote/settings.js";
import {
  acceptedKeys,
  type Context,
  comparePools,
  describePoolsDrift,
  POOLS_REFERENCE,
  type Scope,
  type SettingEntry,
  sourceCandidates,
} from "./pools-inventory.js";
import { poolsScopes } from "./pools-scopes.js";

vi.mock("../../src/core/daemon/config-file.js", async (importOriginal) => {
  const original = await importOriginal<typeof configFile>();
  return { ...original, loadConfigFile: vi.fn(original.loadConfigFile) };
});

const ROOT = join(import.meta.dirname, "../..");
const scratch = mkdtempSync(join(tmpdir(), "squeal-pools-reference-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
/** A config home of its own and no `pools.json`: no real `~/.config/squeal` is read. */
const env: NodeJS.ProcessEnv = { XDG_CONFIG_HOME: join(scratch, "config"), HOME: scratch };

/** The top-level keys of the `Shape` `loadRemoteSettings` passes the loader. */
function topKeys(): string[] {
  const spy = vi.mocked(configFile.loadConfigFile);
  spy.mockClear();
  loadRemoteSettings(env);
  const call = spy.mock.calls.find(([path]) => path === poolsSettingsPath(env));
  if (call === undefined)
    throw new Error("loadRemoteSettings made no loadConfigFile call for pools.json");
  return Object.keys(call[1]);
}

function observeTop() {
  const settings = loadRemoteSettings(env);
  return { pools: settings.pools, repositories: settings.repositories };
}

const ENTRY_KEYS = ["name", "description", "default"];

/** The reference as written, with the format of `tasks/wave-48.md` checked. */
function readReference(text: string): SettingEntry[] {
  const parsed: unknown = JSON.parse(text);
  if (!Array.isArray(parsed)) throw new Error(`${POOLS_REFERENCE} must be a JSON array`);
  const seen = new Set<string>();
  return parsed.map((entry: unknown, i) => {
    const at = `${POOLS_REFERENCE} entry ${i}`;
    if (typeof entry !== "object" || entry === null) throw new Error(`${at} must be an object`);
    const keys = Object.keys(entry).sort().join(",");
    if (keys !== [...ENTRY_KEYS].sort().join(","))
      throw new Error(`${at} must have exactly ${ENTRY_KEYS.join(", ")}`);
    for (const key of ENTRY_KEYS) {
      const value = (entry as Record<string, unknown>)[key];
      if (typeof value !== "string" || value.trim() === "" || /[\n\r]/.test(value)) {
        throw new Error(`${at}: "${key}" must be one line of text`);
      }
    }
    const { name, description } = entry as SettingEntry;
    // 005-170's renderer takes a key with no whitespace: `<ssh-pool>`, not `<ssh pool>`.
    if (/\s/.test(name)) throw new Error(`${at}: name \`${name}\` has whitespace`);
    if (seen.has(name)) throw new Error(`${POOLS_REFERENCE} names \`${name}\` twice`);
    seen.add(name);
    if (/`/.test(name) || /`/.test((entry as SettingEntry).default))
      throw new Error(`${at}: name and default are plain text`);
    const prose = description.replace(/`[^`]*`/g, "");
    if (/\]\(|<[a-z/!]|^#|\|/.test(prose))
      throw new Error(`${at}: description has a link, HTML, heading or table`);
    return entry as SettingEntry;
  });
}

const reference = () => readReference(readFileSync(join(ROOT, POOLS_REFERENCE), "utf8"));
const scopes = () => poolsScopes(topKeys(), observeTop);
const candidates = sourceCandidates(ROOT);

describe("reference/pools.json", () => {
  it("names every key the pools.json loader accepts, and nothing it does not", () => {
    const drift = comparePools(reference(), scopes(), candidates);
    expect(describePoolsDrift(drift)).toEqual([]);
  });

  it("finds the keys through the loader: the top level, a nested object and each provider", () => {
    const all = scopes();
    const keysAt = (prefix: string) =>
      new Set(
        all
          .find((scope) => scope.prefix === prefix)
          ?.contexts.flatMap((c) => [...acceptedKeys(c, candidates)]),
      );
    expect([...keysAt("")].sort()).toEqual(["pools", "repositories"]);
    expect([...keysAt("pools.<name>.")]).toEqual(
      expect.arrayContaining(["provider", "maxLeases", "runners", "keepHours"]),
    );
    expect([...keysAt("pools.<name>.")]).not.toContain("start");
    expect([...keysAt("pools.<name>.diskCheck.")].sort()).toEqual([
      "enabled",
      "maxWriteMs",
      "onSlowDisk",
    ]);
    expect([...keysAt("pools.<proxmox-pool>.providerConfig.tls.")].sort()).toEqual([
      "caFile",
      "fingerprint",
      "insecure",
      "serverName",
    ]);
    expect([...keysAt("repositories.<key>.")]).toEqual(
      expect.arrayContaining(["stack", "whenFull", "start", "listWhenDormant", "target"]),
    );
  });
});

describe("the drift check", () => {
  const real = () => reference();

  it("names a removed entry as missing, with the file to edit", () => {
    const entries = real().filter(
      (entry) => entry.name !== "pools.<proxmox-pool>.providerConfig.cpu",
    );
    expect(describePoolsDrift(comparePools(entries, scopes(), candidates))).toEqual([
      "reference/pools.json is missing `pools.<proxmox-pool>.providerConfig.cpu` (accepted by: proxmox providerConfig); add an entry",
    ]);
  });

  it("names a dynamic key entry as missing", () => {
    const entries = real().filter((entry) => entry.name !== "pools.<name>");
    expect(comparePools(entries, scopes(), candidates).missing.map((m) => m.name)).toEqual([
      "pools.<name>",
    ]);
  });

  it("names entries no loader accepts there as stale", () => {
    const extra = (name: string): SettingEntry => ({ name, description: "x", default: "none" });
    const entries = [
      ...real(),
      extra("pools.<name>.bogus"),
      // Accepted by a legacy entry, refused by a pool.
      extra("pools.<name>.start"),
      // Accepted by proxmox only, so not by every provider.
      extra("pools.<name>.providerConfig.pveNode"),
      extra("pools.<ssh-pool>.providerConfig.region"),
      extra("pools.<name>.diskCheck.budget"),
      extra("containers.<name>.image"),
    ];
    expect(comparePools(entries, scopes(), candidates).stale).toEqual([
      "pools.<name>.bogus",
      "pools.<name>.start",
      "pools.<name>.providerConfig.pveNode",
      "pools.<ssh-pool>.providerConfig.region",
      "pools.<name>.diskCheck.budget",
      "containers.<name>.image",
    ]);
  });

  it("names a key a validator starts to accept, nested ones too", () => {
    const accepting = (context: Context, key: string): Context => ({
      ...context,
      check: (value) => {
        const { [key]: _added, ...rest } = value;
        return context.check(rest);
      },
    });
    // The widened context replaces the real one in every scope that holds it.
    const widen = (prefix: string, key: string): Scope[] => {
      const all = scopes();
      const swap = new Map(
        all.find((scope) => scope.prefix === prefix)?.contexts.map((c) => [c, accepting(c, key)]),
      );
      return all.map((scope) => ({
        ...scope,
        contexts: scope.contexts.map((c) => swap.get(c) ?? c),
      }));
    };
    // The words a real addition would bring into the source.
    const words = [...candidates, "budgetMs", "gpu"];
    const disk = comparePools(real(), widen("pools.<name>.diskCheck.", "budgetMs"), words);
    expect(disk.missing).toEqual([{ name: "pools.<name>.diskCheck.budgetMs", by: "diskCheck" }]);
    const agent37 = comparePools(
      real(),
      widen("pools.<agent37-pool>.providerConfig.", "gpu"),
      words,
    );
    expect(agent37.missing.map((m) => m.name)).toEqual(["pools.<agent37-pool>.providerConfig.gpu"]);
  });

  it("names a fixed default the loader does not fill, and a wrong required claim", () => {
    const entries = real().map((entry) =>
      entry.name === "pools.<name>.keepHours"
        ? { ...entry, default: "12" }
        : entry.name === "pools.<name>.environmentMode"
          ? { ...entry, default: '"remote-key"' }
          : entry.name === "pools.<agent37-pool>.providerConfig.region"
            ? { ...entry, default: "required" }
            : entry,
    );
    expect(comparePools(entries, scopes(), candidates).defaults).toEqual([
      '`pools.<name>.environmentMode` has the default "remote-key", but the loader fills "match-local"',
      "`pools.<name>.keepHours` has the default 12, but the loader fills 8",
      "`pools.<agent37-pool>.providerConfig.region` says required, but agent37 providerConfig loads without it",
    ]);
  });
});

describe("the inventory fails closed", () => {
  it("when a validator stops rejecting unknown keys", () => {
    const open: Context = { id: "open", bases: [{}], check: () => null };
    expect(() => acceptedKeys(open, candidates)).toThrow("accepts any key");
  });

  it("when a base value is no longer valid", () => {
    const context: Context = {
      id: "c",
      bases: [{ a: 1 }],
      check: (v) => (v.a === 1 && Object.keys(v).length === 1 ? null : "bad"),
    };
    expect(() => acceptedKeys({ ...context, bases: [{ a: 2 }] }, candidates)).toThrow(
      "is not valid",
    );
  });

  it("when a validator knows a key no probe value satisfies", () => {
    const strict = (bases: Context["bases"]): Context => ({
      id: "strict",
      bases,
      check: (v) => {
        const other = Object.keys(v).find((k) => k !== "colour");
        if (other !== undefined) return `has unknown key "${other}"`;
        return Object.hasOwn(v, "colour") && v.colour !== "red" ? '"colour" must be "red"' : null;
      },
    });
    expect(() => acceptedKeys(strict([{}]), ["colour"])).toThrow(
      'knows "colour" but takes no probe value',
    );
    expect([...acceptedKeys(strict([{ colour: "red" }]), ["colour"])]).toEqual(["colour"]);
  });

  it("when the loader's shape has no keys, or a provider kind has no base", () => {
    expect(() =>
      acceptedKeys({ id: "top", bases: [{}], check: () => null, keys: [] }, candidates),
    ).toThrow("no keys");
    expect(() => poolsScopes(topKeys(), observeTop, ["ssh", "nimbus"])).toThrow(
      'provider "nimbus" has no base config',
    );
  });

  it("when the source scan finds too little", () => {
    expect(() => sourceCandidates(join(scratch, "nowhere"))).toThrow();
    expect(candidates.length).toBeGreaterThan(500);
  });

  it("when the reference is not a JSON array of three one-line strings", () => {
    expect(() => readReference("{}")).toThrow("must be a JSON array");
    expect(() => readReference("not json")).toThrow();
    expect(() => readReference('[{"name":"a","description":"b"}]')).toThrow("exactly");
    expect(() => readReference('[{"name":"a","description":"b\\nc","default":"x"}]')).toThrow(
      "one line",
    );
    expect(() =>
      readReference(
        '[{"name":"a","description":"b","default":"x"},{"name":"a","description":"c","default":"x"}]',
      ),
    ).toThrow("twice");
    expect(() =>
      readReference('[{"name":"pools.<ssh pool>.x","description":"b","default":"x"}]'),
    ).toThrow("whitespace");
    expect(() => readReference('[{"name":"a","description":"see [x](y)","default":"x"}]')).toThrow(
      "link",
    );
  });
});
