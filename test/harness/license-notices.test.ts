import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { build, type Metafile } from "esbuild";
import { describe, expect, it } from "vitest";
import { ANTIGRAVITY_PLUGIN } from "../../src/harness/antigravity/build.js";
import {
  bundleOptions,
  LICENSE_COPIES,
  type PluginBuild,
  REPO_ROOT,
} from "../../src/harness/build.js";
import { CLAUDE_CODE_PLUGIN } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME } from "../../src/harness/codex/build.js";
import { OPENCODE_PLUGIN } from "../../src/harness/opencode/build.js";
import { PI_PLUGIN } from "../../src/harness/pi/build.js";
import { tempDir } from "../store/helpers.js";

const SHIPPED_PLUGINS: readonly [string, PluginBuild][] = [
  ["claude-code", CLAUDE_CODE_PLUGIN],
  ["codex-runtime", CODEX_RUNTIME],
  ["pi", PI_PLUGIN],
  ["opencode", OPENCODE_PLUGIN],
  ["antigravity", ANTIGRAVITY_PLUGIN],
];

const MANIFESTS = [
  "package.json",
  "plugins/claude-code/.claude-plugin/plugin.json",
  "plugins/claude-code/package.json",
  "plugins/antigravity/plugin.json",
  "plugins/opencode/package.json",
  "plugins/pi/package.json",
] as const;

const VENDORED_README = ["src/runners/python/README.md", "src/core/code/count/README.md"] as const;

const BUILD = { timeout: 60_000 };

/** Every npm package (name and version) whose code esbuild pulls into the CLI bundle. */
async function bundledPackages(): Promise<Map<string, string>> {
  const result = await build({
    ...bundleOptions(CLAUDE_CODE_PLUGIN, tempDir("squeal-notices-")),
    write: false,
    metafile: true,
  });
  const metafile = result.metafile as Metafile;
  const packages = new Map<string, string>();
  for (const input of Object.keys(metafile.inputs)) {
    if (!input.includes("node_modules")) continue;
    let cur = dirname(join(REPO_ROOT, input));
    while (cur !== dirname(cur)) {
      const manifest = join(cur, "package.json");
      if (existsSync(manifest)) {
        const pkg = JSON.parse(readFileSync(manifest, "utf8")) as {
          name?: string;
          version?: string;
        };
        if (pkg.name !== undefined && pkg.version !== undefined) {
          packages.set(pkg.name, pkg.version);
        }
        break;
      }
      cur = dirname(cur);
    }
  }
  return packages;
}

/** Package name and version pinned in a vendored grammar README table (`| Package | \`name\` x.y.z`). */
function vendoredPackage(readmePath: string): [string, string] {
  const text = readFileSync(join(REPO_ROOT, readmePath), "utf8");
  const match = /\|\s*Package\s*\|\s*`([^`]+)`\s+(\d+\.\d+\.\d+)/.exec(text);
  if (match?.[1] === undefined || match[2] === undefined) {
    throw new Error(`could not parse vendored package version from ${readmePath}`);
  }
  return [match[1], match[2]];
}

describe("Apache-2.0 license and third-party notices", () => {
  it("keeps Apache-2.0 in root LICENSE and every licensed manifest", () => {
    const license = readFileSync(join(REPO_ROOT, "LICENSE"), "utf8");
    expect(license).toContain("Apache License");
    expect(license).toContain("Version 2.0, January 2004");
    for (const path of MANIFESTS) {
      const manifest = JSON.parse(readFileSync(join(REPO_ROOT, path), "utf8")) as {
        license?: string;
      };
      expect(manifest.license, path).toBe("Apache-2.0");
    }
  });

  it.each(SHIPPED_PLUGINS)(
    "copies LICENSE and THIRD_PARTY_NOTICES into %s and commits them in sync",
    (_, plugin) => {
      for (const copy of LICENSE_COPIES) {
        expect(plugin.copies).toContainEqual(copy);
        const source = readFileSync(join(REPO_ROOT, copy.from), "utf8");
        const committed = readFileSync(join(plugin.pluginDir, copy.to), "utf8");
        expect(committed, `${plugin.pluginDir}/${copy.to}`).toBe(source);
      }
    },
  );

  it(
    "lists every esbuild-bundled dependency and vendored grammar in THIRD_PARTY_NOTICES",
    BUILD,
    async () => {
      const notices = readFileSync(join(REPO_ROOT, "THIRD_PARTY_NOTICES"), "utf8");
      const bundled = await bundledPackages();
      expect(bundled.size).toBeGreaterThan(0);
      for (const [name, version] of bundled) {
        expect(notices, `${name} ${version}`).toContain(`\n${name} ${version}`);
      }
      for (const readme of VENDORED_README) {
        const [name, version] = vendoredPackage(readme);
        expect(notices, `${name} ${version} (${readme})`).toContain(`\n${name} ${version}`);
      }
    },
  );

  it("checks plugin LICENSE and THIRD_PARTY_NOTICES copies in CI drift diffs", () => {
    const ci = readFileSync(join(REPO_ROOT, ".github/workflows/ci.yml"), "utf8");
    const runs = [
      ...ci.matchAll(/- name: Bundles match the build\n(?: {8}.*\n)*? {8}run: (.*)\n/g),
    ];
    expect(runs).toHaveLength(2);
    for (const [, command] of runs) {
      expect(command).toContain("plugins/*/LICENSE");
      expect(command).toContain("plugins/*/THIRD_PARTY_NOTICES");
    }
  });
});
