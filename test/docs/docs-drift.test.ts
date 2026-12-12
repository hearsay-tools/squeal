/**
 * Row 005-165 (spec 005 D6): the release documentation drift check. The
 * offline cases pin the checker; the contract case runs only when
 * `SQUEAL_DOCS_CONTRACT` names a local copy of the site's
 * `docs-contract.json` (`.github/workflows/docs-drift.yml` fetches it):
 *
 *   SQUEAL_DOCS_CONTRACT=/path/to/docs-contract.json \
 *     pnpm exec vitest run test/docs/docs-drift.test.ts
 *
 * No case reaches the network or runs a command named by the data.
 */
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, vi } from "vitest";
import { main } from "../../src/cli/main.js";
import * as configFile from "../../src/core/daemon/config-file.js";
import { loadPolicy, POLICY_FILE } from "../../src/core/daemon/policy.js";
import { loadUserConfig, userConfigPath } from "../../src/core/daemon/user-config.js";
import {
  loadRemoteSettings,
  poolsSettingsPath,
} from "../../src/core/runner-host/remote/settings.js";
import {
  checkExamples,
  compareNames,
  type DocsContract,
  describeDrift,
  type ExampleKind,
  type ExampleLoader,
  helpFamilies,
  type LocalNames,
  leafPaths,
  parseContract,
} from "./docs-contract.js";

// The shapes are read from the loaders' own calls, not restated here.
vi.mock("../../src/core/daemon/config-file.js", async (importOriginal) => {
  const original = await importOriginal<typeof configFile>();
  return { ...original, loadConfigFile: vi.fn(original.loadConfigFile) };
});

