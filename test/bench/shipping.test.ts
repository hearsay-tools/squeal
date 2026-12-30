import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { expect, it } from "vitest";
import { squealBin } from "../helpers/squeal-bin.js";

const { driver, statusCommand } = await import("../../bench/bridge.mjs" as string);
const { timed } = await import("../../bench/lib.mjs" as string);
const plugin = join(import.meta.dirname, "../../plugins/claude-code");
const bin = squealBin();

// A protocol smoke test, not a timed cell. No dependency installation or user state.
it.runIf(bin && process.env.SQUEAL_BIN_KIND !== "typescript")(
  "reads writers from the shipping clone across a hook and a named wait",
  { timeout: 90000 },
  async () => {
    if (!bin) throw Error("missing SQUEAL_BIN");
    const work = mkdtempSync(join(realpathSync("/tmp"), "sq-bridge-"));
    const root = join(work, "repo");
    const env = {
      HOME: join(work, "home"),
      TMPDIR: join(work, "tmp"),
      XDG_RUNTIME_DIR: join(work, "run"),
      GIT_NO_REPLACE_OBJECTS: "1",
      PATH: `${dirname(process.execPath)}:/usr/bin:/bin`,
      SQUEAL_RUNNER_HOST: join(plugin, "dist/cli/squeal.mjs"),
    };
    const opts = { backend: "rust", "squeal-bin": bin, plugin, profile: "default" };
    const bridge = driver(opts, root, env);
    try {
      for (const dir of [root, env.HOME, env.TMPDIR, env.XDG_RUNTIME_DIR])
        mkdirSync(dir, { mode: 0o700 });
      execFileSync("git", ["init", "-q"], { cwd: root, env });
      mkdirSync(join(root, "node_modules"));
      mkdirSync(join(root, "test"));
      mkdirSync(join(root, "src"));
      writeFileSync(join(root, "src/core.ts"), "export const value = 1;\n");
      writeFileSync(join(root, "vitest.config.ts"), "export default { test: {} };\n");
      symlinkSync(
        join(import.meta.dirname, "../../node_modules/vitest"),
        join(root, "node_modules/vitest"),
        "dir",
      );
      // The marker an install leaves: without it Squeal waits for one (032-1172).
      writeFileSync(join(root, "node_modules/.package-lock.json"), "{}");
      writeFileSync(join(root, ".gitignore"), "node_modules\n");
      writeFileSync(join(root, "squeal.config.json"), "{}");
      writeFileSync(
        join(root, "package.json"),
        '{"type":"module","devDependencies":{"vitest":"*"}}',
      );
      writeFileSync(
        join(root, "test/m0.test.ts"),
        'import { expect, test } from "vitest"; import { value } from "../src/core.js"; test("ok", () => expect(value).toBe(1));',
      );
      execFileSync("git", ["add", "-A"], { cwd: root, env });
      execFileSync(
        "git",
        [
          "-c",
          "user.name=test",
          "-c",
          "user.email=test@example.invalid",
          "commit",
          "-qm",
          "fixture",
        ],
        { cwd: root, env },
      );
      const start = await bridge.start(root, () => {});
      expect(start.code, start.stderr).toBe(0);
      expect(existsSync(join(root, ".git/squeal/store.sqlite"))).toBe(true);
      const before = await bridge.stats();
      const run = await bridge.full();
      expect(run.code, run.stderr + run.stdout).toBe(0);
      expect((await bridge.status(root)).status.testFileCounts.current).toBe(1);
      const session = {
        session_id: "bench-smoke",
        source: "startup",
        hook_event_name: "SessionStart",
      };
      const hook = await timed(bin, ["hook", "claude-code", "session-start"], {
        cwd: root,
        env: { ...env, CLAUDE_PROJECT_DIR: root, CLAUDE_PLUGIN_ROOT: plugin },
        input: JSON.stringify({ ...session, cwd: root }),
      });
      expect(hook.stdout, hook.stderr).toContain("SQUEAL");
      writeFileSync(join(root, "src/core.ts"), "export const value = 1; // edit\n");
      const [cmd, ...args] = statusCommand(opts, ["--wait", "15000", "src/core.ts", "--json"]);
      const wait = await timed(cmd, args, { cwd: root, env });
      expect(wait.code, wait.stderr + wait.stdout).toBe(0);
      expect(JSON.parse(wait.stdout).selection).toMatchObject({
        complete: true,
        result: "pass",
        paths: [{ path: "src/core.ts", kind: "source", selects: 1 }],
        testFiles: [{ path: "test/m0.test.ts", state: "current" }],
      });
      const after = await bridge.stats();
      expect(after.server).toBe(before.server);
      for (const name of ["main", "code", "lint"])
        expect(after.writers[name]).toMatchObject({
          writeHoldsOver250ms: expect.any(Number),
          writeMaxHoldUs: expect.any(Number),
          busyAttempts: expect.any(Number),
        });
    } finally {
      const [stop] = await bridge.stop([root]);
      expect(stop.code, stop.stderr).toBe(0);
      rmSync(work, { recursive: true, force: true });
    }
  },
);
