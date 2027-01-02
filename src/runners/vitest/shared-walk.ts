import { readFileSync } from "node:fs";
import { findPackageJSON } from "node:module";
import { isAbsolute, join } from "node:path";
import type { Plugin } from "vite";
import type { TestProject } from "vitest/node";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import type { WalkSettings } from "../../core/types/runner.js";
import { type ImportClosure, packageName } from "./graph.js";
import { longerExtensions, type ProjectInputs } from "./project.js";

/*
 * Row 032-1082: a worktree may take over the walk of a test file that another
 * worktree of the clone made, when the files that led its imports are the same
 * here. The engine compares those. This module says what the engine cannot
 * see: the settings that lead imports, and whether they lead them by the
 * rules that the engine compares (`shared_walks` there).
 *
 * Whatever is not known to follow the rules is walked, never trusted.
 */

/**
 * Plugins with a hook that could lead an import, whose published code was read
 * for this row (Vite 8.4.0 and the one of Vitest 4.1.10, Vitest 4.1.10 and
 * 5.0.3, `@vitejs/plugin-react` 6.0.3, `@tailwindcss/vite` 4.3.2). Each
 * resolves only names of its own, or by the rules of Vite's resolver, and
 * none reads another project file to decide what a module imports. Exact
 * names: anyone can call a plugin `vite:mine`.
 */
const KNOWN_PLUGINS: ReadonlySet<string> = new Set([
  "alias",
  "builtin:oxc-runtime",
  "builtin:vite-dynamic-import-vars",
  "builtin:vite-json",
  "builtin:vite-resolve",
  "squeal:root",
  "vite:asset",
  "vite:asset-import-meta-url",
  "vite:build-html",
  "vite:bundled-dev-client-imports",
  "vite:client-inject",
  "vite:css",
  "vite:css-analysis",
  "vite:css-post",
  "vite:define",
  "vite:dynamic-import-vars",
  "vite:forward-console",
  "vite:html-inline-proxy",
  "vite:import-analysis",
  "vite:import-glob",
  "vite:modulepreload-polyfill",
  "vite:optimized-deps",
  "vite:oxc",
  "vite:pre-alias",
  "vite:resolve-builtin",
  "vite:resolve-builtin:get-environment",
  "vite:resolve-dev",
  "vite:wasm-helper",
  "vite:watch-package-data",
  "vite:worker",
  "vite:worker-import-meta-url",
  "vitest",
  "vitest:automock",
  "vitest:browser:loader",
  "vitest:browser:loader:post",
  "vitest:config",
  "vitest:config:append",
  "vitest:config:cli",
  "vitest:config:server",
  "vitest:config:server-defaults",
  "vitest:coverage-transform",
  "vitest:css-disable",
  "vitest:css-empty-post",
  "vitest:environments-module-runner",
  "vitest:meta-env-replacer",
  "vitest:mocks",
  "vitest:normalize-optimizer",
  "vitest:normalize-url",
  "vitest:project",
  "vitest:project:name",
  "vitest:project:server",
  "vitest:resolve-core",
  "vitest:resolve-root",
  "vitest:ssr-module-runner-fixer",
  "vitest:tags",
  "vitest:test-config",
  "vitest:ui-injector",
  "vite:react-refresh",
  "vite:react-virtual-preamble",
  "vite:react:refresh-wrapper",
  "@tailwindcss/vite:generate:serve",
  "@tailwindcss/vite:scan",
]);

/**
 * A plugin with only these leads no import: they give settings, which are read
 * after them and compared, or serve a page or a build, which no test run has.
 */
const HARMLESS: ReadonlySet<string> = new Set([
  "name",
  "version",
  "enforce",
  "apply",
  "api",
  "config",
  "configEnvironment",
  "configResolved",
  "configureVitest",
  "transformIndexHtml",
  "generateBundle",
  "writeBundle",
  "closeBundle",
  "buildEnd",
]);

/**
 * They run after all settings were read, and get the plugins too. So one of these
 * can put a resolver of its own into a plugin whose code was read, and nothing
 * shows that here (032-1413).
 */
const LATE = ["configResolved", "configureVitest"] as const;

function isLate(plugin: Plugin): boolean {
  if (KNOWN_PLUGINS.has(plugin.name)) return false;
  return LATE.some((key) => (plugin as unknown as Record<string, unknown>)[key] !== undefined);
}

function leads(plugin: Plugin, react6: boolean): boolean {
  if (KNOWN_PLUGINS.has(plugin.name)) return false;
  // Its `options` does nothing inside Vite. In other major versions the plugin
  // of this name can run the project's own Babel plugins.
  const known = react6 && plugin.name === "vite:react-babel" ? "options" : null;
  return [...fields(plugin)].some(
    (key) =>
      (plugin as unknown as Record<string, unknown>)[key] !== undefined &&
      !HARMLESS.has(key) &&
      key !== known,
  );
}

/** Its own names and those of its class: Vite finds a hook at either. */
function fields(plugin: object): Set<string> {
  const names = new Set<string>();
  for (let at = plugin; at && at !== Object.prototype; at = Object.getPrototypeOf(at)) {
    for (const name of Object.getOwnPropertyNames(at)) names.add(name);
  }
  names.delete("constructor");
  return names;
}

