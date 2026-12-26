import { existsSync } from "node:fs";
import { join, resolve } from "node:path";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../core/types/common.js";

/** Vitest's own names for a config file, the first found first. */
const CONFIG_FILES = ["vitest.config", "vite.config"].flatMap((name) =>
  [".ts", ".mts", ".cts", ".js", ".mjs", ".cjs"].map((extension) => name + extension),
);

/** What Squeal reads of a config as its file gives it, before Vite resolves it. */
interface Rooted {
  readonly root?: string;
  readonly test?: { readonly root?: string };
}

/**
 * How an instance starts at the root its config sets (row 032-898). Vitest's
 * `root` option wins over the `root` and `test.root` of the config, and it
 * also says where the config file is, so the worktree's config file is named
 * here instead. The plugin then gives the config's own root, from the
 * worktree and not from this process's directory, or the worktree for a
 * config that sets none or one outside of it. A project with a server of its
 * own inherits no plugin from here: its root is its own. With no config file
 * there is no root to keep, and the worktree is the option.
 */
export function ownRoot(paths: WorktreePaths) {
  const file = CONFIG_FILES.map((name) => join(paths.root, name)).find((path) => existsSync(path));
  if (file === undefined) return { at: { root: paths.root }, overrides: {} };
  const plugin = {
    name: "squeal:root",
    enforce: "pre" as const,
    config: {
      order: "pre" as const,
      handler(config: Rooted) {
        const inTest = config.test?.root;
        const own = resolve(paths.root, inTest ?? config.root ?? ".") as AbsolutePath;
        const root = paths.toRelative(own) === null ? paths.root : own;
        return inTest === undefined ? { root } : { root, test: { root } };
      },
    },
  };
  return { at: { config: file }, overrides: { plugins: [plugin] } };
}