const scratch = mkdtempSync(join(tmpdir(), "squeal-docs-drift-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
let fixtures = 0;
function fixture(): string {
  const dir = join(scratch, String(fixtures++));
  mkdirSync(dir, { recursive: true });
  return dir;
}
/** A config home of its own: no real `~/.config/squeal` is read. */
function fixtureEnv(): NodeJS.ProcessEnv {
  return { XDG_CONFIG_HOME: fixture(), HOME: fixture() };
}

/** The `Shape` the loader passed for `path`, from its first call after `load`. */
function shapeOf(load: () => unknown, path: string): object {
  const spy = vi.mocked(configFile.loadConfigFile);
  spy.mockClear();
  load();
  const call = spy.mock.calls.find(([at]) => at === path);
  if (call === undefined) throw new Error(`no loadConfigFile call for ${path}`);
  return call[1];
}

function localNames(): LocalNames {
  const root = fixture();
  const env = fixtureEnv();
  let help = "";
  main(["--help"], { stdout: (text) => (help += text), stderr: () => {} });
  return {
    repository: leafPaths(shapeOf(() => loadPolicy(root), join(root, POLICY_FILE))),
    host: leafPaths(shapeOf(() => loadUserConfig({ env }), userConfigPath(env))),
    commands: helpFamilies(help),
  };
}

const LOADERS: Readonly<Record<ExampleKind, ExampleLoader>> = {
  repository: (config) => {
    const root = fixture();
    writeFileSync(join(root, POLICY_FILE), JSON.stringify(config));
    return loadPolicy(root).problems;
  },
  // Many CPUs, so a large `hostSlots` is not cut on a small CI machine.
  host: (config) => {
    const env = fixtureEnv();
    mkdirSync(join(env.XDG_CONFIG_HOME as string, "squeal"), { recursive: true });
    writeFileSync(userConfigPath(env), JSON.stringify(config));
    return loadUserConfig({ env, cpus: 1024 }).problems;
  },
  pools: (config) => {
    const env = fixtureEnv();
    mkdirSync(join(env.XDG_CONFIG_HOME as string, "squeal"), { recursive: true });
    writeFileSync(poolsSettingsPath(env), JSON.stringify(config));
    return loadRemoteSettings(env).problems;
  },
};

function contractOf(local: LocalNames, more: Partial<DocsContract> = {}): DocsContract {
  return { schema: 1, version: "0.0.0", ...local, examples: [], ...more };
}

describe("the local names", () => {
  const local = localNames();

  it("reads every leaf of squeal.config.json and the user config from the loaders", () => {
    expect(local.repository).toContain("checks");
    expect(local.repository).toContain("ci.proof.ignore");
    expect(local.repository).toContain("watcher.legacy");
    expect(local.host).toContain("capacity.hostSlots");
    expect(local.host).toContain("runner.hostIdleMinutes");
    expect(local.host).not.toContain("capacity");
  });

  it("lists the public command families, ci and pools among them, without private ones", () => {
    expect(local.commands).toEqual(expect.arrayContaining(["status", "checks", "ci", "pools"]));
    for (const name of ["daemon", "runner-host", "codex-runtime", "store-process"]) {
      expect(local.commands).not.toContain(name);
    }
  });

  it("finds no drift in a contract made of them", () => {
    expect(compareNames(contractOf(local), local)).toEqual([]);
  });

  it("names missing and stale entries of each list", () => {
    const contract = contractOf(local, {
      repository: [...local.repository.filter((name) => name !== "checks"), "old.key"],
      commands: [...local.commands, "gone"],
    });
    const drift = compareNames(contract, local);
    expect(drift).toEqual([
      { list: "repository", missing: ["checks"], stale: ["old.key"] },
      { list: "commands", missing: [], stale: ["gone"] },
    ]);
    expect(describeDrift(drift, [])).toBe(
      [
        "repository: missing on the site: checks",
        "repository: stale on the site: old.key",
        "commands: stale on the site: gone",
      ].join("\n"),
    );
  });
});

describe("the examples", () => {
  it("accepts examples each real loader takes", () => {
    const examples = [
      { source: "a.md#1", kind: "repository", config: { watcher: { legacy: false } } },
      { source: "b.md#2", kind: "host", config: { capacity: { hostSlots: 64 } } },
      { source: "c.md#3", kind: "pools", config: {} },
    ] as const;
    expect(checkExamples(examples, LOADERS)).toEqual([]);
  });

  it("names a rejected example by its source with the loader's problems", () => {
    const examples = [
      { source: "cookbook.md#ok", kind: "repository", config: {} },
      { source: "cookbook.md#typo", kind: "repository", config: { watchr: {} } },
      { source: "hosts.md#slots", kind: "host", config: { capacity: { hostSlots: 0 } } },
      { source: "pools.md#bad", kind: "pools", config: { pools: 3 } },
    ] as const;
    const rejected = checkExamples(examples, LOADERS);
    expect(rejected.map(({ source }) => source)).toEqual([
      "cookbook.md#typo",
      "hosts.md#slots",
      "pools.md#bad",
    ]);
    expect(rejected[0]?.problems).toEqual(['unknown key "watchr"']);
    expect(describeDrift([], rejected)).toContain(
      'example cookbook.md#typo (repository) rejected: unknown key "watchr"',
    );
  });
});

describe("a broken contract fails closed", () => {
  const good = {
    schema: 1,
    version: "0.1.807",
    repository: ["checks"],
    host: ["capacity.hostSlots"],
    commands: ["status"],
    examples: [{ source: "cookbook.md#a", kind: "repository", config: {} }],
  };
  const errorsOf = (value: unknown): readonly string[] => {
    const parsed = parseContract(typeof value === "string" ? value : JSON.stringify(value));
    return "errors" in parsed ? parsed.errors : [];
  };

  it("parses a well-formed contract, any version", () => {
    expect(parseContract(JSON.stringify(good))).toEqual({ contract: good });
    expect(errorsOf({ ...good, version: "9.9.9" })).toEqual([]);
  });

  it.each([
    ["not JSON", "<html>", /^not valid JSON/],
    ["an array", [], /^must be a JSON object$/],
    ["another schema", { ...good, schema: 2 }, /^"schema" must be 1, got 2$/],
    ["no version", { ...good, version: "" }, /^"version" must be a non-empty string/],
    ["an unknown key", { ...good, extra: true }, /^unknown key "extra"$/],
    ["an empty list", { ...good, commands: [] }, /^"commands" must be a non-empty array/],
    ["a non-string name", { ...good, host: [1] }, /^"host\[0\]" must be a non-empty name/],
    ["a repeated name", { ...good, repository: ["a", "a"] }, /^"repository\[1\]" repeats "a"$/],
    ["no examples", { ...good, examples: undefined }, /^"examples" must be a non-empty array/],
    ["empty examples", { ...good, examples: [] }, /^"examples" must be a non-empty array/],
    [
      "an unknown kind",
      { ...good, examples: [{ source: "x", kind: "shell", config: {} }] },
      /^"examples\[0\].kind" must be one of/,
    ],
    [
      "a config that is not an object",
      { ...good, examples: [{ source: "x", kind: "host", config: "squeal run" }] },
      /^"examples\[0\].config" must be a JSON object$/,
    ],
    [
      "an example without source",
      { ...good, examples: [{ kind: "host", config: {} }] },
      /^"examples\[0\].source" must be a non-empty string$/,
    ],
  ])("refuses %s", (_name, value, error) => {
    const errors = errorsOf(value);
    expect(errors).toHaveLength(1);
    expect(errors[0]).toMatch(error);
  });
});

const contractPath = process.env.SQUEAL_DOCS_CONTRACT;

describe.runIf(contractPath !== undefined && contractPath !== "")("the published contract", () => {
  it("matches this checkout's settings, commands and examples", () => {
    const parsed = parseContract(readFileSync(contractPath as string, "utf8"));
    if ("errors" in parsed) {
      throw new Error(`${contractPath} is not a usable contract:\n${parsed.errors.join("\n")}`);
    }
    const { contract } = parsed;
    const report = describeDrift(
      compareNames(contract, localNames()),
      checkExamples(contract.examples, LOADERS),
    );
    // The version is informational: the site may document an earlier patch.
    expect(report, `docs-contract.json for ${contract.version}:\n${report}`).toBe("");
  });
});