/** Whether the project's `@vitejs/plugin-react` is of the major version that was read. */
function hasReact6(project: TestProject): boolean {
  const { configFile, root } = project.vite.config;
  const versions = [configFile, join(root, "x.js")].flatMap((from) => {
    if (!from) return [];
    try {
      const file = findPackageJSON("@vitejs/plugin-react", from);
      return file ? [JSON.parse(readFileSync(file, "utf8")).version] : [];
    } catch {
      return [];
    }
  });
  return versions.length > 0 && versions.every((v) => /^6\./.test(String(v)));
}

/**
 * The settings of `project` that lead its imports, and the files that its
 * aliases name; `undefined` where one of them cannot be compared, so every
 * walk is made here.
 */
export function walkSettings(
  project: TestProject,
  inputs: ProjectInputs,
  paths: WorktreePaths,
): WalkSettings | undefined {
  if (Number.parseInt(project.vitest.version, 10) < 4 || longerExtensions(project)) return;
  for (const file of inputs.configFiles) {
    if (!paths.isProjectFile(file) && !file.includes("/node_modules/")) return;
  }
  const { config, environments } = project.vite;
  const react6 = hasReact6(project);
  const targets = new Set<RelativePath>();
  const said: unknown[] = [];
  const late = new Set<string>();
  for (const each of [config, ...Object.values(environments).map((e) => e.config)]) {
    const { resolve, plugins } = each;
    if (resolve.tsconfigPaths || resolve.preserveSymlinks) return;
    const options = compilerOptions(each);
    if (options === undefined) return;
    if (plugins.some((p) => leads(p, react6))) return;
    for (const plugin of plugins) if (isLate(plugin)) late.add(plugin.name);
    // The list trusts by name, and a project's own plugin can have one of these
    // names, as Rollup's alias plugin has. Then the name is there twice.
    const known = plugins.map((p) => p.name).filter((name) => KNOWN_PLUGINS.has(name));
    if (new Set(known).size < known.length) return;
    // Vite always adds its own `alias` (read in 6.0.0, 6.4.6, 7.0.0, 7.3.8,
    // 8.0.0 and 8.4.6), but Vite 8 has another in its place where it bundles.
    if (!known.includes("alias")) return;
    const aliases: string[][] = [];
    for (const { find, replacement, customResolver } of resolve.alias) {
      if (customResolver !== undefined && customResolver !== null) return;
      const to = aliasTarget(replacement, paths);
      if (to === undefined) return;
      if (to.path !== undefined && !/\$[\d&]/.test(to.path)) targets.add(to.path);
      aliases.push([String(find), to.text]);
    }
    // Those that can lead an import. Vite adds others by who started it: one
    // that forwards the console for an agent, one that sets the root for us.
    const leading = plugins.filter((p) => p.resolveId || p.load || p.transform);
    said.push({ ...resolve, alias: aliases, plugins: leading.map((p) => p.name), options });
  }
  const { publicDir } = config;
  if (publicDir && !paths.isProjectFile(publicDir)) return;
  const served = publicDir ? paths.toRelative(publicDir) : null;
  said.push(config.publicDir, config.root, project.config.root);
  said.push(config.mode, String(config.isProduction));
  // The only list among these: the engine asks for the walks of such a project here.
  said.push([...late].sort(compare));
  const settings = JSON.stringify(said, (_, v) =>
    v instanceof RegExp ? String(v) : typeof v === "string" ? paths.relativizeText(v) : v,
  );
  return {
    settings,
    targets: [...targets].sort(compare),
    folders: served === null ? [] : [served],
  };
}

/**
 * What a module's text becomes before Vite looks for its imports.
 * `undefined`: it names a tsconfig that nothing compares, or puts an import
 * into a module whose source does not have it.
 */
function compilerOptions(config: object): Record<string, unknown> | undefined {
  const { tsconfig, define, oxc, esbuild, build } = config as Record<string, unknown>;
  if (tsconfig) return undefined;
  const { dynamicImportVarsOptions: imported } = (build ?? {}) as Record<string, unknown>;
  const options = { define, oxc, esbuild, imported };
  let imports = false;
  JSON.stringify(options, (_, v) => {
    imports ||= typeof v === "string" && /\bimport\b/.test(v);
    return v;
  });
  return imports ? undefined : options;
}

/** Where an alias leads. `undefined`: to a file outside the worktree, which nothing compares. */
function aliasTarget(
  replacement: string,
  paths: WorktreePaths,
): { text: string; path?: RelativePath } | undefined {
  const installed = replacement.lastIndexOf("/node_modules/");
  if (installed >= 0) return { text: replacement.slice(installed) };
  if (!isAbsolute(replacement)) {
    // A package, or a path from the importer: the rules of any import.
    return { text: replacement };
  }
  const file = replacement.replace(/\/+$/, "") as AbsolutePath;
  if (file === paths.root) return { text: "." };
  const path = paths.toRelative(file);
  return path === null || !paths.isProjectFile(file) ? undefined : { text: path, path };
}

/**
 * Whether a walk went through a file that no list names: outside the worktree and
 * no package. Or it has an import that led nowhere, and no list says so.
 */
export function leftWorktree(graph: ImportClosure, paths: WorktreePaths): boolean {
  if (graph.untold) return true;
  for (const file of [...graph.files, ...graph.missing]) {
    if (!paths.isProjectFile(file) && !file.includes("/node_modules/")) return true;
  }
  // A package by a path no lookup of the engine can follow.
  for (const names of graph.bare.values()) {
    for (const name of names) if (packageName(name) === null) return true;
  }
  return false;
}
