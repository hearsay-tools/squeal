import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect, it } from "vitest";

const binary = process.env.SQUEAL_BIN ?? resolve("rust/target/debug/squeal");
const cli = resolve("plugins/claude-code/dist/cli/squeal.mjs");
const script = resolve("install.sh");

function isolated(home: string) {
  return {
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
}

const fingerprint = (value: unknown) =>
  createHash("sha256").update(JSON.stringify(value)).digest("hex");
const fileNode = (path: string) => ({
  file: readFileSync(path).toString("base64"),
  mode: lstatSync(path).mode & 0o777,
});

it("uses Rust-only history, refusing a missing backup or changed file before restoring any path", () => {
  const home = realpathSync(mkdtempSync("/tmp/sq-history-"));
  try {
    const env = isolated(home);
    for (const dir of [env.TMPDIR, env.SQUEAL_BIN_DIR, env.SQUEAL_NATIVE_HOME, env.XDG_RUNTIME_DIR])
      mkdirSync(dir, { mode: 0o700 });
    const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
    const hook = join(env.SQUEAL_NATIVE_HOME, "hook");
    const current = join(env.SQUEAL_NATIVE_HOME, "current");
    const history = join(env.SQUEAL_NATIVE_HOME, "previous.json");
    const version = "0.2.0-beta.2";
    symlinkSync(`versions/${version}`, current);
    writeFileSync(launcher, "native", { mode: 0o755 });
    writeFileSync(hook, "hook");
    const original = Buffer.from("#!/bin/sh\n# squeal-launcher format 8\nexit 0\n");
    const save = (backup: unknown) =>
      writeFileSync(
        history,
        JSON.stringify({
          schemaVersion: 1,
          version,
          originals: [
            { path: launcher, original: backup, installed: fingerprint(fileNode(launcher)) },
            { path: hook, original: { link: "previous" }, installed: fingerprint(fileNode(hook)) },
          ],
        }),
        { mode: 0o600 },
      );
    const rollback = () =>
      spawnSync("sh", [script, "--rollback", "--yes"], { env, cwd: home, encoding: "utf8" });
    save(null);
    expect(rollback().stderr).toContain("no previous TypeScript");
    save({ file: original.toString("base64"), mode: 0o751 });
    writeFileSync(hook, "mine");
    expect(rollback().stderr).toMatch(/modified since installation/);
    expect(readFileSync(launcher, "utf8")).toBe("native");
    writeFileSync(hook, "hook");
    const result = rollback();
    expect(result.status, result.stderr).toBe(0);
    expect(readFileSync(launcher)).toEqual(original);
    expect(lstatSync(launcher).mode & 0o777).toBe(0o751);
    expect(lstatSync(hook).isSymbolicLink()).toBe(true);
    expect(lstatSync(current, { throwIfNoEntry: false })).toBeUndefined();
    expect(existsSync(history)).toBe(false);
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

function packageRelease(
  env: ReturnType<typeof isolated>,
  run: (cmd: string, ...args: string[]) => string,
) {
  const packed = join(env.TMPDIR, "squeal");
  copyFileSync(realpathSync(binary), packed);
  if (process.platform === "linux") run("strip", packed);
  // Unlike the tag/transport test, this starts a live JS runner. The
  // runner-host protocol requires the binary's embedded release version.
  const version = run(packed, "--version").trim();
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
  return version;
}

for (const entry of ["dist/cli/index.js", "bin/squeal"]) {
  it.skipIf(!existsSync(binary)).each(["update", "install.sh"])(
    `%s stops both live Node writers launched via ${entry}`,
    { timeout: 60000 },
    (tool) => {
      const home = realpathSync(mkdtempSync("/tmp/sq-entry-"));
      const cwd = join(home, "work tree");
      const env = isolated(home);
      const run = (cmd: string, ...args: string[]) =>
        execFileSync(cmd, args, { cwd, env, encoding: "utf8", timeout: 30000 });
      const alias = join(home, "squeal", entry);
      try {
        for (const dir of [cwd, env.XDG_RUNTIME_DIR, env.TMPDIR, env.SQUEAL_BIN_DIR])
          mkdirSync(dir, { mode: 0o700 });
        mkdirSync(dirname(alias), { recursive: true });
        // In a source-only checkout use the shipped CLI under the same argv shape.
        symlinkSync(entry.startsWith("dist/") && existsSync(entry) ? resolve(entry) : cli, alias);
        const version = packageRelease(env, run);
        run("git", "init", "-q");
        writeFileSync(
          join(cwd, "squeal.config.json"),
          JSON.stringify({
            nodeTest: [{ name: "unit", include: ["*.test.mjs"] }],
          }),
        );
        writeFileSync(
          join(cwd, "a.test.mjs"),
          "import {test} from 'node:test'; test('one',()=>{});",
        );
        run(process.execPath, alias, "start");
        // The initial complexity pass starts the code writer without a test run.
        const ready = () =>
          readdirSync(env.XDG_RUNTIME_DIR).some((f) => f.startsWith("squeal-code-"));
        const until = Date.now() + 5000;
        while (!ready() && Date.now() < until)
          Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50);
        expect(ready()).toBe(true);
        const rows = run("ps", "-ww", "-U", String(process.getuid?.()), "-o", "pid=,args=").split(
          "\n",
        );
        const writers = ["daemon", "store-process"].map((role) => {
          const row = rows.find((line) => line.includes(` ${alias} ${role} ${cwd}`));
          expect(row, role).toBeDefined();
          return Number(row?.trim().split(/\s+/)[0]);
        });
        const check =
          tool === "update" ? run(binary, "update", "--check", "--version", version) : undefined;
        const args = ["--yes", "--version", version];
        const opts = { cwd, env, encoding: "utf8", timeout: 30000 } as const;
        const result =
          tool === "update"
            ? spawnSync(binary, ["update", ...args], opts)
            : spawnSync("sh", [script, "--native", ...args], opts);
        expect(result.status, result.stderr).toBe(0);
        const log = result.stdout + result.stderr;
        for (const report of check ? [log, check] : [log]) {
          expect(report).toContain(`TS daemon PID ${writers[0]}`);
          expect(report).toMatch(new RegExp(`TS store[- ]process PID ${writers[1]}`));
        }
        for (const pid of writers) expect(() => process.kill(pid, 0)).toThrow();
      } finally {
        spawnSync(process.execPath, [cli, "stop"], { cwd, env, timeout: 10000 });
        rmSync(home, { recursive: true, force: true });
      }
    },
  );
}

it.skipIf(!existsSync(binary))(
  "keeps a real node:test pass through both confirmed switches",
  { timeout: 90000 },
  () => {
    const home = realpathSync(mkdtempSync("/tmp/sq-"));
    const cwd = join(home, "work tree");
    const sibling = join(home, "linked checkout");
    const env = isolated(home);
    for (const dir of [cwd, env.XDG_RUNTIME_DIR, env.TMPDIR, env.SQUEAL_BIN_DIR])
      mkdirSync(dir, { mode: 0o700 });
    const run = (cmd: string, ...args: string[]) =>
      execFileSync(cmd, args, { cwd, env, encoding: "utf8", timeout: 20000 });
    const ts = (...args: string[]) => run(process.execPath, cli, ...args);
    const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
    const native = join(env.SQUEAL_NATIVE_HOME, "current/bin/squeal");
    const count = join(home, "count");
    try {
      const version = packageRelease(env, run);
      run("git", "init", "-q");
      writeFileSync(
        join(cwd, "squeal.config.json"),
        JSON.stringify({ nodeTest: [{ name: "unit", include: ["*.test.mjs"] }] }),
      );
      writeFileSync(
        join(cwd, "a.test.mjs"),
        `import {test} from 'node:test'; import {appendFileSync} from 'node:fs'; test('one',()=>appendFileSync(${JSON.stringify(count)},'x'));`,
      );
      run("git", "add", "a.test.mjs", "squeal.config.json");
      run(
        "git",
        "-c",
        "user.name=test",
        "-c",
        "user.email=test@example.org",
        "commit",
        "-qm",
        "fixture",
      );
      run("git", "worktree", "add", "-q", "--detach", sibling);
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
      // A symlink resolves back to node in /proc/<pid>/exe. Copy the executable
      // so a real writer has a versioned basename throughout discovery and stop.
      const versionedNode = join(home, `node${process.versions.node.split(".")[0]}`);
      copyFileSync(process.execPath, versionedNode);
      execFileSync(versionedNode, [cli, "start"], { cwd: sibling, env, timeout: 20000 });
      // Wait for the lazily spawned TS code store-process to serve its socket and record its PID.
      const codeReady = () =>
        readdirSync(env.XDG_RUNTIME_DIR).some((f) => f.startsWith("squeal-code-"));
      const until = Date.now() + 5000;
      while (!codeReady() && Date.now() < until) {
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50);
      }
      expect(codeReady()).toBe(true);
      const storeRow = run("ps", "-ww", "-U", String(process.getuid?.()), "-o", "pid=,args=")
        .split("\n")
        .find((line) => line.includes(` ${cli} store-process ${join(cwd, ".git")}`));
      expect(storeRow).toBeDefined();
      const storePid = Number(storeRow?.trim().split(/\s+/)[0]);
      const args = ["--native", "--version", version];
      const launch = (...args: string[]) =>
        spawnSync("sh", [script, ...args], { cwd, env, encoding: "utf8", timeout: 30000 });
      const decline = launch(...args);
      expect(decline.stderr).toContain(cwd);
      expect(decline.status).toBe(1);
      expect(decline.stderr).toContain("--yes");
      expect(decline.stderr).toContain(sibling);
      expect(decline.stderr.match(/TS daemon PID \d+/g)).toHaveLength(2);
      expect(decline.stderr).toContain(`TS store-process PID ${storePid}`);
      expect(readFileSync(launcher)).toEqual(original);
      expect(JSON.parse(ts("status", "--json")).daemon.state).toBe("alive");
      const install = launch(...args, "--yes");
      expect(install.status, install.stderr).toBe(0);
      const history = join(env.SQUEAL_NATIVE_HOME, "previous.json");
      expect(lstatSync(history).mode & 0o777).toBe(0o600);
      expect(JSON.parse(readFileSync(history, "utf8"))).toMatchObject({
        schemaVersion: 1,
        version,
        originals: expect.arrayContaining([
          {
            path: launcher,
            original: { file: original.toString("base64"), mode: 0o755 },
            installed: fingerprint(fileNode(launcher)),
          },
        ]),
      });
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
      expect(run(launcher, "status", "--wait", "10000", "a.test.mjs")).toContain(
        "all 1 test file current",
      );
      expect(readFileSync(count, "utf8")).toBe("x");
      const refused = launch("--rollback");
      expect(refused.stderr).toMatch(/Rust clone daemon PID \d+/);
      expect(refused.status).toBe(1);
      for (const pid of pids(refused.stderr)) expect(() => process.kill(pid, 0)).not.toThrow();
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
      expect(existsSync(history)).toBe(false);
      // A second switch exercises the real Rust decoder on the shell's state.
      const again = launch(...args, "--yes");
      expect(again.status, again.stderr).toBe(0);
      run(launcher, "update", "--rollback", "--yes");
      expect(readFileSync(launcher)).toEqual(original);
      expect(existsSync(history)).toBe(false);
      expect(launch("--uninstall").status).toBe(0);
      expect(readFileSync(launcher)).toEqual(original);
      expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "versions"))).toBe(false);
    } finally {
      if (existsSync(sibling))
        spawnSync(process.execPath, [cli, "stop"], { cwd: sibling, env, timeout: 10000 });
      if (existsSync(native)) spawnSync(native, ["stop"], { cwd, env, timeout: 10000 });
      spawnSync(process.execPath, [cli, "stop"], { cwd, env, timeout: 10000 });
      rmSync(home, { recursive: true, force: true });
    }
  },
);
