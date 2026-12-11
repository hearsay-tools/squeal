import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { afterEach, describe, expect, it } from "vitest";
import type { SelectPlan } from "../../src/core/ci/select-types.js";
import { bundleOf, type SelectRepo, selectRepo } from "../ci/select-kit.js";
import { git } from "../shared/remote.js";

/*
 * Spec 018 D37 (row 018-91): `ci select` in a cold CI checkout: the CLI in a
 * process of its own, in a repository with no `node_modules`, with HOME and
 * the XDG directories in an empty scratch directory. It plans from git
 * alone and leaves no store, daemon state or SQLite file anywhere.
 */

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

/** tsx's loader by URL, since the CLI runs in a directory with no node_modules. */
const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
const CLI = resolve(import.meta.dirname, "../../src/cli/index.ts");

/** Every file below `dir`, relative to it. */
function walk(dir: string, prefix = ""): string[] {
  if (!existsSync(dir)) return [];
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = `${prefix}${entry.name}`;
    return entry.isDirectory() ? walk(join(dir, entry.name), `${path}/`) : [path];
  });
}

describe("squeal ci select in a cold checkout (018 D37)", () => {
  // A cold tsx start compiles the CLI; under host load it outlasts the 5 s default.
  it("plans with git alone and opens no store", { timeout: 60_000 }, () => {
    const repo = selectRepo({ "src/a.ts": "a\n", "src/a.test.ts": "t\n", "src/b.test.ts": "t\n" });
    repos.push(repo);
    repo.pushMain();
    repo.publish(
      repo.base,
      bundleOf(
        [{ project: "unit", patterns: { include: ["src/**/*.test.ts"] } }],
        [{ path: "src/a.test.ts", reads: ["src/a.ts"] }, { path: "src/b.test.ts" }],
      ),
    );
    git(repo.root, ["checkout", "-q", "-b", "pr"]);
    repo.commit({ "src/a.ts": "a2\n" });
    const home = join(repo.dir, "home");
    mkdirSync(home);
    const env = {
      PATH: process.env.PATH ?? "",
      HOME: home,
      XDG_STATE_HOME: join(home, "state"),
      XDG_CACHE_HOME: join(home, "cache"),
      XDG_CONFIG_HOME: join(home, "config"),
      XDG_RUNTIME_DIR: join(home, "run"),
      // tsx's compile cache, the harness's own; outside the HOME this test watches.
      TMPDIR: join(repo.dir, "tmp"),
    };
    mkdirSync(env.TMPDIR);
    const flags = ["--disable-warning=ExperimentalWarning", "--import", TSX, CLI];
    const run = spawnSync(process.execPath, [...flags, "ci", "select"], {
      cwd: repo.root,
      env,
      encoding: "utf8",
      timeout: 60_000,
    });
    expect(run.status, run.stderr).toBe(0);
    const plan = JSON.parse(run.stdout) as SelectPlan;
    expect(plan.projects[0]?.selected.map((f) => f.path)).toEqual(["src/a.test.ts"]);
    expect(plan.projects[0]?.kept).toEqual(["src/b.test.ts"]);
    expect(existsSync(join(repo.root, "node_modules"))).toBe(false);
    expect(walk(home)).toEqual([]);
    const everything = walk(repo.dir);
    expect(everything.filter((p) => /\.sqlite|squeal\.sock|daemon/.test(p))).toEqual([]);
    expect(
      walk(join(repo.root, ".git")).filter((p) => p.includes("squeal") && !p.startsWith("refs/")),
    ).toEqual([]);
  });
});
