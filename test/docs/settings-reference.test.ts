/**
 * Row 005-168 (spec 005 D6): `reference/repository.json` and
 * `reference/host.json` hold every setting `squeal.config.json` and the
 * user-level `config.json` take, nested entries included, with the loader's
 * defaults. Offline: the shapes come from the loaders' own calls and no
 * command runs. A failure names each missing, stale or wrong entry and the
 * file to edit.
 */
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, vi } from "vitest";
import * as configFile from "../../src/core/daemon/config-file.js";
import { loadPolicy, POLICY_FILE } from "../../src/core/daemon/policy.js";
import { loadUserConfig, userConfigPath } from "../../src/core/daemon/user-config.js";
import {
  compareSettings,
  defaultFacts,
  parseSettings,
  type SettingEntry,
} from "./settings-catalog.js";
import { discoverSettings } from "./settings-discovery.js";
import { hostPlan, repositoryPlan } from "./settings-plans.js";

vi.mock("../../src/core/daemon/config-file.js", async (importOriginal) => {
  const original = await importOriginal<typeof configFile>();
  return { ...original, loadConfigFile: vi.fn(original.loadConfigFile) };
});

const scratch = mkdtempSync(join(tmpdir(), "squeal-settings-reference-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
let fixtures = 0;
function fixture(): string {
  const dir = join(scratch, String(fixtures++));
  mkdirSync(dir, { recursive: true });
  return dir;
}

/** The `Shape` the loader passed for `path`, from its call during `load`. */
function shapeOf(load: () => unknown, path: string): object {
  const spy = vi.mocked(configFile.loadConfigFile);
  spy.mockClear();
  load();
  const call = spy.mock.calls.find(([at]) => at === path);
  if (call === undefined) throw new Error(`no loadConfigFile call for ${path}`);
  return call[1];
}

const root = fixture();
function shapeOfHost(): object {
  const env = fixtureEnv();
  return shapeOf(() => loadUserConfig({ env }), userConfigPath(env));
}
const repository = repositoryPlan(shapeOf(() => loadPolicy(root), join(root, POLICY_FILE)));
const host = hostPlan(shapeOfHost());

function fixtureEnv(): NodeJS.ProcessEnv {
  return { XDG_CONFIG_HOME: fixture(), HOME: fixture() };
}

const REPOSITORY_FILE = "reference/repository.json";
const HOST_FILE = "reference/host.json";

/** The checked-in file, parsed; a file that does not parse fails here with its errors. */
function entriesOf(file: string): readonly SettingEntry[] {
  const parsed = parseSettings(readFileSync(join(import.meta.dirname, "../..", file), "utf8"));
  if ("errors" in parsed) throw new Error(`${file} is not usable:\n${parsed.errors.join("\n")}`);
  return parsed.entries;
}

const cases = [
  {
    file: REPOSITORY_FILE,
    plan: repository,
    // The policy loader reads no machine fact; one empty load is its defaults.
    empties: () => [loadPolicy(fixture()).policy],
    sentinels: [
      "stop.maxHolds",
      "checks[].limits.deferUnderLoad.maxDeferMs",
      "pytest[].batchSize",
      "pytest[].slots.max",
      "jest[].warmMemoryLimitMb",
      "containers.<name>.dockerfileInputs",
      "runtimeFiles[].createdByRun",
      "requires.commands.<glob>[].version",
    ],
  },
  {
    file: HOST_FILE,
    plan: host,
    // Two machines: a default that follows the CPU count is not one fixed value.
    empties: () => [
      loadUserConfig({ env: fixtureEnv(), cpus: 4 }).config,
      loadUserConfig({ env: fixtureEnv(), cpus: 64 }).config,
    ],
    sentinels: ["capacity.hostSlots", "capacity.projects.<path>.slots", "runner.hostIdleMinutes"],
  },
] as const;

describe.each(cases)("$file", ({ file, plan, empties, sentinels }) => {
  const discovery = discoverSettings(plan);
  const facts = defaultFacts(plan, discovery, empties());

  it("is discovered from the loader without a problem, nested entries included", () => {
    expect(discovery.problems).toEqual([]);
    expect(discovery.names).toEqual(expect.arrayContaining([...sentinels]));
  });

  it("lists every setting the loader takes, and no other, with its default", () => {
    const report = compareSettings(file, entriesOf(file), discovery.names, facts);
    expect(report, report.join("\n")).toEqual([]);
  });

  it("names a nested setting the file omits, and the file to edit", () => {
    const [name] = sentinels.slice(-1);
    const entries = entriesOf(file).filter((entry) => entry.name !== name);
    expect(compareSettings(file, entries, discovery.names, facts)).toEqual([
      `${file}: missing "${name}"; add an entry for it`,
    ]);
  });

  it("names a setting the loader no longer takes", () => {
    const entries = [
      ...entriesOf(file),
      { name: "capacity.gone", description: "Gone.", default: "1" },
      { name: "checks[].limits.gone", description: "Gone.", default: "none" },
    ];
    expect(compareSettings(file, entries, discovery.names, facts)).toEqual([
      `${file}: stale "capacity.gone"; the loader takes no such setting, remove it`,
      `${file}: stale "checks[].limits.gone"; the loader takes no such setting, remove it`,
    ]);
  });
});

describe("a default the loader does not apply", () => {
  const discovery = discoverSettings(repository);
  const facts = defaultFacts(repository, discovery, [loadPolicy(fixture()).policy]);
  const withDefault = (name: string, text: string): SettingEntry[] =>
    entriesOf(REPOSITORY_FILE).map((entry) =>
      entry.name === name ? { ...entry, default: text } : entry,
    );
  const at = (name: string, text: string) =>
    `${REPOSITORY_FILE}: "${name}" default ${JSON.stringify(text)}`;

  it.each([
    ["a fixed key's", "slow.maxWorkers", "3", "is not the loader's default, 2"],
    [
      "a fixed key's words",
      "runner.timeoutMs",
      "ten minutes",
      "is not the loader's default, 600000",
    ],
    ["a nested entry's", "pytest[].args", '["-x"]', "is not the loader's default, []"],
    [
      "a map entry's",
      "containers.<name>.keyMode",
      '"image-id"',
      'is not the loader\'s default, "build-content"',
    ],
    [
      "an unset key's JSON",
      "checks[].quietMs",
      "0",
      "is a JSON value, but the loader leaves it unset; describe it in words",
    ],
    [
      "a required key's",
      "pytest[].include",
      "none",
      'must start with "required": the loader rejects an entry without it',
    ],
  ])("is named: %s", (_case, name, text, why) => {
    const report = compareSettings(
      REPOSITORY_FILE,
      withDefault(name, text),
      discovery.names,
      facts,
    );
    expect(report).toEqual([`${at(name, text)} ${why}`]);
  });

  it("is named when a machine-dependent default is given as one value", () => {
    const hostDiscovery = discoverSettings(host);
    const hostFacts = defaultFacts(host, hostDiscovery, cases[1].empties());
    const entries = entriesOf(HOST_FILE).map((entry) =>
      entry.name === "capacity.hostSlots" ? { ...entry, default: "15" } : entry,
    );
    expect(compareSettings(HOST_FILE, entries, hostDiscovery.names, hostFacts)).toEqual([
      `${HOST_FILE}: "capacity.hostSlots" default "15" is a JSON value, but it is not one fixed value; describe it in words`,
    ]);
  });
});
