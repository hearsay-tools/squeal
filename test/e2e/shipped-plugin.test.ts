import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { requestDaemon } from "../../src/core/daemon/client.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import type { StatusResult } from "../../src/core/types/status.js";
import { REPO_ROOT } from "../../src/harness/build.js";
import { publishRuntime } from "../../src/harness/codex/adapter/publish.js";
import { type BundleRun, runNode } from "../harness/bundle-helpers.js";
import { hookText } from "../harness/helpers.js";
import { runMissingConfig } from "../helpers/baseline.js";
import { antigravityEnvironment } from "./antigravity-plugin.js";
import { ROLLDOWN_VERSION, VITE_8_3, VITE_VERSION } from "./install.js";
import { ALL_PLUGINS, codexEnvironment, copyPlugin, type HookName } from "./plugins.js";

/*
 * Review wave 3, S5: the plugin exactly as a marketplace install copies it.
 * The tracked files of `plugins/claude-code`, from the worktree (002-24),
 * into a directory with no `node_modules` above it, a fixture project with its own `npm install` of
 * Vitest, no `SQUEAL_CLI` anywhere. The session-start bundle spawns the
 * shipped CLI as the daemon, which loads the project's Vitest; an edit then
 * reaches PostToolBatch as `PASS -> FAIL`. The worktree's tracked bundles
 * are what this tests. This proof does not rebuild committed artifacts.
 * Spec 002: the same for `plugins/codex`, on PostToolUse, each hook run as
 * Codex runs it (`plugins.ts`). Spec 024: the same for `plugins/antigravity`,
 * on PreInvocation, each hook run as Antigravity runs it, from the plugin root
 * (`antigravity-plugin.ts`); its `hooks.json` sits at the plugin root (D1).
 */

const VITEST_VERSION = (
  JSON.parse(readFileSync(join(REPO_ROOT, "node_modules/vitest/package.json"), "utf8")) as {
    version: string;
  }
).version;
const ROOT_VERSION = (
  JSON.parse(readFileSync(join(REPO_ROOT, "package.json"), "utf8")) as { version: string }
).version;

/** The committed Codex runtime's own version: the stable one on a native prerelease (032-440). */
const CODEX_RUNTIME_VERSION = (
  JSON.parse(readFileSync(join(REPO_ROOT, "plugins/codex-runtime/runtime.json"), "utf8")) as {
    version: string;
  }
).version;

const MATH = (op: string, mark: number) =>
  `// edit ${mark}\nexport const add = (a: number, b: number) => a ${op} b;\n`;
const MATH_TEST = `import { describe, expect, it } from "vitest";
import { add } from "../src/math.js";

describe("math", () => {
  it("adds", () => {
    expect(add(1, 2)).toBe(3);
  });
  it("adds zero", () => {
    expect(add(2, 0)).toBe(2);
  });
});
`;

const git = (cwd: string, args: string[]) =>
  execFileSync("git", args, { cwd, stdio: "pipe", encoding: "utf8" });

function hasNodeModulesAbove(dir: string): boolean {
  for (let at = dir; ; at = dirname(at)) {
    if (existsSync(join(at, "node_modules"))) return true;
    if (dirname(at) === at) return false;
  }
}

async function until<T>(what: string, ms: number, probe: () => Promise<T | null>): Promise<T> {
  const deadline = Date.now() + ms;
  for (;;) {
    const value = await probe().catch(() => null);
    if (value !== null) return value;
    if (Date.now() > deadline) throw new Error(`timed out waiting for ${what}`);
    await sleep(100);
  }
}

/** Where the plugin's harness reads its hooks: Antigravity at the plugin root (spec 024 D1). */
const hooksJson = (name: string) => (name === "antigravity" ? "hooks.json" : "hooks/hooks.json");

const SHIPPED = ALL_PLUGINS.flatMap((kind) =>
  (kind.name === "codex" ? ["seed", "current"] : ["bundled"]).map((runtime) => ({
    name: `${kind.name}/${runtime}`,
    kind,
    runtime,
  })),
);

