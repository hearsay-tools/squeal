import { execFileSync, spawnSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect, it } from "vitest";

const binary = process.env.SQUEAL_BIN ?? resolve("rust/target/debug/squeal");
const cli = resolve("plugins/claude-code/dist/cli/squeal.mjs");
const script = resolve("install.sh");
const version = "0.2.0-beta.1";

it.skipIf(!existsSync(binary))(
  "keeps a real node:test pass through both confirmed switches",
  { timeout: 90000 },
  () => {
    const home = realpathSync(mkdtempSync("/tmp/sq-"));
    const cwd = join(home, "work tree");
    const env = {
      SQUEAL_RELEASE_SOURCE: join(home, "release"),
      HOME: home,
      XDG_DATA_HOME: join(home, "data"),
      XDG_STATE_HOME: join(home, "state"),
      XDG_CONFIG_HOME: join(home, "config"),
      XDG_CACHE_HOME: join(home, "cache"),
      XDG_RUNTIME_DIR: join(home, "run"),
      TMPDIR: join(home, "tmp"),
      SQUEAL_BIN_DIR: join(home, "bin"),
      SQUEAL_NATIVE_HOME: join(home, "native"),
      GIT_NO_REPLACE_OBJECTS: "1",
      PATH: `${dirname(process.execPath)}:/usr/bin:/bin`,
    };
    for (const dir of [cwd, env.XDG_RUNTIME_DIR, env.TMPDIR, env.SQUEAL_BIN_DIR])
      mkdirSync(dir, { mode: 0o700 });
    const run = (cmd: string, ...args: string[]) =>
      execFileSync(cmd, args, { cwd, env, encoding: "utf8", timeout: 20000 });
    const ts = (...args: string[]) => run(process.execPath, cli, ...args);
    const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
    const native = join(env.SQUEAL_NATIVE_HOME, "current/bin/squeal");
    const count = join(home, "count");
    try {
      const packed = join(home, "squeal");
      copyFileSync(realpathSync(binary), packed);
      if (process.platform === "linux") run("strip", packed);
      const arch = process.arch === "arm64" ? "aarch64" : "x86_64";
      const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
      execFileSync(
        process.execPath,
        [
          "--import",
          "tsx",
          "scripts/package-rust-bundle.ts",
          "--binary",
          packed,
          "--target",
          `${arch}-${os}`,
          "--version",
          version,
          "--out",
          env.SQUEAL_RELEASE_SOURCE,
        ],
        { env },
      );
      run("git", "init", "-q");
      writeFileSync(
        join(cwd, "squeal.config.json"),
        JSON.stringify({ nodeTest: [{ name: "unit", include: ["*.test.mjs"] }] }),
      );
      writeFileSync(
        join(cwd, "a.test.mjs"),
        `import {test} from 'node:test'; import {appendFileSync} from 'node:fs'; test('one',()=>appendFileSync(${JSON.stringify(count)},'x'));`,
      );
      const plugin = join(home, ".claude/plugins");
      mkdirSync(plugin, { recursive: true });
      writeFileSync(
        join(plugin, "installed_plugins.json"),
        JSON.stringify({
          plugins: {
            "squeal@hearsay": [
              { scope: "user", version: "0.1.812", installPath: resolve("plugins/claude-code") },
            ],
          },
        }),
      );
      copyFileSync(resolve("plugins/claude-code/bin/squeal-launcher"), launcher);
      chmodSync(launcher, 0o755);
      const original = readFileSync(launcher);
      ts("start");
      ts("run", "tests", "a.test.mjs", "--wait", "10000");
      expect(readFileSync(count, "utf8")).toBe("x");
      const args = ["--prerelease", "--version", version];
      const launch = (...args: string[]) =>
        spawnSync("sh", [script, ...args], { cwd, env, encoding: "utf8", timeout: 30000 });
      const decline = launch(...args);
      expect(decline.stderr).toContain(cwd);
      expect(decline.status).toBe(1);
      expect(decline.stderr).toContain("--yes");
      expect(decline.stderr).toMatch(/TS daemon PID \d+/);
      expect(decline.stderr).toMatch(/TS store-process PID \d+/);
      expect(readFileSync(launcher)).toEqual(original);
      expect(JSON.parse(ts("status", "--json")).daemon.state).toBe("alive");
      const install = launch(...args, "--yes");
      expect(install.status, install.stderr).toBe(0);
      const pids = (log: string) => Array.from(log.matchAll(/PID (\d+)/g), (m) => Number(m[1]));
      expect(pids(install.stderr)).toEqual(pids(decline.stderr));
      for (const pid of pids(install.stderr)) expect(() => process.kill(pid, 0)).toThrow();
      const store = join(cwd, ".git/squeal/store.sqlite");
      for (const name of ["store", "code"]) {
        const wal = join(cwd, `.git/squeal/${name}.sqlite-wal`);
        expect(!existsSync(wal) || readFileSync(wal).length === 0).toBe(true);
      }
      const db = new DatabaseSync(store, { readOnly: true });
      try {
        expect(db.prepare("pragma user_version").get()).toMatchObject({ user_version: 1 });
      } finally {
        db.close();
      }
      const offline = spawnSync(launcher, ["status", "a.test.mjs"], { cwd, env, encoding: "utf8" });
      expect(offline.stdout).toContain("Current (1):\n  1 pass: unit: a.test.mjs");
      expect(readFileSync(count, "utf8")).toBe("x");
      run(launcher, "start");
      const refused = launch("--rollback");
      expect(refused.stderr).toMatch(/Rust clone daemon PID \d+/);
      expect(refused.status).toBe(1);
      const rollback = launch("--rollback", "--yes");
      expect(rollback.status, rollback.stderr).toBe(0);
      expect(pids(rollback.stderr)).toEqual(pids(refused.stderr));
      for (const pid of pids(rollback.stderr)) expect(() => process.kill(pid, 0)).toThrow();
      expect(readFileSync(launcher)).toEqual(original);
      run(launcher, "start");
      expect(run(launcher, "status", "--wait", "5000", "a.test.mjs")).toContain(
        "all 1 test file current",
      );
      expect(readFileSync(count, "utf8")).toBe("x");
      ts("stop");
      expect(launch("--uninstall").status).toBe(0);
      expect(readFileSync(launcher)).toEqual(original);
      expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "versions"))).toBe(false);
    } finally {
      if (existsSync(native)) spawnSync(native, ["stop"], { cwd, env, timeout: 10000 });
      spawnSync(process.execPath, [cli, "stop"], { cwd, env, timeout: 10000 });
      rmSync(home, { recursive: true, force: true });
    }
  },
);
