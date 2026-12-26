import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import {
  buildPlugin,
  LAUNCHER_COPY,
  LICENSE_COPIES,
  type PluginBuild,
  REPO_ROOT,
  rootVersion,
} from "../build.js";

/*
 * The native Antigravity plugin's build, on the shared one in
 * src/harness/build.ts (spec 024 D1, D5): the hook entries' bundles beside the
 * CLI, the daemon and the runtime files in `dist/`, the root version in
 * `plugin.json`, the skill copied from the Claude Code plugin with one line
 * for Antigravity (`ANTIGRAVITY_SKILL_NOTE`), the setup skill unchanged
 * (005-148), the impact skill unchanged (015-137), and the launcher (005-76).
 * `plugin.json`, `hooks.json`, `hooks/run` and `README.md` are committed
 * sources the build never writes, besides the version. On the native
 * 0.2.0-beta.163 root that version is the stable one (`antigravityPluginVersion`).
 * Run by `pnpm run build:plugin`.
 */

export const ANTIGRAVITY_PLUGIN_DIR = join(REPO_ROOT, "plugins/antigravity");
export const ANTIGRAVITY_PLUGIN_DIST = join(ANTIGRAVITY_PLUGIN_DIR, "dist");
/** D1: the skill's source, and where the build copies it in the plugin. */
export const SKILL_SOURCE = "plugins/claude-code/skills/squeal";
export const ANTIGRAVITY_SKILL = "skills/squeal";
/** Row 005-148: the setup skill's source, copied unchanged as the Codex runtime copies it. */
export const SETUP_SKILL_SOURCE = "plugins/claude-code/skills/setup";
export const ANTIGRAVITY_SETUP_SKILL = "skills/setup";
/** Spec 015 D11 (2026-12-07, rows 015-137, 015-139): the optimize skill, copied unchanged as setup is. */
export const OPTIMIZE_SKILL_SOURCE = "plugins/claude-code/skills/optimize";
export const ANTIGRAVITY_OPTIMIZE_SKILL = "skills/optimize";

export const ANTIGRAVITY_PLUGIN: PluginBuild = {
  pluginDir: ANTIGRAVITY_PLUGIN_DIR,
  entriesDir: "src/harness/antigravity/entries",
  versionedFiles: ["plugin.json"],
  copies: [
    { from: SKILL_SOURCE, to: ANTIGRAVITY_SKILL },
    { from: SETUP_SKILL_SOURCE, to: ANTIGRAVITY_SETUP_SKILL },
    { from: OPTIMIZE_SKILL_SOURCE, to: ANTIGRAVITY_OPTIMIZE_SKILL },
    LAUNCHER_COPY,
    ...LICENSE_COPIES,
  ],
};

/**
 * The line the Antigravity copy of the skill adds after its title (D1), as
 * the Codex copy's, with one difference: Antigravity puts the plugin's `bin/`
 * on its agent shells' PATH, so `bin/squeal` makes bare `squeal` work there
 * (gh-369). The line still names the command the primer names, the launcher
 * in `$PLUGIN_DATA` once Squeal keeps its copies there, for a shell without
 * that PATH. `plugin install` replaces the plugin root in place, so the line
 * names this version's kept skill.
 */
export const ANTIGRAVITY_SKILL_NOTE =
  "Under Antigravity the plugin's `bin/squeal` is on the agent shell's PATH, so `squeal` in this skill and its references runs the installed plugin's CLI. Where `squeal` does not resolve, run the command the SQUEAL messages name. That is the launcher `<plugin data>/bin/squeal`, in the plugin data directory where Squeal keeps a copy of each version; before the first copy, it is `node --disable-warning=ExperimentalWarning \"<plugin root>/dist/cli/squeal.mjs\"`, the plugin root being the directory that holds `skills/squeal/`. The last line of a FAIL report names it too. A plugin update replaces the plugin root of the version a session started on; this skill stays readable at `<plugin data>/versions/<version>/skills/squeal/`, the path the SessionStart message names.";

const SKILL_TITLE = "# Squeal\n";

/** Inserts `ANTIGRAVITY_SKILL_NOTE` after the title of the copy's `SKILL.md`. */
export function noteAntigravityCommand(skillDir: string): void {
  const path = join(skillDir, "SKILL.md");
  const text = readFileSync(path, "utf8");
  const at = text.indexOf(SKILL_TITLE);
  if (at < 0) throw new Error(`squeal build: ${path} has no "${SKILL_TITLE.trim()}" title`);
  const after = at + SKILL_TITLE.length;
  writeFileSync(path, `${text.slice(0, after)}\n${ANTIGRAVITY_SKILL_NOTE}\n${text.slice(after)}`);
}

/** The native release whose Antigravity plugin stays the stable one, and that stable version (032-447). */
const NATIVE_BETA = "0.2.0-beta.163";
const STABLE_ANTIGRAVITY = "0.1.812";

/**
 * The version a routine build gives the Antigravity plugin (row 032-447): the
 * root version, except on the native 0.2.0-beta.163 root. A version copy in
 * `PLUGIN_DATA` is kept only for a plain version (`keepVersion`, spec 024 D1),
 * so that release keeps the plugin of squeal--v0.1.812, as it keeps the
 * Codex runtime (032-440). Every other root, plain or not, builds as before.
 */
export function antigravityPluginVersion(root: string = rootVersion()): string {
  return root === NATIVE_BETA ? STABLE_ANTIGRAVITY : root;
}

/** Builds the Antigravity plugin in `plugin.pluginDir` at `version`: the shared build, then the skill note. */
export async function buildAntigravityPlugin(
  plugin: PluginBuild = ANTIGRAVITY_PLUGIN,
  version: string = antigravityPluginVersion(),
): Promise<void> {
  await buildPlugin(plugin, version);
  if ((plugin.copies ?? []).some((c) => c.to === ANTIGRAVITY_SKILL)) {
    noteAntigravityCommand(join(plugin.pluginDir, ANTIGRAVITY_SKILL));
  }
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await buildAntigravityPlugin();
}