describe.each(SHIPPED)(
  "the $name plugin as a marketplace install ships it",
  ({ kind, runtime }) => {
    let base: string;
    let plugin: string;
    let project: string;
    let env: Record<string, string>;

    const cliIn = (cwd: string, args: string[]): Promise<BundleRun> =>
      runNode(
        [
          "--disable-warning=ExperimentalWarning",
          runtime === "current"
            ? join(env.PLUGIN_DATA ?? "", "versions", CODEX_RUNTIME_VERSION, "dist/cli/squeal.mjs")
            : join(plugin, ...(kind.name === "codex" ? ["seed"] : []), "dist/cli/squeal.mjs"),
          ...args,
        ],
        "",
        env,
        cwd,
      );

    const hook = (name: HookName): Promise<BundleRun> => kind.run(plugin, name, project, {}, env);

    async function status(): Promise<StatusResult> {
      const run = await cliIn(project, ["status", "--json"]);
      return JSON.parse(run.stdout) as StatusResult;
    }

    beforeAll(() => {
      // The retained Codex seed (0.1.368, `seed/runtime.json`) runs on the Vite it supports;
      // every current runtime on the repository's own (review 025-wave6 B2).
      const vite =
        runtime === "seed" ? VITE_8_3 : { vite: VITE_VERSION, rolldown: ROLLDOWN_VERSION };
      // Under /tmp: the OS temp dir can sit inside a checkout that has node_modules.
      base = realpathSync(mkdtempSync("/tmp/squeal-ship-"));
      plugin = join(base, "plugin");
      project = join(base, "project");
      copyPlugin(kind.name, plugin);

      mkdirSync(join(project, "src"), { recursive: true });
      mkdirSync(join(project, "test"));
      writeFileSync(
        join(project, "package.json"),
        `${JSON.stringify({ name: "fixture", private: true, type: "module" })}\n`,
      );
      writeFileSync(join(project, "src/math.ts"), MATH("+", 0));
      writeFileSync(join(project, "test/math.test.ts"), MATH_TEST);
      writeFileSync(join(project, "vitest.config.ts"), "export default { test: {} };\n");
      // The test waits for the start to run both checks (row 011-159: not the shipped default).
      writeFileSync(join(project, "squeal.config.json"), runMissingConfig());
      writeFileSync(join(project, ".gitignore"), "node_modules/\n");
      execFileSync(
        "npm",
        [
          "install",
          "--prefer-offline",
          "--no-audit",
          "--no-fund",
          "--loglevel=error",
          // npm 10.9.9's arborist crashes on vitest 5's peer set: Vite named, peers unresolved (install.ts).
          "--legacy-peer-deps",
          `vitest@${VITEST_VERSION}`,
          `vite@${vite.vite}`,
          // A stale cached binding packument would leave Vite without its native binding (install.ts).
          `rolldown@${vite.rolldown}`,
        ],
        { cwd: project, stdio: "pipe" },
      );
      git(project, ["init", "-q", "-b", "main"]);
      git(project, ["add", "-A"]);
      git(project, ["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "fixture"]);

      const runtimeDir = mkdtempSync("/tmp/sq-");
      env = {
        XDG_RUNTIME_DIR: runtimeDir,
        ...(kind.name === "codex" ? codexEnvironment(plugin) : {}),
        ...(kind.name === "antigravity" ? antigravityEnvironment(plugin) : {}),
      };
      if (runtime === "current") {
        const source = join(base, "current-runtime");
        copyPlugin("codex-runtime", source);
        publishRuntime({ data: env.PLUGIN_DATA ?? "", sourceRoot: source, select: true });
      }
    }, 120_000);

    afterAll(async () => {
      if (project !== undefined && existsSync(project)) await cliIn(project, ["stop"]);
      if (base !== undefined) rmSync(base, { recursive: true, force: true });
      if (env?.XDG_RUNTIME_DIR !== undefined)
        rmSync(env.XDG_RUNTIME_DIR, { recursive: true, force: true });
    });

    it("has no node_modules above the plugin copy", () => {
      expect(hasNodeModulesAbove(plugin)).toBe(false);
      expect(existsSync(join(plugin, hooksJson(kind.name)))).toBe(true);
    });

    it("runs bin/squeal --version", (ctx) => {
      if (!kind.bin)
        ctx.skip(
          "Codex and Antigravity expose a retained CLI after SessionStart (spec 002 D7, 024 D1)",
        );
      const bin = execFileSync(join(plugin, "bin/squeal"), ["--version"], {
        cwd: project,
        encoding: "utf8",
        env: { PATH: process.env.PATH ?? "", HOME: process.env.HOME ?? "", ...env },
      });
      expect(bin).toBe(`${ROOT_VERSION}\n`);
    });

    it("runs the bundled CLI's status without loading Vitest", async () => {
      const before = await cliIn(project, ["status"]);
      expect(before.stderr).not.toMatch(/ERR_MODULE_NOT_FOUND|\n\s+at /);
      expect(before.stdout).not.toBe("");
    });

    it(`starts the shipped daemon from SessionStart and delivers PASS -> FAIL on ${kind.boundary}`, async () => {
      const start = await hook("session-start");
      expect(start).toMatchObject({ stderr: "", code: 0 });

      const socket = socketPathFor(worktreeIdFor(project), env);
      await until("the daemon socket", 30_000, async () => {
        const ping = await requestDaemon(socket, { type: "ping" }, 500);
        return ping.ok && ping.type === "ping" && ping.phase === "ready" ? ping : null;
      });
      const baseline = await until("a passing baseline", 60_000, async () => {
        const s = await status();
        return s.available && s.counts.current >= 2 && s.counts.pending === 0 ? s : null;
      });
      expect(baseline.available && baseline.knownFailures).toEqual([]);

      const registered = await hook("post-tool-batch");
      expect(registered.code).toBe(0);
      expect(registered.stdout).toContain("registered at revision");

      writeFileSync(join(project, "src/math.ts"), MATH("-", 1));
      await until("the failure", 60_000, async () => {
        const s = await status();
        return s.available && s.knownFailures.some((f) => f.validity === "current") ? s : null;
      });

      const batch = await hook("post-tool-batch");
      expect(batch).toMatchObject({ stderr: "", code: 0 });
      const context = hookText(batch);
      expect(context).toMatch(/^SQUEAL · 1 check changed \(1 test\) at revision \d+\n/);
      expect(context).toContain("FAIL  test/math.test.ts > math > adds");
      expect(context).toContain("PASS -> FAIL");

      const end = await hook("session-end");
      expect(end).toMatchObject({ stdout: "", stderr: "", code: 0 });
    }, 180_000);
  },
);
