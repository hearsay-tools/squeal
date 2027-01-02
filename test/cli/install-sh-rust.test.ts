import { type ChildProcess, execFile, execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import {
  chmodSync,
  copyFileSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  realpathSync,
  renameSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { type AddressInfo, createConnection, createServer as createSocketServer } from "node:net";
import { dirname, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { gunzipSync, gzipSync } from "node:zlib";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { drainWriters, lateStore, loseDaemon } from "./install-ts-writers.js";

const native = process.env.SQUEAL_BIN ?? resolve("rust/target/debug/squeal");
const version = "0.2.0-beta.104";
const futureVersion = "0.2.0-beta.999";
const tag = `squeal--v${version}`;
const script = resolve("install.sh");
const stem = `squeal-${process.platform}-${process.arch}`;
const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
const digest = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
const contents = (path: string) => readFileSync(path, "utf8");
const doc = (path: string) => JSON.parse(contents(path));
/** A large file by its digest: a diff of its text takes all memory. */
const brief = (path: string) => {
  const bytes = readFileSync(path);
  return bytes.length > 1e6 ? `${bytes.length} bytes, ${digest(bytes)}` : bytes.toString();
};
const beta = ["--prerelease", "--version", version, "--yes"];

// CI on Linux kills an installer at each of its steps. Elsewhere a test takes the
// first step, the last one and every fourth between them, or every nth with
// INSTALLER_KILL_STEPS=n, from an offset that differs between the tests: all of
// them take many minutes (032-1298).
const stride = Number(process.env.INSTALLER_KILL_STEPS) || (process.env.CI ? 1 : 4);
const everyStep = stride === 1;
class KillSteps {
  /** The step of the next try; -1 after the last try. */
  at = 0;
  /** The tries before this one. With all steps this is `at`. */
  turn = 0;
  /** The first step that no try reached: how many there are. */
  end = Number.POSITIVE_INFINITY;
  private last = -1;
  private kills = 0;
  constructor(
    private readonly offset: number,
    private readonly name = "",
  ) {}
  next(killed: boolean) {
    this.turn++;
    if (killed) {
      this.kills++;
      this.last = this.at;
      if (this.end < Number.POSITIVE_INFINITY) this.at = -1;
      else if (everyStep) this.at++;
      else this.at = this.at === 0 ? this.offset : this.at + stride;
    } else {
      this.end = this.at;
      // Back to the last step, which nothing tells before.
      this.at = this.end - 1 > this.last ? this.end - 1 : -1;
    }
    if (this.at >= 0) return;
    const rest = "the others are left out here; INSTALLER_KILL_STEPS=1 takes them";
    console.log(
      `Killed${this.name} at ${this.kills} of ${this.end} steps${this.kills < this.end ? `: ${rest}` : ""}.`,
    );
  }
}

it("pins the same closed schema-1 inventory as squeal update", () => {
  const inventory = contents("rust/crates/squeal-cli/src/update/inventory.txt");
  expect(inventory.trimEnd().split("\n")).toHaveLength(47);
  expect(contents(script).match(/const EXPECTED_FILES = `([^`]+)`/)?.[1]).toBe(inventory);
});

// Keep the ustar headers valid, including the size of bundle.json, by padding
// its new, shorter JSON with whitespace. The outer descriptor is refreshed too.
function omitDelivery(tar: Buffer) {
  const name = "shims/pi/delivery.mjs";
  for (let at = 0; tar[at]; ) {
    const path = tar.toString("ascii", at, tar.indexOf(0, at));
    const size = Number.parseInt(tar.toString("ascii", at + 124, at + 135), 8);
    const start = at + 512;
    const next = start + Math.ceil(size / 512) * 512;
    if (path === "bundle.json") {
      const metadata = JSON.parse(tar.toString("utf8", start, start + size));
      metadata.files = metadata.files.filter((file: { path: string }) => file.path !== name);
      tar.write(JSON.stringify(metadata).padEnd(size), start);
    }
    if (path === name) return Buffer.concat([tar.subarray(0, at), tar.subarray(next)]);
    at = next;
  }
  throw Error(`Missing fixture: ${name}`);
}

function fixture(stamp?: string) {
  const home = realpathSync(mkdtempSync("/tmp/sq-beta-"));
  const installer = stamp ? join(home, "install.sh") : script;
  if (stamp)
    writeFileSync(
      installer,
      contents(script).replace(/^SQUEAL_VERSION=.*$/m, `SQUEAL_VERSION=${stamp}`),
    );
  const tools = join(home, "tools");
  const env = {
    HOME: home,
    XDG_DATA_HOME: join(home, "data"),
    XDG_STATE_HOME: join(home, "state"),
    XDG_CONFIG_HOME: join(home, "config"),
    XDG_CACHE_HOME: join(home, "cache"),
    XDG_RUNTIME_DIR: join(home, "run"),
    TMPDIR: join(home, "tmp"),
    SQUEAL_BIN_DIR: join(home, "bin"),
    SQUEAL_NATIVE_HOME: join(home, "native 'beta"),
    GIT_NO_REPLACE_OBJECTS: "1",
    PATH: `${tools}:/usr/bin:/bin`,
  };
  onTestFinished(() => rmSync(home, { recursive: true, force: true }));
  const assets = join(home, "assets");
  for (const dir of [tools, env.TMPDIR, env.XDG_RUNTIME_DIR]) mkdirSync(dir, { mode: 0o700 });
  symlinkSync(process.execPath, join(tools, "node"));
  const binary = join(home, "squeal");
  const packBinary = (release: string) => {
    execFileSync(
      process.execPath,
      [
        "--import",
        "tsx",
        "scripts/package-rust-bundle.ts",
        "--binary",
        binary,
        "--target",
        target,
        "--version",
        release,
        "--out",
        assets,
      ],
      { env },
    );
  };
  const pack = (reported: string, release = version) => {
    writeFileSync(
      binary,
      `#!/bin/sh
if [ "$1" = --version ]; then echo ${reported}; else echo "$@"; fi
`,
      { mode: 0o755 },
    );
    packBinary(release);
  };
  const run = (...args: string[]) =>
    execFileSync("sh", [installer, ...args], {
      env: { ...env, SQUEAL_RELEASE_SOURCE: assets },
      cwd: home,
      encoding: "utf8",
      stdio: "pipe",
    });
  return { home, env, tools, pack, packBinary, assets, binary, run };
}

it("keeps Rust's launcher backup across a shell upgrade and a later Rust pointer change", {
  timeout: 30000,
}, () => {
  const { env, pack, run } = fixture();
  pack(version);
  mkdirSync(env.SQUEAL_BIN_DIR);
  mkdirSync(env.SQUEAL_NATIVE_HOME);
  const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
  const current = join(env.SQUEAL_NATIVE_HOME, "current");
  const history = join(env.SQUEAL_NATIVE_HOME, "previous.json");
  const original = readFileSync("plugins/codex/bin/squeal-launcher");
  writeFileSync(launcher, "native", { mode: 0o755 });
  symlinkSync("versions/0.2.0-beta.0", current);
  const backup = { file: original.toString("base64"), mode: 0o755 };
  const installed = digest(
    Buffer.from(JSON.stringify({ file: Buffer.from("native").toString("base64"), mode: 0o755 })),
  );
  writeFileSync(
    history,
    JSON.stringify({
      schemaVersion: 1,
      version: "0.2.0-beta.0",
      originals: [{ path: launcher, original: backup, installed }],
    }),
    { mode: 0o600 },
  );
  run(...beta, "--pi");
  expect(doc(history)).toMatchObject({
    version,
    originals: expect.arrayContaining([
      expect.objectContaining({ path: launcher, original: backup }),
    ]),
  });
  // Rust advances current and previous.json, not the shell ownership file.
  rmSync(current);
  symlinkSync(`versions/${futureVersion}`, current);
  writeFileSync(history, JSON.stringify({ ...doc(history), version: futureVersion }));
  run("--rollback", "--yes");
  expect(readFileSync(launcher)).toEqual(original);
  expect(existsSync(history)).toBe(false);
  expect(lstatSync(current, { throwIfNoEntry: false })).toBeUndefined();
});

it("switches harness-local launchers and restores their exact bytes on rollback", {
  timeout: 30000,
}, () => {
  const { home, env, pack, run } = fixture();
  pack(version);
  const plugin = join(home, ".claude/plugins/registered/squeal");
  const launchers = [
    join(env.SQUEAL_BIN_DIR, "squeal"),
    join(home, ".codex/plugins/data/squeal-hearsay/bin/squeal"),
    join(home, ".gemini/config/plugins/squeal/bin/squeal"),
    join(home, ".gemini/antigravity-cli/plugin_data/squeal/bin/squeal"),
    join(home, ".gemini/antigravity-cli/plugin_data/squeal/versions/0.1.812/bin/squeal"),
    join(home, ".codex/plugins/data/squeal-hearsay/versions/0.1.812/bin/squeal-launcher"),
    join(home, ".claude/plugins/cache/hearsay/squeal/0.1.812/bin/squeal"),
    join(plugin, "bin/squeal-launcher"),
  ];
  const original = readFileSync("plugins/codex/bin/squeal-launcher");
  for (const path of launchers) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, original, { mode: 0o755 });
  }
  writeFileSync(
    join(home, ".claude/plugins/installed_plugins.json"),
    JSON.stringify({ plugins: { "squeal@hearsay": [{ installPath: plugin }] } }),
  );
  run("--native", "--codex", "--antigravity", "--claude", "--yes");
  const history = doc(join(env.SQUEAL_NATIVE_HOME, "previous.json"));
  const owned = contents(join(env.XDG_STATE_HOME, "squeal/installed"));
  for (const path of launchers) {
    expect(owned).toContain(path);
    expect(contents(path)).toContain("# squeal-launcher format 11");
    expect(execFileSync(path, ["--version"], { env, encoding: "utf8" }).trim()).toBe(version);
    expect(history.originals).toContainEqual(
      expect.objectContaining({
        path,
        original: { file: original.toString("base64"), mode: 0o755 },
      }),
    );
  }
  run("--rollback", "--yes");
  for (const path of launchers) expect(readFileSync(path)).toEqual(original);
  run("--native", "--antigravity", "--yes");
  run("--uninstall");
  for (const path of launchers) expect(readFileSync(path)).toEqual(original);
});

function codexCache(home: string) {
  const plugin = join(home, ".codex/plugins/cache/hearsay/squeal/1.0.4");
  const hooks = join(plugin, "hooks/hooks.json");
  const dist = join(plugin, "dist");
  mkdirSync(dirname(hooks), { recursive: true });
  mkdirSync(dist);
  copyFileSync("plugins/codex/hooks/hooks.json", hooks);
  return { hooks, dist };
}

// The bytes that Codex users have approved. Its README says what a change costs.
const trusted = (name: string) => contents(join("test/fixtures/codex-trusted", name));
const shellPath = (path: string) => path.replaceAll("'", "'\\''");

function rustForwarder(current: string, event: string) {
  return trusted("forwarder.mjs")
    .replace("<native>", JSON.stringify(dirname(current)).slice(1, -1))
    .replace("<event>", event);
}

// beta.2 wrote the same wrapper declarations into the plugin manifest that a
// cache-free install writes into the user config. Recreate both ownership records
// without requiring release tags in a shallow checkout.
const beta2 = "0.2.0-beta.2";
function beta2Codex({ home, env, pack, run, assets }: ReturnType<typeof fixture>) {
  const config = join(home, ".codex/hooks.json");
  mkdirSync(dirname(config));
  writeFileSync(config, "{}");
  chmodSync(config, 0o644);
  pack(beta2, beta2);
  run("--prerelease", "--version", beta2, "--yes", "--codex");
  rmSync(assets, { recursive: true });
  const { hooks, dist } = codexCache(home);
  const original = { file: readFileSync(hooks).toString("base64"), mode: 0o644 };
  renameSync(config, hooks);
  const value = { file: readFileSync(hooks).toString("base64"), mode: 0o644 };
  const history = join(env.SQUEAL_NATIVE_HOME, "previous.json");
  const state = doc(history);
  const entry = state.originals.find((r: { path: string }) => r.path === config);
  Object.assign(entry, { path: hooks, original });
  writeFileSync(history, JSON.stringify(state));
  const owned = join(env.XDG_STATE_HOME, "squeal/installed");
  const record = `native ${JSON.stringify({ path: hooks, original, value })}`;
  const lines = contents(owned)
    .split("\n")
    .map((line) => (line.includes(config) ? record : line));
  writeFileSync(owned, lines.join("\n"));
  return { hooks, dist };
}

for (const way of ["install.sh", "squeal update"]) {
  const update = (files: ReturnType<typeof fixture>) => {
    const { home, env, assets, pack, run } = files;
    rmSync(assets, { recursive: true });
    pack("0.2.0-beta.2", "0.2.0-beta.2");
    const args = ["--prerelease", "--version", "0.2.0-beta.2", "--yes"];
    if (way === "install.sh") run(...args, "--codex");
    else
      execFileSync(native, ["update", ...args], {
        env: { ...env, SQUEAL_RELEASE_SOURCE: assets },
        cwd: home,
        stdio: "pipe",
      });
    expect(readlinkSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe("versions/0.2.0-beta.2");
  };
  const both = it.skipIf(way === "squeal update" && !existsSync(native));

  both(`keeps every byte of the Codex plugin across ${way}`, { timeout: 30000 }, () => {
    const files = fixture();
    const { home, env, pack, run } = files;
    const plugin = join(home, ".codex/plugins/cache/hearsay/squeal/1.0.4");
    cpSync("plugins/codex", plugin, { recursive: true });
    // Without a seed its adapter has no runtime to hand over to.
    rmSync(join(plugin, "seed"), { recursive: true });
    const folder = () =>
      Object.fromEntries(
        readdirSync(plugin, { recursive: true, withFileTypes: true })
          .filter((file) => file.isFile())
          .map((file) => join(file.parentPath, file.name))
          .map((path) => [relative(plugin, path), contents(path)]),
      );
    const approved = folder();
    const current = join(env.SQUEAL_NATIVE_HOME, "current");
    const events = readdirSync("plugins/codex/dist");
    expect(events).toHaveLength(10);
    for (const file of events)
      approved[`dist/${file}`] = rustForwarder(current, file.replace(/\.mjs$/, ""));
    approved["bin/squeal-launcher"] = trusted("squeal-launcher").replace("<native>", () =>
      shellPath(env.SQUEAL_NATIVE_HOME),
    );
    pack("0.2.0-beta.1", "0.2.0-beta.1");
    run("--prerelease", "--version", "0.2.0-beta.1", "--yes", "--codex");
    expect(folder()).toEqual(approved);
    update(files);
    expect(folder()).toEqual(approved);
  });

  both(`keeps every byte of Codex's own hooks.json across ${way}`, { timeout: 30000 }, () => {
    const files = fixture();
    const { home, env, pack, run } = files;
    const hooks = join(home, ".codex/hooks.json");
    const path = JSON.stringify(shellPath(env.SQUEAL_NATIVE_HOME)).slice(1, -1);
    const approved = trusted("hooks.json").replaceAll("<native>", () => path);
    pack("0.2.0-beta.1", "0.2.0-beta.1");
    run("--prerelease", "--version", "0.2.0-beta.1", "--yes", "--codex");
    expect(contents(hooks)).toBe(approved);
    update(files);
    expect(contents(hooks)).toBe(approved);
  });
}

// 032-987: any commit in the marketplace makes Codex install its plugin again.
for (const way of ["install.sh", "squeal update"]) {
  describe.skipIf(!existsSync(native))(`a Codex plugin that Codex changed, ${way}`, () => {
    function installed() {
      const files = fixture();
      const { home, env, assets, pack, run } = files;
      const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
      mkdirSync(env.SQUEAL_BIN_DIR);
      copyFileSync("plugins/codex/bin/squeal-launcher", launcher);
      const plugin = join(home, ".codex/plugins/cache/hearsay/squeal/1.0.4");
      // Without a seed its adapter has no runtime to hand over to: the files go into the plugin.
      const copy = () => {
        cpSync("plugins/codex", plugin, { recursive: true });
        rmSync(join(plugin, "seed"), { recursive: true });
      };
      copy();
      pack("0.2.0-beta.1", "0.2.0-beta.1");
      run("--prerelease", "--version", "0.2.0-beta.1", "--yes", "--codex");
      const start = join(plugin, "dist/session-start.mjs");
      const forwarder = contents(start);
      rmSync(assets, { recursive: true });
      pack("0.2.0-beta.2", "0.2.0-beta.2");
      const rust = (...args: string[]) =>
        execFileSync(native, ["update", ...args, "--yes"], {
          env: { ...env, SQUEAL_RELEASE_SOURCE: assets },
          cwd: home,
          stdio: "pipe",
        });
      const args = ["--prerelease", "--version", "0.2.0-beta.2"];
      const update = () =>
        way === "install.sh" ? run(...args, "--yes", "--codex") : rust(...args);
      const rollback = () =>
        way === "install.sh" ? run("--rollback", "--yes") : rust("--rollback");
      const refresh = () => {
        rmSync(plugin, { recursive: true });
        copy();
        // Codex's umask need not be the one of the first installation.
        chmodSync(start, 0o600);
      };
      const active = () => readlinkSync(join(env.SQUEAL_NATIVE_HOME, "current"));
      return { plugin, start, forwarder, launcher, update, rollback, refresh, active, env };
    }

    it("updates and rolls back after a refresh", { timeout: 30000 }, () => {
      const { start, forwarder, launcher, update, rollback, refresh, active } = installed();
      refresh();
      update();
      expect(active()).toBe("versions/0.2.0-beta.2");
      expect(contents(start)).toBe(forwarder);
      refresh();
      rollback();
      expect(contents(start)).toBe(contents("plugins/codex/dist/session-start.mjs"));
      expect(contents(launcher)).toBe(contents("plugins/codex/bin/squeal-launcher"));
    });

    it("updates and rolls back without the plugin", { timeout: 30000 }, () => {
      const { plugin, launcher, update, rollback, active, env } = installed();
      rmSync(dirname(plugin), { recursive: true });
      update();
      expect(active()).toBe("versions/0.2.0-beta.2");
      expect(contents(join(env.XDG_STATE_HOME, "squeal/installed"))).not.toContain(plugin);
      rollback();
      expect(existsSync(plugin)).toBe(false);
      expect(contents(launcher)).toBe(contents("plugins/codex/bin/squeal-launcher"));
    });

    it("refuses a file the user edited or deleted", { timeout: 30000 }, () => {
      const { start, update, rollback, refresh, active } = installed();
      refresh();
      const edited = `${contents(start)}// mine\n`;
      writeFileSync(start, edited);
      for (const act of [update, rollback]) {
        expect(act).toThrow(/(?:modified|changed) since install.*/);
        expect(contents(start)).toBe(edited);
      }
      rmSync(start);
      for (const act of [update, rollback])
        expect(act).toThrow(/(?:modified|changed) since install.*/);
      expect(existsSync(start)).toBe(false);
      expect(active()).toBe("versions/0.2.0-beta.1");
    });
  });
}

// 032-987: Codex hashes its plugin folder and renews it from the marketplace.
// Its adapter loads the runtime from Codex's data folder, by its own design
// (spec 002 D9), so the native program is put there and the plugin stays as
// it was shipped. These tests run the real adapter as Codex does.
for (const way of ["install.sh", "squeal update"]) {
  describe.skipIf(!existsSync(native))(`Codex's own plugin files, ${way}`, () => {
    const released = "0.1.812";
    function world() {
      const files = fixture();
      const { home, env, assets, binary, packBinary, run } = files;
      const plugins = join(home, ".codex/plugins");
      const plugin = join(plugins, "cache/hearsay/squeal/1.0.4");
      const data = join(plugins, "data/squeal-hearsay");
      const runtime = (name: string) => join(data, "versions", name, "dist/runtime.mjs");
      const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
      const repo = join(home, "repo");
      mkdirSync(join(repo, ".git"), { recursive: true });
      writeFileSync(join(repo, "squeal.config.json"), "{}");
      mkdirSync(env.SQUEAL_BIN_DIR);
      copyFileSync("plugins/codex/bin/squeal-launcher", launcher);
      const refresh = () => {
        rmSync(plugin, { recursive: true, force: true });
        cpSync("plugins/codex", plugin, { recursive: true });
      };
      refresh();
      // A stable release's tree, as its installer publishes it, except that
      // its runtime only says that it ran.
      const stable = (name: string) => `export async function runRuntimeHook(event) {
  process.stdout.write("stable ${name} " + event + "\\n");
}
`;
      const publish = (name: string, current = true, text = stable(name)) => {
        const tree = join(data, "versions", name);
        rmSync(tree, { recursive: true, force: true });
        cpSync("plugins/codex/seed", tree, { recursive: true });
        writeFileSync(runtime(name), text);
        for (const file of ["runtime.json", ".codex-plugin/plugin.json"]) {
          const value = { ...doc(join(tree, file)), version: name };
          if (value.files) value.files["dist/runtime.mjs"].sha256 = digest(Buffer.from(text));
          writeFileSync(join(tree, file), `${JSON.stringify(value, null, 2)}\n`);
        }
        if (!current) return;
        mkdirSync(join(data, "runtime"), { recursive: true });
        writeFileSync(
          join(data, "runtime/current.json"),
          JSON.stringify({ schema: 1, version: name }),
        );
      };
      // Only what the installers read of an old tree.
      const bulk = (name: string, text: string) => {
        mkdirSync(dirname(runtime(name)), { recursive: true });
        writeFileSync(runtime(name), text);
        const files = { "dist/runtime.mjs": { sha256: digest(Buffer.from(text)), mode: 0o644 } };
        writeFileSync(
          join(data, "versions", name, "runtime.json"),
          JSON.stringify({ schema: 1, version: name, nodeFloor: "22.19.0", files }),
        );
      };
      // The hook's event, its input and the plugin folder it was told.
      const pack = (release: string) => {
        const kept = join(home, "packed", release);
        rmSync(assets, { recursive: true, force: true });
        if (existsSync(kept)) return cpSync(kept, assets, { recursive: true });
        writeFileSync(
          binary,
          `#!/bin/sh
case "$1:$3" in
--version:*) echo ${release} ;;
hook:stop-slow) echo > "$PLUGIN_DATA/held"; while [ -e "$PLUGIN_DATA/held" ]; do sleep 0.05; done ;;
*) echo "${release} $* $PLUGIN_ROOT $(cat)" ;;
esac
`,
          { mode: 0o755 },
        );
        packBinary(release);
        cpSync(assets, kept, { recursive: true });
      };
      const args = (release: string) => ["--prerelease", "--version", release, "--yes"];
      const rust = (...list: string[]) =>
        execFileSync(native, ["update", ...list], {
          env: { ...env, SQUEAL_RELEASE_SOURCE: assets },
          cwd: home,
          encoding: "utf8",
          stdio: "pipe",
        });
      const update = (n: number, by = way) => {
        const release = `0.2.0-beta.${n}`;
        pack(release);
        const out = by === "install.sh" ? run(...args(release), "--codex") : rust(...args(release));
        expect(readlinkSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(`versions/${release}`);
        return out;
      };
      const rollback = () =>
        way === "install.sh" ? run("--rollback", "--yes") : rust("--rollback", "--yes");
      const hookEnv = { ...env, PLUGIN_ROOT: plugin, PLUGIN_DATA: data };
      const input = (session: string, cwd = repo) => JSON.stringify({ session_id: session, cwd });
      const hook = (event = "session-start", session = "s1", cwd = repo) =>
        execFileSync(process.execPath, [join(plugin, "dist", `${event}.mjs`)], {
          env: hookEnv,
          input: input(session, cwd),
          encoding: "utf8",
        });
      const answer = (n: number, event = "session-start", session = "s1") =>
        `0.2.0-beta.${n} hook codex ${event} ${plugin} ${input(session)}\n`;
      const uninstall = () => run("--uninstall", "--yes");
      // As every beta up to 0.2.0-beta.190: the files go into the plugin itself.
      const earlier = (n: number) => {
        const [seed, away] = [join(plugin, "seed"), join(home, "seed")];
        renameSync(seed, away);
        try {
          update(n, "install.sh");
        } finally {
          renameSync(away, seed);
        }
      };
      // Ends the installer as a kill does, just before its write number `at`.
      const crash = (at: number, act: () => unknown) => {
        const hook = join(home, "crash.cjs");
        writeFileSync(
          hook,
          `const fs = require("node:fs"); let step = -1;
for (const name of ["renameSync", "unlinkSync", "rmSync", "rmdirSync"]) {
  const real = fs[name];
  fs[name] = (...args) => {
    if (step >= 0 && step++ === ${at}) process.kill(process.pid, "SIGKILL");
    if (step < 0 && name === "renameSync" && /\\/(pending\\.json|versions\\/[^/]+)$/.test(args[1])) step = 0;
    return real(...args);
  };
}
`,
        );
        const extra = { NODE_OPTIONS: `--require ${hook}`, SQUEAL_TEST_CRASH_AT: `${at}` };
        Object.assign(env, extra);
        try {
          act();
          return false;
        } catch (error) {
          const { signal, status } = error as { signal: string | null; status: number | null };
          if (signal !== "SIGKILL" && status !== 137) throw error;
          return true;
        } finally {
          for (const key of Object.keys(extra)) Reflect.deleteProperty(env, key);
        }
      };
      const shipped = () => expect(tree(plugin)).toEqual(tree("plugins/codex"));
      return {
        ...files,
        plugin,
        data,
        runtime,
        stable,
        refresh,
        publish,
        bulk,
        update,
        earlier,
        rollback,
        uninstall,
        crash,
        hook,
        hookEnv,
        answer,
        shipped,
      };
    }
    const tree = (dir: string) =>
      Object.fromEntries(
        readdirSync(dir, { recursive: true, withFileTypes: true })
          .filter((file) => file.isFile())
          .map((file) => join(file.parentPath, file.name))
          .map((path) => [relative(dir, path), brief(path)]),
      );
    const approve = /approve/;
    // Everything but the installer's own records and versions.
    const theirs = ({ home, data, plugin, env }: ReturnType<typeof world>) => {
      const all = readdirSync(home, { recursive: true, encoding: "utf8" });
      expect(all.filter((path) => /\.squeal-(?!backups)|pending\.json/.test(path))).toEqual([]);
      return [tree(data), tree(plugin), tree(env.SQUEAL_BIN_DIR)];
    };
    // Folders of the user where a switch writes, with names like its own.
    const drafts = ({ env }: ReturnType<typeof world>) => {
      const mine = ["pending", "squeal-journal-mine", ".squeal-backups"].map((name) =>
        join(env.SQUEAL_NATIVE_HOME, name),
      );
      mine.push(join(env.SQUEAL_BIN_DIR, ".squeal-backups"));
      for (const dir of mine) {
        mkdirSync(join(dir, "my-drafts"), { recursive: true });
        writeFileSync(join(dir, "my-drafts/letter"), "Dear reader\n");
      }
      const before = mine.map(tree);
      return () => expect(mine.map(tree)).toEqual(before);
    };
    const other = way === "install.sh" ? "squeal update" : "install.sh";

    it("never change from stable through betas, a refresh and a rollback", {
      timeout: 60000,
    }, () => {
      const t = world();
      // A session that started before the switch keeps its older runtime tree.
      t.publish("0.1.700");
      expect(t.hook("session-start", "old")).toBe("stable 0.1.700 session-start\n");
      t.publish(released);
      expect(t.hook()).toBe(`stable ${released} session-start\n`);
      const letters = drafts(t);
      expect(t.update(1)).not.toMatch(approve);
      letters();
      t.shipped();
      for (const event of readdirSync("plugins/codex/dist").map((f) => f.slice(0, -4)))
        if (event !== "stop-slow") expect(t.hook(event)).toBe(t.answer(1, event));
      expect(t.hook("stop", "old")).toBe(t.answer(1, "stop", "old"));
      t.refresh();
      expect(t.hook()).toBe(t.answer(1));
      expect(t.update(2)).not.toMatch(approve);
      t.shipped();
      expect(t.hook()).toBe(t.answer(2));
      letters();
      t.rollback();
      letters();
      t.shipped();
      for (const name of ["0.1.700", released])
        expect(contents(t.runtime(name))).toBe(t.stable(name));
      expect(t.hook()).toBe(`stable ${released} session-start\n`);
    });

    it.each(["kept", "renewed"])(
      "come back once from an earlier beta's, %s",
      {
        timeout: 60000,
      },
      (state) => {
        const t = world();
        t.earlier(1);
        const start = join(t.plugin, "dist/session-start.mjs");
        expect(contents(start)).toBe(
          rustForwarder(join(t.env.SQUEAL_NATIVE_HOME, "current"), "session-start"),
        );
        expect(t.hook()).toBe(t.answer(1));
        t.publish(released);
        if (state === "renewed") {
          t.refresh();
          expect(t.hook()).toBe(`stable ${released} session-start\n`);
        }
        expect(t.update(2)).toMatch(approve);
        t.shipped();
        expect(t.hook()).toBe(t.answer(2));
        for (const record of [
          join(t.env.XDG_STATE_HOME, "squeal/installed"),
          join(t.env.SQUEAL_NATIVE_HOME, "previous.json"),
        ])
          expect(contents(record)).not.toContain(`${t.plugin}/`);
        expect(t.update(3)).not.toMatch(approve);
        t.rollback();
        t.shipped();
        expect(contents(t.runtime(released))).toBe(t.stable(released));
      },
    );

    // Node 22 deletes a folder file by file in JavaScript: many more steps.
    it("are whole again after a first switch that was killed at any step", {
      timeout: 900000,
    }, () => {
      const t = world();
      t.publish("0.1.700");
      t.publish(released);
      t.hook();
      const before = theirs(t);
      t.update(1);
      expect(theirs(t)).not.toEqual(before);
      const kills = new KillSteps(1);
      const kill = (at: number) => {
        for (const dir of [t.env.SQUEAL_NATIVE_HOME, t.env.XDG_STATE_HOME])
          rmSync(dir, { recursive: true, force: true });
        return t.crash(at, () => t.update(1));
      };
      t.rollback();
      while (kills.at >= 0) {
        const { at, turn } = kills;
        const killed = kill(at);
        kills.next(killed);
        if (!killed) {
          if (kills.at >= 0) t.rollback();
          continue;
        }
        if (turn % 3 === 0) {
          t.rollback();
          expect(theirs(t), `killed at ${at}, rolled back`).toEqual(before);
          kill(at);
        }
        t.update(1, turn % 2 ? way : other);
        expect(t.hook(), `killed at ${at}, repeated`).toBe(t.answer(1));
        t.rollback();
        expect(theirs(t), `killed at ${at}, repeated, rolled back`).toEqual(before);
      }
      expect(kills.end).toBeGreaterThan(5);
    });

    // Row 032-1229: a session that never said it ended keeps its runtime, and
    // one without a pin can be in use too.
    it("come back with hundreds of old runtimes", { timeout: 300000 }, async () => {
      const t = world();
      const names = Array.from({ length: 384 }, (_, n) => `0.1.${100 + n}`);
      const fill = (name: string) => `${t.stable(name)}//${name.padEnd(385_000, "x")}\n`;
      for (const name of names) t.bulk(name, fill(name));
      t.publish(released);
      expect(t.hook()).toBe(`stable ${released} session-start\n`);
      // A process that loads from an old one, which no pin names.
      const load = `for await (const _ of process.stdin)
        console.log(await import(process.argv[1] + "?" + Date.now()).then(() => "loaded", (e) => e.code));`;
      const url = pathToFileURL(t.runtime("0.1.100")).href;
      const reader = spawn(process.execPath, ["--input-type=module", "-e", load, url]);
      onTestFinished(() => void reader.kill());
      const reads = async () => {
        reader.stdin.write("\n");
        return String((await once(reader.stdout, "data"))[0]);
      };
      expect(await reads()).toBe("loaded\n");
      t.update(1);
      t.update(2, other);
      t.update(3);
      expect(t.hook()).toBe(t.answer(3));
      t.rollback();
      expect(t.hook()).toBe(`stable ${released} session-start\n`);
      expect(await reads()).toBe("loaded\n");
      for (const name of names) expect(contents(t.runtime(name)) === fill(name), name).toBe(true);
    });

    it("stay when there is more to keep than one record can hold", { timeout: 300000 }, () => {
      const t = world();
      for (const name of ["0.1.700", "0.1.701", "0.1.702", "0.1.703", "0.1.704"])
        t.bulk(name, name.padEnd(60_000_000, "x"));
      t.publish(released);
      t.hook();
      const before = theirs(t);
      const versions = join(t.data, "versions");
      // `squeal update` also keeps files of the other programs that it finds.
      expect(() => t.update(1)).toThrow(
        /take 38\d MB, and Squeal can keep 360 MB\. No installed files were changed\./,
      );
      const text = `Close Codex, delete the folders of the oldest versions in ${versions} and try again.`;
      expect(() => t.update(1)).toThrow(text);
      expect(theirs(t)).toEqual(before);
      expect(existsSync(join(t.env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
      // The way out that it names.
      rmSync(join(versions, "0.1.700"), { recursive: true });
      const fewer = theirs(t);
      t.update(1);
      expect(t.hook()).toBe(t.answer(1));
      t.rollback();
      expect(theirs(t)).toEqual(fewer);
    });

    it.each(["small", "large"])(
      "are whole again after a first switch with a %s journal that was killed",
      {
        timeout: 900000,
      },
      (size) => {
        const t = world();
        for (const name of size === "large" ? ["0.1.700", "0.1.701"] : [])
          t.bulk(name, `${t.stable(name)}//${name.padEnd(6_000_000, "x")}\n`);
        t.publish(released);
        t.hook();
        const letters = drafts(t);
        const before = theirs(t);
        const kills = new KillSteps(size === "large" ? 3 : 2);
        let large = 0;
        const journal = join(t.env.SQUEAL_NATIVE_HOME, "pending.json");
        while (kills.at >= 0) {
          const { at, turn } = kills;
          const killed = t.crash(at, () => t.update(1));
          kills.next(killed);
          if (!killed) {
            if (kills.at >= 0) t.rollback();
            continue;
          }
          const record = existsSync(journal) ? doc(journal) : {};
          if (record.schemaVersion === 2) large++;
          letters();
          // The next one repairs it, whichever it is.
          t.update(1, turn % 2 ? way : other);
          expect(t.hook(), `killed at ${at}`).toBe(t.answer(1));
          // The one folder that stays: beside a record that names no change yet.
          if (record.changes?.length === 0)
            rmSync(join(t.env.SQUEAL_NATIVE_HOME, record.temp), { recursive: true, force: true });
          letters();
          t.rollback();
          expect(theirs(t), `killed at ${at}, rolled back`).toEqual(before);
          const left = readdirSync(t.env.SQUEAL_NATIVE_HOME);
          expect(left.filter((name) => name.startsWith("squeal-journal-"))).toEqual([
            "squeal-journal-mine",
          ]);
          letters();
        }
        expect(kills.end).toBeGreaterThan(5);
        if (size === "large") expect(large).toBeGreaterThan(everyStep ? 5 : 1);
        else expect(large).toBe(0);
      },
    );

    for (const [i, name] of (["update", "rollback", "uninstall"] as const).entries()) {
      // The Rust program has no uninstall.
      if (name === "uninstall" && way !== "install.sh") continue;
      it(`are whole again after ${name} was killed`, { timeout: 300000 }, () => {
        const t = world();
        t.publish(released);
        const before = theirs(t);
        const act = { ...t, update: () => t.update(2) }[name];
        // How many steps there are depends on what installed before (032-1328).
        // Where not all are taken, one of the two is enough.
        for (const by of everyStep ? [way, other] : [i % 2 ? other : way]) {
          const kills = new KillSteps(way === "install.sh" ? i + 1 : i + 3, ` ${name} after ${by}`);
          while (kills.at >= 0) {
            const { at, turn } = kills;
            t.update(1, by);
            const killed = t.crash(at, act);
            kills.next(killed);
            if (turn % 2) t.update(3);
            if (turn % 2 || killed || name === "update") t.rollback();
            expect(theirs(t), `${name} after ${by}, ${at}`).toEqual(before);
            for (const dir of [t.env.SQUEAL_NATIVE_HOME, t.env.XDG_STATE_HOME])
              rmSync(dir, { recursive: true, force: true });
          }
          expect(kills.end).toBeGreaterThan(2);
        }
      });
    }

    it.skipIf(way !== "install.sh")(
      "stay when --uninstall runs again after it was killed",
      { timeout: 300000 },
      () => {
        const t = world();
        t.publish(released);
        const state = join(t.env.XDG_STATE_HOME, "squeal");
        const own = `launcher ${join(t.env.SQUEAL_BIN_DIR, "squeal")}\n`;
        const mine = () => {
          mkdirSync(state, { recursive: true });
          writeFileSync(join(state, "installed"), own);
        };
        const all = () => [...theirs(t), contents(join(state, "installed"))];
        mine();
        const before = all();
        const again = () => t.run("--uninstall");
        const first = () => t.update(1);
        let steps = 0;
        for (const act of [again, first]) {
          const kills = new KillSteps(act === again ? 1 : 4);
          while (kills.at >= 0) {
            const { at } = kills;
            if (act === again) first();
            const killed = t.crash(at, act);
            kills.next(killed);
            // Nothing is left to repair after an uninstall that ended.
            if (killed || act === first) again();
            expect(all(), `${act === again ? "uninstall" : "update"}, ${at}`).toEqual(before);
            expect(existsSync(join(t.env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
            rmSync(t.env.SQUEAL_NATIVE_HOME, { recursive: true, force: true });
            mine();
          }
          steps += kills.end + 1;
        }
        expect(steps).toBeGreaterThan(8);
        // Asked once more, it removes the stable one as well.
        again();
        expect(existsSync(join(t.env.SQUEAL_BIN_DIR, "squeal"))).toBe(false);
      },
    );

    it("are whole again when an older beta moved on after the kill", {
      timeout: 300000,
    }, () => {
      const t = world();
      t.publish("0.1.700");
      t.publish(released);
      const before = theirs(t);
      const pending = join(t.env.SQUEAL_NATIVE_HOME, "pending.json");
      const aside = join(t.home, "aside.json");
      const kills = new KillSteps(4);
      while (kills.at >= 0) {
        const { at, turn } = kills;
        t.earlier(1);
        const killed = t.crash(at, () => t.update(2));
        if (killed && existsSync(pending)) {
          // It does not read the record, so it leaves it there.
          renameSync(pending, aside);
          try {
            if (turn % 3 === 2) t.run("--rollback", "--yes");
            else t.earlier(3);
          } catch (error) {
            // Our records have moved: it changes nothing, and the next one ends the switch.
            expect(String(error)).toMatch("current does not match rollback state");
          }
          renameSync(aside, pending);
        }
        kills.next(killed);
        if (turn % 3 === 1) t.update(4);
        t.rollback();
        expect(theirs(t), `${at}`).toEqual(before);
        for (const dir of [t.env.SQUEAL_NATIVE_HOME, t.env.XDG_STATE_HOME])
          rmSync(dir, { recursive: true, force: true });
      }
      expect(kills.end + 1).toBeGreaterThan(8);
    });

    it("never save our own runtime as the original", { timeout: 60000 }, () => {
      const t = world();
      t.publish(released);
      t.update(1);
      t.hook();
      for (const dir of [t.env.SQUEAL_NATIVE_HOME, t.env.XDG_STATE_HOME])
        rmSync(dir, { recursive: true, force: true });
      t.update(1);
      expect(t.hook()).toBe(t.answer(1));
      t.rollback();
      // A new session's adapter goes on with the plugin's seed, an open one's says so.
      expect(existsSync(t.runtime(released))).toBe(false);
      expect(t.hook()).toContain("Start a new Codex session");
      const seed = doc("plugins/codex/seed/runtime.json").version;
      expect(existsSync(t.runtime(seed))).toBe(false);
      t.hook("session-start", "s2", t.home);
      expect(contents(t.runtime(seed))).toBe(contents("plugins/codex/seed/dist/runtime.mjs"));
    });

    it("stay as shipped where stable's hooks never ran", { timeout: 60000 }, () => {
      const t = world();
      expect(existsSync(t.data)).toBe(false);
      expect(t.update(1)).not.toMatch(approve);
      t.shipped();
      expect(t.hook()).toBe(t.answer(1));
      t.refresh();
      expect(t.hook()).toBe(t.answer(1));
      t.rollback();
      t.shipped();
      // What the adapter makes by itself at the first hook of a new user.
      const ours = (path: string) => !/^runtime\/(sessions\/|current\.json\.sqlite)/.test(path);
      const made = () => Object.entries(tree(t.data)).filter(([path]) => ours(path));
      const installed = made();
      rmSync(t.data, { recursive: true });
      t.hook("session-start", "s2", t.home);
      expect(installed).toEqual(made());
    });

    it("take over a runtime that stable published again", { timeout: 60000 }, () => {
      const t = world();
      t.publish(released);
      t.update(1);
      t.publish(released);
      t.update(2);
      expect(t.hook()).toBe(t.answer(2));
      t.rollback();
      expect(contents(t.runtime(released))).toBe(t.stable(released));
    });

    it("leave a runtime that the user changed", { timeout: 60000 }, () => {
      const t = world();
      t.publish("0.1.700", false);
      t.publish(released);
      const mine = "// mine\n";
      writeFileSync(t.runtime("0.1.700"), mine);
      t.update(1);
      expect(contents(t.runtime("0.1.700"))).toBe(mine);
      expect(t.hook()).toBe(t.answer(1));
      writeFileSync(t.runtime(released), mine);
      expect(() => t.update(2)).toThrow(t.runtime(released));
      expect(() => t.rollback()).toThrow(t.runtime(released));
      expect(contents(t.runtime(released))).toBe(mine);
    });

    it("refuse a selected runtime that nobody knows", { timeout: 60000 }, () => {
      const t = world();
      t.earlier(1);
      t.publish(released);
      writeFileSync(t.runtime(released), "// mine\n");
      expect(() => t.update(2)).toThrow(t.runtime(released));
      expect(contents(t.runtime(released))).toBe("// mine\n");
      expect(t.hook()).toBe(t.answer(1));
    });

    it("do not hold an update while a native Stop hook waits", { timeout: 60000 }, async () => {
      const t = world();
      t.publish(released);
      t.update(1);
      const slow = spawn(process.execPath, [join(t.plugin, "dist/stop-slow.mjs")], {
        env: t.hookEnv,
        stdio: ["pipe", "ignore", "ignore"],
      });
      const ended = once(slow, "exit");
      const held = join(t.data, "held");
      onTestFinished(async () => {
        rmSync(held, { force: true });
        await ended;
      });
      slow.stdin.end(JSON.stringify({ session_id: "s1", cwd: join(t.home, "repo") }));
      await vi.waitFor(() => expect(existsSync(held)).toBe(true), 5000);
      t.update(2);
      expect(t.hook()).toBe(t.answer(2));
    });
  });
}

it.each(["fresh", "beta.2"])(
  "keeps trusted Codex commands through %s install, upgrade and rollback",
  { timeout: 30000 },
  (from) => {
    const files = fixture();
    const { home, env, assets, pack, run } = files;
    mkdirSync(env.SQUEAL_BIN_DIR);
    copyFileSync("plugins/codex/bin/squeal-launcher", join(env.SQUEAL_BIN_DIR, "squeal"));
    const trusted = readFileSync("plugins/codex/hooks/hooks.json");
    const { hooks, dist } = from === "fresh" ? codexCache(home) : beta2Codex(files);
    const adapters = readdirSync("plugins/codex/dist").map((file) => {
      const path = join(dist, file);
      const original = readFileSync(join("plugins/codex/dist", file));
      writeFileSync(path, original);
      return { path, original, event: file.replace(/\.mjs$/, "") };
    });
    expect(adapters).toHaveLength(10);
    const current = join(env.SQUEAL_NATIVE_HOME, "current");
    const releases = from === "fresh" ? [version, futureVersion] : [version];
    for (const release of releases) {
      if (release !== version) rmSync(assets, { recursive: true });
      pack(release, release);
      if (release === version) run("--prerelease", "--yes", "--codex");
      else run("--native", "--version", release, "--yes", "--codex");
      expect(readlinkSync(current)).toBe(`versions/${release}`);
      expect(readFileSync(hooks)).toEqual(trusted);
      expect(existsSync(join(home, ".codex/hooks.json"))).toBe(false);
      const { originals } = doc(join(env.SQUEAL_NATIVE_HOME, "previous.json"));
      expect(originals).not.toContainEqual(expect.objectContaining({ path: hooks }));
      expect(contents(join(env.XDG_STATE_HOME, "squeal/installed"))).not.toContain(hooks);
      expect(
        execFileSync(join(current, "bin/squeal"), ["--version"], { env, encoding: "utf8" }).trim(),
      ).toBe(release);
      for (const { path, event, original } of adapters) {
        expect(contents(path)).toBe(rustForwarder(current, event));
        expect(originals).toContainEqual(
          expect.objectContaining({
            path,
            original: expect.objectContaining({ file: original.toString("base64") }),
          }),
        );
        expect(execFileSync(process.execPath, [path], { env, encoding: "utf8" })).toBe(
          `hook codex ${event}\n`,
        );
      }
    }
    run("--rollback", "--yes");
    expect(readFileSync(hooks)).toEqual(trusted);
    for (const { path, original } of adapters) expect(readFileSync(path)).toEqual(original);
  },
);

it("refuses edited beta.2 Codex files before stopping writers or restoring the manifest", {
  timeout: 30000,
}, async () => {
  const files = directLaunch();
  const { home, root, env, pack, shell } = files;
  const { hooks, dist } = beta2Codex(files);
  const wrapped = contents(hooks);
  const edited = `${wrapped} \n`;
  writeFileSync(hooks, edited);
  pack(version);
  const { cli, lock } = tsWriter(home, root, dirname(root));
  const child = spawn("node", [cli, "daemon", "."], { cwd: dirname(root), env });
  await withWriter(child, lock, async (pid) => {
    await expect(shell("--prerelease", "--yes", "--codex")).rejects.toThrow(
      /modified since install(?:ation)?: .*hooks\/hooks\.json/,
    );
    expect(process.kill(pid, 0)).toBe(true);
    expect(contents(hooks)).toBe(edited);

    // A later refusal must not commit the already planned manifest restore.
    writeFileSync(hooks, wrapped);
    const stop = join(dist, "stop.mjs");
    writeFileSync(stop, "edited");
    await expect(shell("--prerelease", "--yes", "--codex")).rejects.toThrow(
      `refusing to overwrite ${stop}`,
    );
    expect(process.kill(pid, 0)).toBe(true);
    expect(contents(hooks)).toBe(wrapped);
    expect(readlinkSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(`versions/${beta2}`);
  });
});

it("accepts a Rust Codex forwarder without filling in missing adapters", () => {
  const { home, env, pack, run } = fixture();
  const { dist } = codexCache(home);
  const stop = join(dist, "stop.mjs");
  const forwarder = rustForwarder(join(env.SQUEAL_NATIVE_HOME, "current"), "stop");
  writeFileSync(stop, forwarder);
  pack(version);
  run(...beta, "--codex");
  expect(contents(stop)).toBe(forwarder);
  expect(readdirSync(dist)).toEqual(["stop.mjs"]);
  expect(existsSync(join(home, ".codex/hooks.json"))).toBe(false);
});

it("refuses an edited Codex adapter even with the original event marker", () => {
  const { home, env, pack, run } = fixture();
  const { hooks, dist } = codexCache(home);
  const stop = join(dist, "stop.mjs");
  const edited = contents("plugins/codex/dist/stop.mjs").replace("node:fs", "other");
  writeFileSync(stop, edited);
  pack(version);
  expect(() => run(...beta, "--codex")).toThrow(/refusing to overwrite .*stop\.mjs/);
  expect(contents(stop)).toBe(edited);
  expect(contents(hooks)).toBe(contents("plugins/codex/hooks/hooks.json"));
  expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
});

it("keeps Antigravity's PreToolUse matcher on native install", () => {
  const { home, pack, run } = fixture();
  pack(version);
  run(...beta, "--antigravity");
  const hooks = doc(join(home, ".gemini/config/plugins/squeal/hooks.json")).squeal;
  const { matcher } = doc("plugins/antigravity/hooks.json").squeal.PreToolUse[0];
  expect(hooks.PreToolUse).toEqual([
    { matcher, hooks: [{ command: expect.stringMatching(/ pre-tool-use$/), timeout: 5 }] },
  ]);
});

it.skipIf(!existsSync(native))(
  "runs the native data launcher named by Antigravity SessionStart and restores it on rollback",
  { timeout: 90000 },
  () => {
    const { home, env, binary, packBinary, run } = fixture();
    const cwd = join(home, "repo");
    mkdirSync(cwd);
    execFileSync("git", ["init", "-q"], { cwd, env });
    writeFileSync(join(cwd, "squeal.config.json"), "{}");
    const actual = execFileSync(native, ["--version"], { cwd, env, encoding: "utf8" }).trim();
    copyFileSync(native, binary);
    if (process.platform === "linux") execFileSync("strip", [binary], { env });
    packBinary(actual);
    const data = join(home, ".gemini/antigravity-cli/plugin_data/squeal");
    const launcher = join(data, "bin/squeal");
    const original = readFileSync("plugins/codex/bin/squeal-launcher");
    for (const path of [launcher, join(env.SQUEAL_BIN_DIR, "squeal")]) {
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, original, { mode: 0o755 });
    }
    run("--native", "--antigravity", "--version", actual, "--yes");
    const plugin = join(home, ".gemini/config/plugins/squeal");
    const { command } = doc(join(plugin, "hooks.json")).squeal.SessionStart[0];
    const conversationId = "agy-1";
    try {
      const output = execFileSync("sh", ["-c", command], {
        cwd,
        env: {
          ...env,
          ANTIGRAVITY_CONVERSATION_ID: conversationId,
          PLUGIN_ROOT: plugin,
          PLUGIN_DATA: data,
        },
        input: JSON.stringify({ conversationId, hookEventName: "SessionStart", cwd }),
        encoding: "utf8",
      });
      const text: string = JSON.parse(output).injectSteps[0].systemMessage.systemMessage;
      const emitted = text.match(/`(\/[^` ]+\/bin\/squeal) /)?.[1] ?? "";
      expect(emitted, text).toBe(launcher);
      expect(contents(launcher)).toContain("# squeal-launcher format 11");
      expect(execFileSync(emitted, ["--version"], { cwd, env, encoding: "utf8" }).trim()).toBe(
        actual,
      );
    } finally {
      execFileSync(native, ["stop"], { cwd, env });
    }
    run("--rollback", "--yes");
    expect(readFileSync(launcher)).toEqual(original);
  },
);

it.skipIf(!existsSync(native))(
  "lists a detached native daemon from a renamed executable before confirming cutover",
  { timeout: 30000 },
  () => {
    const { env, home, pack, run } = fixture();
    pack(version);
    const cwd = join(home, "repo");
    const renamed = join(home, "My App/bin/squeal-beta");
    mkdirSync(dirname(renamed), { recursive: true });
    copyFileSync(native, renamed);
    mkdirSync(cwd);
    execFileSync("git", ["init", "-q"], { cwd, env });
    writeFileSync(join(cwd, "squeal.config.json"), "{}");
    try {
      execFileSync(renamed, ["start"], {
        cwd,
        env: { ...env, SQUEAL_RUNNER_HOST: resolve("plugins/claude-code/dist/cli/squeal.mjs") },
      });
      expect(() => run("--native", "--pi")).toThrow(/Rust clone daemon PID \d+:/);
    } finally {
      execFileSync(renamed, ["stop"], { cwd, env });
    }
  },
);

function directLaunch() {
  const files = fixture();
  const { env, home, assets } = files;
  const app = join(home, "My App");
  const bin = join(app, "bin");
  const root = join(home, "work tree/.git");
  mkdirSync(bin, { recursive: true });
  mkdirSync(dirname(root));
  execFileSync("git", ["init", "-q"], { cwd: dirname(root), env });
  const shell = (...args: string[]) =>
    promisify(execFile)("sh", [script, ...args], {
      cwd: home,
      env: { ...env, SQUEAL_RELEASE_SOURCE: assets },
      timeout: 20000,
    });
  const install = () => {
    files.pack(version);
    return shell("--native", "--version", version, "--pi", "--yes");
  };
  return { ...files, app, bin, root, env: { ...env, PATH: `${bin}:${env.PATH}` }, shell, install };
}

async function withWriter(
  child: ChildProcess,
  lock: string,
  check: (pid: number) => Promise<void>,
) {
  const exited = once(child, "exit");
  try {
    if (!child.pid) throw Error(`Failed to spawn ${child.spawnfile}`);
    await vi.waitFor(() => expect(existsSync(lock)).toBe(true), { timeout: 5000 });
    await check(child.pid);
  } finally {
    child.kill("SIGKILL");
    await exited;
  }
}

async function expectDrain(
  child: ChildProcess,
  root: string,
  action: () => Promise<{ stderr: string }>,
) {
  await withWriter(child, join(root, "squeal/daemon-lifetime.lock"), async (pid) => {
    const { stderr } = await action();
    expect(stderr.split("\n")).toContain(`Rust clone daemon PID ${pid}: ${dirname(root)}`);
    await vi.waitFor(() => expect(() => process.kill(pid, 0)).toThrow(/ESRCH/));
  });
}

it.skipIf(!existsSync(native)).each([".", "./work tree"])(
  "drains a foreground native daemon with relative root %s via a PATH alias",
  { timeout: 30000 },
  async (arg) => {
    const { home, bin, root, env, install } = directLaunch();
    copyFileSync(native, join(bin, "squeal-beta"));
    symlinkSync("squeal-beta", join(bin, "squeal"));
    const cwd = arg === "." ? dirname(root) : home;
    await expectDrain(spawn("squeal", ["daemon", arg], { cwd, env }), root, install);
  },
);

it.skipIf(!existsSync(native)).each(["relative", "absolute"])(
  "lists and drains the canonical worktree for %s symlink/.. daemon root",
  { timeout: 30000 },
  async (form) => {
    const { home, bin, root, env, install } = directLaunch();
    copyFileSync(native, join(bin, "squeal"));
    const modules = join(dirname(root), "node_modules");
    mkdirSync(modules);
    symlinkSync(modules, join(home, "tree"));
    const arg = form === "relative" ? "tree/.." : `${home}/tree/..`;
    await expectDrain(spawn("squeal", ["daemon", arg], { cwd: home, env }), root, install);
  },
);

function addWorktree(root: string, cwd: string, env: NodeJS.ProcessEnv) {
  const git = (...args: string[]) => execFileSync("git", args, { cwd: dirname(root), env });
  git(
    "-c",
    "user.name=test",
    "-c",
    "user.email=test@example.org",
    "commit",
    "--allow-empty",
    "-qm",
    "init",
  );
  git("worktree", "add", "--detach", "-q", cwd);
}

// Exercise the Darwin census even on Linux, without signalling a real process.
function darwinLaunch() {
  const { home, root, env, assets, pack } = directLaunch();
  pack(version);
  // Without it the clone counts as deleted (032-1224).
  mkdirSync(join(root, "squeal"), { mode: 0o700 });
  const preload = join(home, "darwin.cjs");
  writeFileSync(
    preload,
    `Object.defineProperty(process, 'platform', {value:'darwin'});
const {HOME, FAIL, KILL_ERROR} = process.env;
const exe = HOME+'/My App/bin/squeal';
const args = exe+' daemon ./work tree';
const cp = require('node:child_process');
const exec = cp.execFileSync;
cp.execFileSync = (cmd, argv, options) => {
  if (cmd==='ps' && argv.includes('-U')) return '4242 '+args;
  if (cmd!=='ps' && cmd!=='/usr/sbin/lsof') return exec(cmd, argv, options);
  const field = argv.includes('cwd') ? 'cwd' : argv.at(-1);
  if (field===FAIL) throw Object.assign(Error('failed '+field), {code:process.env.PROBE_ERROR});
  return {'comm=':exe, 'args=':args, 'command=':args+' HOME='+HOME,
    '-Fn':'n'+HOME+'/work tree/.git/squeal/daemon-lifetime.lock', cwd:'n'+HOME}[field];
};
process.kill = (pid, signal) => {
  if (pid!==4242 || signal!==0) throw Error('unexpected signal');
  if (KILL_ERROR) throw Object.assign(Error('kill '+KILL_ERROR), {code:KILL_ERROR});
  return true;
};`,
  );
  const install = (extra: NodeJS.ProcessEnv, ...args: string[]) =>
    promisify(execFile)("sh", [script, "--native", "--pi", ...args], {
      cwd: home,
      env: {
        ...env,
        SQUEAL_RELEASE_SOURCE: assets,
        NODE_OPTIONS: `--require=${preload}`,
        ...extra,
      },
    });
  return { home, root, env, install, current: join(env.SQUEAL_NATIVE_HOME, "current") };
}

it.each(["comm=", "args=", "command=", "-Fn", "cwd"])(
  "skips a failed Darwin %s probe only for a confirmed exit",
  { timeout: 30000 },
  async (field) => {
    const { install, current } = darwinLaunch();
    const code = field === "-Fn" ? "ENOENT" : field === "cwd" ? "ESRCH" : "";
    const probe = { FAIL: field, PROBE_ERROR: code };
    await expect(install(probe, "--yes")).rejects.toThrow(`failed ${field}`);
    expect(lstatSync(current, { throwIfNoEntry: false })).toBeUndefined();
    await install({ ...probe, KILL_ERROR: "ESRCH" }, "--yes");
    expect(readlinkSync(current)).toBe(`versions/${version}`);
  },
);

it("refuses cutover if Darwin cannot establish liveness after a probe error", async () => {
  const { install, current } = darwinLaunch();
  for (const code of ["EPERM", "ENOENT"]) {
    await expect(install({ FAIL: "args=", KILL_ERROR: code }, "--yes")).rejects.toThrow();
    expect(lstatSync(current, { throwIfNoEntry: false })).toBeUndefined();
  }
});

it("validates the complete registration inventory before confirming cutover", {
  timeout: 30000,
}, async () => {
  const { home, root, env, install, current } = darwinLaunch();
  const main = dirname(root);
  const other = join(home, "other");
  addWorktree(root, other, env);
  const id = (path: string) => digest(Buffer.from(path)).slice(0, 16);
  const sockets = join(env.XDG_RUNTIME_DIR, "squeal");
  mkdirSync(sockets);
  const frame = (value: unknown) => {
    const body = Buffer.from(JSON.stringify(value));
    const header = Buffer.alloc(4);
    header.writeUInt32BE(body.length);
    return Buffer.concat([header, body]);
  };
  let rows: unknown[];
  const server = createSocketServer((socket) => {
    socket.write(frame([1, version, id(root), "server", "ready"]));
    socket.once("data", () => {
      socket.end(frame([1, "server", true, { pid: 4242, server: "server", roots: rows }]));
    });
  });
  server.listen(join(sockets, `squeal-${id(root)}.sock`));
  onTestFinished(() => {
    server.close();
  });
  await once(server, "listening");

  const active = { worktree: id(main), phase: "active", registration: "a".repeat(32) };
  const peer = { worktree: id(other), phase: "retiring", registration: "b".repeat(32) };
  const starting = { worktree: id(other), phase: "starting", registration: null };
  for (const invalid of [
    { ...peer, phase: "unknown" },
    { ...peer, worktree: [peer.worktree] },
    { ...peer, worktree: "0".repeat(16) },
    { ...peer, worktree: active.worktree },
    { ...peer, registration: active.registration },
    { ...peer, registration: null },
    { ...peer, registration: [peer.registration] },
    { ...peer, registration: "A".repeat(32) },
    { ...peer, registration: "g".repeat(32) },
    { ...peer, registration: "a".repeat(31) },
    { ...peer, registration: "a".repeat(33) },
    { ...starting, registration: peer.registration },
    { ...starting, registration: undefined },
  ]) {
    rows = [active, invalid];
    await expect(install({}), JSON.stringify(invalid)).rejects.toThrow(
      "cannot verify daemon root for PID 4242",
    );
  }
  // Valid rows reach the non-interactive confirmation prompt with both roots.
  for (const valid of [peer, starting, { ...peer, phase: "quarantined" }]) {
    rows = [active, valid];
    await expect(install({})).rejects.toThrow(
      `Rust clone daemon PID 4242: ${other}\nRust clone daemon PID 4242: ${main}`,
    );
  }
  expect(lstatSync(current, { throwIfNoEntry: false })).toBeUndefined();
});

type Runtime = "valid" | "missing" | "world-writable" | "symlink";

function linkedLaunch(runtime: Runtime = "valid") {
  const files = directLaunch();
  const { home, bin, root } = files;
  const env = {
    ...files.env,
    XDG_RUNTIME_DIR: join(home, "daemon-run"), // The installer keeps its own $HOME/run.
    SQUEAL_RUNNER_HOST: resolve("plugins/claude-code/dist/cli/squeal.mjs"),
  };
  if (runtime === "symlink") symlinkSync(files.env.TMPDIR, env.XDG_RUNTIME_DIR);
  if (runtime === "valid" || runtime === "world-writable") mkdirSync(env.XDG_RUNTIME_DIR);
  if (runtime === "world-writable") chmodSync(env.XDG_RUNTIME_DIR, 0o777);
  const main = dirname(root);
  const other = join(home, "other");
  copyFileSync(native, join(bin, "squeal"));
  addWorktree(root, other, env);
  for (const dir of [main, other]) writeFileSync(join(dir, "squeal.config.json"), "{}");
  const clone = digest(Buffer.from(root)).slice(0, 16);
  const sockets =
    runtime === "valid" ? join(env.XDG_RUNTIME_DIR, "squeal") : `/tmp/squeal-${process.getuid?.()}`;
  const endpoint = join(sockets, `squeal-${clone}.sock`);
  // SIGKILL in withWriter can leave the fixture socket outside HOME.
  if (runtime !== "valid") onTestFinished(() => rmSync(endpoint, { force: true }));
  const withDaemon = (args: string[], check: (pid: number) => Promise<void>) => {
    const child = spawn("squeal", args, { cwd: home, env });
    return withWriter(child, join(root, "squeal/daemon-lifetime.lock"), async (pid) => {
      // The lock predates SQLite initialization. Ready follows both that and
      // the initial registration for a foreground daemon.
      await vi.waitFor(
        async () => {
          const socket = createConnection(endpoint);
          try {
            const [hello] = await once(socket, "data", { signal: AbortSignal.timeout(1000) });
            expect(JSON.parse(hello.toString("utf8", 4))[4]).toBe("ready");
          } finally {
            socket.destroy();
          }
        },
        { timeout: 5000 },
      );
      await check(pid);
    });
  };
  const register = (cwd: string) => execFileSync("squeal", ["start"], { cwd, env });
  return { ...files, env, main, other, register, withDaemon };
}

it.skipIf(!existsSync(native)).each(["unregistered sibling", "stale gitdir"])(
  "refuses a linked worktree retarget (%s) before signalling or publishing",
  { timeout: 30000 },
  async (change) => {
    const { home, env, main, other, withDaemon, install } = linkedLaunch();
    const link = join(home, "tree");
    symlinkSync(main, link);
    await withDaemon(["daemon", "./tree"], async (pid) => {
      if (change === "stale gitdir") {
        renameSync(other, join(home, "moved"));
        execFileSync("git", ["init", "-q", other], { cwd: home, env });
      }
      symlinkSync(other, `${link}.next`);
      renameSync(`${link}.next`, link);
      await expect(install()).rejects.toThrow(`cannot verify daemon root for PID ${pid}`);
      expect(process.kill(pid, 0)).toBe(true);
      expect(
        lstatSync(join(env.SQUEAL_NATIVE_HOME, "current"), { throwIfNoEntry: false }),
      ).toBeUndefined();
    });
  },
);

it.skipIf(!existsSync(native)).each([
  ["valid", "wrong target"],
  ["valid", "missing gitdir space"],
  ["valid", "redirected commondir"],
  ["missing", "wrong target"],
  ["moved", "healthy"],
  ["moved", "wrong target"],
] as const)(
  "refuses unverified linked registration before signalling or publishing: %s runtime, %s",
  { timeout: 30000 },
  async (runtime, change) => {
    const { home, env, root, other, register, withDaemon, install } = linkedLaunch(
      runtime === "moved" ? "valid" : runtime,
    );
    await withDaemon(["--serve-live", root], async (pid) => {
      register(other);
      const entry = join(root, "worktrees/other");
      if (runtime === "moved") {
        renameSync(join(env.XDG_RUNTIME_DIR, "squeal"), join(env.XDG_RUNTIME_DIR, "old-socket"));
      }
      if (change === "wrong target") writeFileSync(join(other, ".git"), `gitdir: ${root}\n`);
      if (change === "missing gitdir space")
        writeFileSync(join(other, ".git"), `gitdir:${entry}\n`);
      if (change === "redirected commondir") {
        execFileSync("git", ["init", "-q", "third"], { cwd: home, env });
        writeFileSync(join(entry, "commondir"), `${home}/third/.git\n`);
      }
      await expect(install()).rejects.toThrow(`cannot verify daemon root for PID ${pid}`);
      expect(process.kill(pid, 0)).toBe(true);
      expect(
        lstatSync(join(env.SQUEAL_NATIVE_HOME, "current"), { throwIfNoEntry: false }),
      ).toBeUndefined();
    });
  },
);

it.skipIf(!existsSync(native)).each([
  ["both", "valid"],
  ["linked only", "valid"],
  ["linked only", "missing"],
  ["linked only", "world-writable"],
  ["linked only", "symlink"],
  ["linked only", "created later"],
  ["linked only", "unsafe later"],
] as const)(
  "lists and drains exactly the registered linked worktree set: %s, %s runtime",
  { timeout: 30000 },
  async (which, runtime) => {
    const { env, root, main, other, register, withDaemon, install } = linkedLaunch(
      runtime === "created later" ? "missing" : runtime === "unsafe later" ? "valid" : runtime,
    );
    const args = which === "both" ? ["daemon", "./other"] : ["--serve-live", root];
    await withDaemon(args, async (pid) => {
      const roots = which === "both" ? [other, main] : [other];
      register(which === "both" ? main : other);
      if (runtime === "created later") mkdirSync(env.XDG_RUNTIME_DIR);
      if (runtime === "unsafe later") chmodSync(env.XDG_RUNTIME_DIR, 0o777);
      const { stderr } = await install();
      const prefix = `Rust clone daemon PID ${pid}: `;
      expect(stderr.split("\n").filter((line) => line.startsWith(prefix))).toEqual(
        roots.map((dir) => prefix + dir),
      );
      await vi.waitFor(() => expect(() => process.kill(pid, 0)).toThrow(/ESRCH/));
    });
  },
);

it.skipIf(!existsSync(native)).each(["before discovery", "after confirmation"])(
  "refuses a native daemon root retargeted %s without signalling or publishing",
  { timeout: 30000 },
  async (when) => {
    const { home, bin, root, env, tools, install } = directLaunch();
    copyFileSync(native, join(bin, "squeal"));
    const link = join(home, "tree");
    symlinkSync(dirname(root), link);
    const child = spawn("squeal", ["daemon", "./tree"], { cwd: home, env });
    await withWriter(child, join(root, "squeal/daemon-lifetime.lock"), async (pid) => {
      if (when === "before discovery") {
        execFileSync("git", ["init", "-q", "other"], { cwd: home, env });
        rmSync(link);
        symlinkSync(join(home, "other"), link);
      } else {
        writeFileSync(
          join(tools, "ps"),
          `#!/bin/sh
if [ "$2" = -U ]; then
  if [ -f "$HOME/scanned" ]; then ln -sfn "$HOME" "$HOME/tree"; fi
  touch "$HOME/scanned"
fi
exec /bin/ps "$@"
`,
          { mode: 0o755 },
        );
      }
      await expect(install()).rejects.toThrow(`cannot verify daemon root for PID ${pid}`);
      expect(process.kill(pid, 0)).toBe(true);
      expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
    });
  },
);

function tsWriter(home: string, root: string, worktree: string) {
  const cli = join(home, "squeal.mjs");
  const lock = join(root, "squeal/locks", `${digest(Buffer.from(worktree)).slice(0, 16)}.sqlite`);
  mkdirSync(dirname(lock), { recursive: true });
  writeFileSync(
    cli,
    `import { openSync } from 'node:fs';
openSync(${JSON.stringify(lock)}, 'w');
setInterval(() => {}, 1000);`,
  );
  return { cli, lock };
}

it("refuses a retargeted relative TS daemon root with a mismatched lock", {
  timeout: 30000,
}, async () => {
  const { home, root, env, install } = directLaunch();
  const { cli, lock } = tsWriter(home, root, dirname(root));
  const link = join(home, "tree");
  symlinkSync(dirname(root), link);
  const child = spawn("node", [cli, "daemon", "./tree"], { cwd: home, env });
  await withWriter(child, lock, async (pid) => {
    rmSync(link);
    symlinkSync(home, link);
    await expect(install()).rejects.toThrow(`cannot verify daemon root for PID ${pid}`);
    expect(process.kill(pid, 0)).toBe(true);
    expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
  });
});

it("does not recover a TS lock from a stale linked worktree gitdir", {
  timeout: 30000,
}, async () => {
  const { home, root, env, install } = directLaunch();
  const other = join(home, "other");
  addWorktree(root, other, env);
  renameSync(other, join(home, "moved"));
  execFileSync("git", ["init", "-q", other], { cwd: home, env });
  const { cli, lock } = tsWriter(home, root, other);
  const child = spawn("node", [cli, "daemon", "."], { cwd: join(root, "squeal"), env });
  await withWriter(child, lock, async (pid) => {
    await expect(install()).rejects.toThrow(`cannot resolve daemon root for PID ${pid}`);
    expect(process.kill(pid, 0)).toBe(true);
    expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
  });
});

function tsLaunch(tree: string) {
  const f = directLaunch();
  const cwd = tree === "main" ? dirname(f.root) : join(f.home, "linked tree");
  if (tree === "linked") addWorktree(f.root, cwd, f.env);
  writeFileSync(join(cwd, "squeal.config.json"), "{}");
  // Package first so there is no build between proving readiness and discovery.
  f.pack(version);
  return { ...f, cwd, install: () => f.shell("--native", "--version", version, "--pi", "--yes") };
}

it("retries for a linked store arriving between the two installer scans", {
  timeout: 30000,
}, async () => {
  await lateStore(tsLaunch("linked"));
});

// Register before daemon startup so this check runs *after* writer cleanup.
// The final argument looks like the store command only in flattened ps output.
function sentinel(f: ReturnType<typeof tsLaunch>) {
  let sleeper: ChildProcess | undefined;
  onTestFinished(async () => {
    if (!sleeper) return;
    expect(sleeper.signalCode).toBeNull();
    expect(sleeper.exitCode).toBeNull();
    const exit = once(sleeper, "exit");
    sleeper.stdin?.end();
    expect(await exit).toEqual([0, null]);
  });
  return async () => {
    const cli = resolve("plugins/claude-code/dist/cli/squeal.mjs");
    const arg = `unrelated ${cli} store-process ${f.root} --store code`;
    const child = spawn(process.execPath, ["-e", "process.stdin.resume()", arg], { env: f.env });
    sleeper = child;
    await once(child, "spawn");
  };
}

it("cleans up a detached store after losing the daemon before ping", {
  timeout: 30000,
}, async () => {
  const f = tsLaunch("linked");
  const start = sentinel(f);
  await loseDaemon(f);
  await start();
});

it.each(["main", "linked"])(
  "drains a foreground TS daemon with relative root . in a %s worktree",
  { timeout: 30000 },
  async (tree) => {
    const f = tsLaunch(tree);
    const start = sentinel(f);
    await drainWriters(f, version);
    await start();
  },
);

it
  .skipIf(process.platform !== "linux" || !existsSync(native))
  .each(["repointed alias", "same-name alias", "deleted executable", "missing relative root"])(
  "refuses cutover without signalling a live native writer: %s",
  { timeout: 30000 },
  async (change) => {
    const { home, bin, root, env, install } = directLaunch();
    const binary =
      change === "same-name alias" ? join(home, "squeal-link") : join(bin, "squeal-beta");
    copyFileSync(native, binary);
    const relative = change === "missing relative root";
    const command = relative ? "squeal" : "squeal-link";
    const alias = join(bin, command);
    symlinkSync(binary, alias);
    const link = join(home, "tree");
    symlinkSync(dirname(root), link);
    const args = relative ? ["daemon", "./tree"] : ["--serve-live", root];
    const child = spawn(command, args, { cwd: home, env });
    await withWriter(child, join(root, "squeal/daemon-lifetime.lock"), async (pid) => {
      if (relative) rmSync(link);
      else if (change === "deleted executable") rmSync(binary);
      else {
        symlinkSync(process.execPath, join(bin, "next"));
        rmSync(alias);
        symlinkSync("next", alias);
      }
      await expect(install()).rejects.toThrow(`PID ${pid}`);
      expect(process.kill(pid, 0)).toBe(true);
      expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
    });
  },
);

it.skipIf(!existsSync(native))(
  "refuses cutover if a confirmed daemon is missing from the second scan but still alive",
  { timeout: 30000 },
  async () => {
    const { bin, root, env, tools, install } = directLaunch();
    copyFileSync(native, join(bin, "squeal"));
    const child = spawn("squeal", ["--serve-live", root], { cwd: dirname(root), env });
    await withWriter(child, join(root, "squeal/daemon-lifetime.lock"), async (pid) => {
      writeFileSync(
        join(tools, "ps"),
        `#!/bin/sh
if [ "$2" = -U ]; then
  if [ -f "$HOME/scanned" ]; then
    /bin/ps "$@" | awk '$1 != ${pid}'
    exit
  fi
  touch "$HOME/scanned"
fi
exec /bin/ps "$@"
`,
        { mode: 0o755 },
      );
      await expect(install()).rejects.toThrow("daemon list changed; retry");
      expect(process.kill(pid, 0)).toBe(true);
      expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
    });
  },
);

it.skipIf(!existsSync(native)).each(["link/../squeal-beta", "squeal-beta"])(
  "drains a native daemon launched through symlink/.. in argv or PATH: %s",
  { timeout: 30000 },
  async (command) => {
    const { home, bin, root, env, install } = directLaunch();
    copyFileSync(native, join(bin, "squeal-beta"));
    mkdirSync(join(bin, "nested"));
    symlinkSync(join(bin, "nested"), join(home, "link"));
    const child = spawn(command, ["--serve-live", root], {
      cwd: home,
      env: { ...env, PATH: "link/..:/usr/bin:/bin" },
    });
    await expectDrain(child, root, install);
  },
);

it.skipIf(!existsSync(native)).each(["squeal-beta", "./bin/squeal-beta", "squeal-link", "squeal"])(
  "drains a native daemon launched directly as %s",
  { timeout: 30000 },
  async (command) => {
    const { app, bin, root, env, install } = directLaunch();
    copyFileSync(native, join(bin, "squeal-beta"));
    symlinkSync("squeal-beta", join(bin, "squeal-link"));
    symlinkSync("squeal-beta", join(bin, "squeal"));
    const role = command === "squeal" ? "daemon" : "--serve-live";
    const child = spawn(command, [role, role === "daemon" ? dirname(root) : root], {
      cwd: app,
      env,
    });
    await expectDrain(child, root, install);
  },
);

it.skipIf(process.platform !== "linux" || !existsSync(native))(
  "uninstall drains a HOME-less daemon launched by a PATH alias to the installed binary",
  { timeout: 90000 },
  async () => {
    const { app, bin, root, env, binary, packBinary, shell } = directLaunch();
    const actual = execFileSync(native, ["--version"], { cwd: app, env, encoding: "utf8" }).trim();
    copyFileSync(native, binary);
    execFileSync("strip", [binary], { env });
    packBinary(actual);
    await shell("--native", "--version", actual, "--pi", "--yes");
    symlinkSync(join(env.SQUEAL_NATIVE_HOME, "current/bin/squeal"), join(bin, "squeal-beta"));
    const child = spawn("squeal-beta", ["--serve-live", root], {
      cwd: app,
      env: { ...env, HOME: undefined, XDG_RUNTIME_DIR: env.TMPDIR },
    });
    await expectDrain(child, root, () => shell("--uninstall"));
  },
);

it.each([
  ["squeal", "--serve-live", "absolute"],
  ["squeal.mjs", "daemon", "."],
  ["squeal.mjs", "daemon", "./missing"],
  ["unrelated.mjs", "daemon", "."],
])(
  "ignores a Node script without a lock: %s %s %s",
  { timeout: 30000 },
  async (name, role, arg) => {
    const { app, root, env, install } = directLaunch();
    const file = join(app, name);
    writeFileSync(file, 'setInterval(() => {}, 1000); console.log("ready");');
    const child = spawn("node", [file, role, arg === "absolute" ? root : arg], { cwd: app, env });
    const exited = once(child, "exit");
    try {
      if (!child.pid) throw Error("Failed to spawn node");
      await once(child.stdout, "data");
      const { stderr } = await install();
      expect(stderr).not.toContain(`PID ${child.pid}:`);
      expect(process.kill(child.pid, 0)).toBe(true);
    } finally {
      child.kill("SIGKILL");
      await exited;
    }
  },
);

// The plugin wrappers from 632a15ed0a and ff3fd56e63 (0.1.261).
const direct = `#!/bin/sh
# The Squeal CLI on the Bash tool's PATH (spec 001 D9): the bundle beside this plugin.
exec node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/squeal.mjs" "$@"
`;
const splitCli = `#!/bin/sh
# The Squeal CLI on the Bash tool's PATH (spec 001 D9): the bundle beside this plugin. \`ps\` runs
# its own bundle, which loads only its code (spec 014 goal 6).
cli=squeal
[ "\${1-}" = ps ] && cli=ps
exec node --disable-warning=ExperimentalWarning "$(dirname "$0")/../dist/cli/$cli.mjs" "$@"
`;

function paddedDirect(size: number) {
  return direct.replace("# The", `#${" ".repeat(size - Buffer.byteLength(direct))} The`);
}

it("switches all three generations of cached Claude wrappers and rolls back byte for byte", {
  timeout: 30000,
}, () => {
  const { home, env, pack, run } = fixture();
  pack("0.2.0-beta.1", "0.2.0-beta.1");
  const cache = join(home, ".claude/plugins/cache/hearsay/squeal");
  const originals = new Map([
    [join(env.SQUEAL_BIN_DIR, "squeal"), contents("plugins/claude-code/bin/squeal-launcher")],
    [join(cache, "0.1.249/bin/squeal"), paddedDirect(8192)],
    [join(cache, "0.1.250/bin/squeal"), direct],
    [join(cache, "0.1.261/bin/squeal"), splitCli],
    [join(cache, "0.1.630/bin/squeal"), contents("plugins/claude-code/bin/squeal")],
  ]);
  for (const [path, original] of originals) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, original, { mode: 0o755 });
  }
  run("--prerelease", "--version", "0.2.0-beta.1", "--yes", "--claude");
  for (const path of originals.keys())
    expect(contents(path)).toContain("# squeal-launcher format 11");
  run("--rollback", "--yes");
  for (const [path, original] of originals)
    expect(readFileSync(path)).toEqual(Buffer.from(original));
});

it.each(["cache", "PATH"])(
  "refuses modified %s wrappers before stopping a TS daemon",
  { timeout: 30000 },
  async (where) => {
    const { home, root, env, pack, shell } = directLaunch();
    pack(version);
    const launcher =
      where === "cache"
        ? join(home, ".claude/plugins/cache/hearsay/squeal/0.1.261/bin/squeal")
        : join(env.SQUEAL_BIN_DIR, "squeal");
    const invalid = Buffer.from(direct);
    invalid[invalid.indexOf("The")] = 0xff;
    mkdirSync(dirname(launcher), { recursive: true });
    const wrapper = contents("plugins/claude-code/bin/squeal");
    const { cli, lock } = tsWriter(home, root, dirname(root));
    const child = spawn("node", [cli, "daemon", "."], { cwd: dirname(root), env });
    await withWriter(child, lock, async (pid) => {
      for (const custom of [
        `${splitCli}echo mine\n# squeal-launcher format 10\n`,
        direct.replace("# The", `# ${"é".repeat(4100)}`),
        paddedDirect(8193),
        invalid,
        direct.replace("# The", "# \0"),
        "#!/bin/bash\n# squeal-launcher format 10\necho mine\n",
        direct.replace("exec node", "echo mine\nexec node"),
        splitCli.replace("exec node", "echo mine\nexec node"),
        `${splitCli}echo mine\n`,
        splitCli.replace("&& cli=ps", "&& cli=other"),
        wrapper.split("\n").slice(0, 11).join("\n"),
        wrapper.replace('exec "$@"', 'echo mine\nexec "$@"'),
      ]) {
        writeFileSync(launcher, custom, { mode: 0o755 });
        await expect(shell(...beta, "--claude")).rejects.toThrow(
          `refusing to overwrite ${launcher}`,
        );
        expect(readFileSync(launcher)).toEqual(Buffer.from(custom));
        expect(process.kill(pid, 0)).toBe(true);
        expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
      }
    });
  },
);

it.each([undefined, futureVersion])(
  "defaults --prerelease to the pinned beta or the installer prerelease stamp (%s)",
  { timeout: 30000 },
  (stamp) => {
    const { env, pack, run } = fixture(stamp);
    const expected = stamp ?? version;
    pack(expected, expected);
    run("--prerelease", "--yes", "--pi");
    expect(readlinkSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(`versions/${expected}`);
  },
);

it.each([
  ["tuple", `// settings\n{"plugin":[["$entry",{}]]}`, true],
  [
    "escaped string",
    `{"url":"https://example.org/*", /* settings */ "plugin":["$escaped",],}`,
    true,
  ],
  ["unparseable", `{"plugin":["$entry"]`, true],
  ["single-quoted URL", `{ url: 'https://example.org', plugin: ["$entry"] }`, true],
  ["single-quoted entry", `{ url: 'it\\'s /* a string */', plugin: ['$entry'] }`, true],
  ["single-quoted tuple", `{ url: 'https://example.org', plugin: [['$entry', {}]] }`, true],
  ["truncated tuple", `{'plugin': [null, /* don't edit */ ['$escaped'`, true],
  ["escaped direct entry", `{plausible: {}, "pl\\u0075gin": ["other", "$escaped"]}`, true],
  ["disabled single-quoted entry", `{ disabled: ['$entry'], plugin: [] }`, false],
  ["disabled double-quoted entry", `{ disabled: ["$entry"], plugin: [] }`, false],
  ["truncated disabled array property", `{ disabled: ["$entry"]`, false],
  ["nested plugin", `{ nested: { plugin: ['$entry'] } }`, false],
  ["array root", `[{ plugin: ['$entry'] }]`, false],
  ["tuple tail", `{ plugin: [['other', '$entry']] }`, false],
  ["tuple options", `{ plugin: [['other', {example: '$entry'}]] }`, false],
  ["apostrophe before entry", `// don't edit\n{"plugin":["$entry"]}`, true],
  ["comments only", `// don't edit {"plugin":["$entry"]}\n`, false],
  ["two line comments", `// don't edit\n// {"plugin":["$entry"]}`, false],
  ["comment plus malformed", `// {"plugin":["$entry"]}\n{ broken`, false],
  ["quoted example", `{ example: 'plugin: ["$entry"]' }`, false],
  ["block comment", `{ theme: 'dark' /* plugin: ['$entry'] */ }`, false],
] as const)(
  "registers OpenCode only when the JSONC has no active entry: %s",
  { timeout: 30000 },
  (_, template, active) => {
    const { env, pack, run } = fixture();
    pack(version);
    const dir = join(env.XDG_CONFIG_HOME, "opencode");
    mkdirSync(dir, { recursive: true });
    const entry = `file:${join(env.XDG_DATA_HOME, "squeal/opencode/current")}`;
    const secondary = join(dir, "opencode.jsonc");
    const saved = template
      .replace("$entry", entry)
      .replace("$escaped", entry.replaceAll("/", "\\/"));
    writeFileSync(secondary, saved);
    run("--native", "--opencode", "-y");
    expect(contents(secondary)).toBe(saved);
    const primary = join(dir, "opencode.json");
    if (active) expect(existsSync(primary)).toBe(false);
    else expect(doc(primary)).toEqual({ plugin: [entry] });
  },
);

it.each(["comments", "tuple"])(
  "respects secondary OpenCode configuration: %s",
  { timeout: 30000 },
  (kind) => {
    const { env, pack, run } = fixture();
    pack(version);
    const dir = join(env.XDG_CONFIG_HOME, "opencode");
    mkdirSync(dir, { recursive: true });
    const primary = join(dir, "opencode.json");
    const entry = `file:${join(env.XDG_DATA_HOME, "squeal/opencode/current")}`;
    const comments = kind === "comments";
    const secondary = join(dir, comments ? "opencode.jsonc" : "config.json");
    const saved = comments
      ? `// "${entry}"\n{"theme":"https://example.org",/* ignored */"plugin":["user",],}`
      : JSON.stringify({ plugin: [[entry, {}]] });
    writeFileSync(secondary, saved);
    if (!comments) writeFileSync(primary, '{"plugin":["user"]}');
    run("--native", "--opencode", "-y");
    expect(contents(secondary)).toBe(saved);
    expect(doc(primary)).toEqual({ plugin: [comments ? entry : "user"] });
    run("--uninstall");
    expect(contents(secondary)).toBe(saved);
    expect(existsSync(primary)).toBe(!comments);
  },
);

it("installs only verified tag assets across all five harnesses, then removes only owned paths", {
  timeout: 120_000,
}, async () => {
  const { home, env, tools, assets, binary, pack } = fixture();
  const requests: string[] = [];
  const archive = join(assets, `${stem}.tar.gz`);
  const descriptor = join(assets, `${stem}.sha256.json`);
  const server = createServer((req, res) => {
    const url = req.url ?? "";
    requests.push(url);
    for (const name of [`${stem}.sha256.json`, `${stem}.tar.gz`]) {
      if (url === `/download/${tag}/${name}`) {
        res.end(readFileSync(join(assets, name)));
        return;
      }
    }
    res.writeHead(404).end();
  });
  try {
    for (const cli of ["claude", "codex", "agy", "pi", "opencode"])
      writeFileSync(join(tools, cli), '#!/bin/sh\necho "$0 $*" >> "$HOME/calls"\nexit 1\n', {
        mode: 0o755,
      });
    pack(version);
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    const { port } = server.address() as AddressInfo;
    const url = `http://127.0.0.1:${port}/download/${tag}`;
    const install = (...args: string[]) =>
      promisify(execFile)("sh", [script, ...args], {
        env: { ...env, SQUEAL_RELEASE_BASE_URL: url },
        cwd: home,
        timeout: 30000,
      });
    const data = join(env.XDG_DATA_HOME, "squeal");
    const link = join(data, "opencode/current");
    const pi = join(data, "pi", version);
    const oc = join(env.XDG_CONFIG_HOME, "opencode/opencode.json");
    mkdirSync(join(env.XDG_CONFIG_HOME, "opencode"), { recursive: true });
    writeFileSync(oc, JSON.stringify({ plugin: ["user"], theme: "custom" }));
    const owned = join(env.XDG_STATE_HOME, "squeal/installed");
    const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
    const current = join(env.SQUEAL_NATIVE_HOME, "current");
    const exe = join(current, "bin/squeal");
    await install(...beta);
    expect(requests).toEqual([
      `/download/${tag}/${stem}.sha256.json`,
      `/download/${tag}/${stem}.tar.gz`,
    ]);
    const history = join(env.SQUEAL_NATIVE_HOME, "previous.json");
    expect(doc(history).originals).toContainEqual({
      path: launcher,
      original: null,
      installed: digest(
        Buffer.from(
          JSON.stringify({ file: readFileSync(launcher).toString("base64"), mode: 0o755 }),
        ),
      ),
    });
    await expect(install("--rollback", "--yes")).rejects.toThrow(/no previous TypeScript/);
    expect(readlinkSync(current)).toBe(`versions/${version}`);
    expect(lstatSync(launcher).mode & 0o777).toBe(0o755);
    const direct = (file: string) =>
      execFileSync(file, ["--version"], {
        env: { ...env, PATH: "/nonexistent" },
        encoding: "utf8",
      });
    expect(direct(launcher)).toBe(direct(binary));
    for (const harness of ["claude-code", "codex", "antigravity"]) {
      const wrapper = join(env.SQUEAL_NATIVE_HOME, "hooks", harness);
      expect(contents(owned)).toContain(wrapper);
      expect(contents(wrapper)).toContain(`hook ${harness}`);
      const output = execFileSync(wrapper, ["session-start"], {
        cwd: home,
        env: { ...env, PATH: "/nonexistent" },
        encoding: "utf8",
      });
      expect(output.trim()).toBe(`hook ${harness} session-start`);
    }
    expect(doc(join(home, ".claude/settings.json")).hooks.SessionStart).toHaveLength(2);
    expect(doc(join(home, ".codex/hooks.json")).hooks.Interrupt).toHaveLength(1);
    expect(
      doc(join(home, ".gemini/config/plugins/squeal/hooks.json")).squeal.PreInvocation,
    ).toHaveLength(1);
    expect(doc(join(pi, "package.json"))).toMatchObject({
      main: "./entry.mjs",
      pi: { extensions: ["./entry.mjs"] },
    });
    expect(doc(join(link, "package.json"))).toMatchObject({
      main: "./entry.mjs",
      exports: { "./server": "./entry.mjs" },
    });
    for (const dir of [pi, link])
      expect(lstatSync(join(dir, "entry.mjs")).mode & 0o777).toBe(0o644);
    // Use real ESM resolution and a non-repository cwd under the fixture HOME.
    const handlers = execFileSync(
      process.execPath,
      [
        "--input-type=module",
        "-e",
        `
      import assert from "node:assert/strict";
      const {default: extension} = await import(process.argv[1]);
      const {default: plugin} = await import(process.argv[2]);
      const events = [];
      extension({on(name, callback) {assert.equal(typeof callback, "function"); events.push(name);}});
      assert.equal(plugin.id, "squeal");
      assert.equal(plugin.server.constructor.name, "AsyncFunction");
      const directory = process.cwd();
      // The packed program gives no binding: the next call of a handler asks again.
      const handlers = await plugin.server({directory, worktree:directory, client:{}});
      assert.equal(typeof handlers["tool.execute.after"], "function");
      console.log(JSON.stringify(events));
    `,
        join(pi, "entry.mjs"),
        join(link, "entry.mjs"),
      ],
      { env, cwd: home, encoding: "utf8" },
    );
    expect(JSON.parse(handlers)).toEqual(
      expect.arrayContaining([
        "session_start",
        "before_agent_start",
        "tool_call",
        "agent_before_settle",
        "agent_settled",
        "session_shutdown",
      ]),
    );
    expect(doc(join(home, ".pi/agent/settings.json")).packages).toContain(pi);
    expect(readlinkSync(link)).toBe(version);
    expect(doc(oc)).toEqual({ plugin: ["user", `file:${link}`], theme: "custom" });
    for (const [dir, shim] of [
      [link, "opencode"],
      [pi, "pi"],
    ] as const)
      for (const name of [shim, "client"]) {
        const path = `shims/${name}/index.mjs`;
        expect(contents(join(dir, path))).toBe(contents(join(current, path)));
      }
    await install("--version", tag, "--release-source", `file://${assets}`, "-y");
    expect(doc(oc).plugin).toEqual(["user", `file:${link}`]);
    const installed = contents(owned);
    const before = digest(readFileSync(exe));
    const intact = () => {
      expect(readlinkSync(current)).toBe(`versions/${version}`);
      expect(contents(owned)).toBe(installed);
      expect(digest(readFileSync(exe))).toBe(before);
    };
    // A symlink in the last shim tree must fail preflight before any earlier
    // tree is pruned, even if it points to the same files.
    const shims = join(data, "opencode", version, "shims");
    renameSync(shims, `${shims}.saved`);
    symlinkSync(`${shims}.saved`, shims);
    await expect(install("--uninstall")).rejects.toThrow(/refusing to follow/);
    rmSync(shims);
    renameSync(`${shims}.saved`, shims);
    intact();
    const original = readFileSync(archive);
    const desc = doc(descriptor);
    writeFileSync(descriptor, JSON.stringify({ ...desc, sha256: "0".repeat(64) }));
    await expect(install(...beta)).rejects.toThrow(/archive sha256/);
    intact();
    writeFileSync(descriptor, JSON.stringify({ ...desc, size: desc.size + 1 }));
    await expect(install(...beta)).rejects.toThrow(/archive size/);
    intact();
    // Re-sign just the outer digest: inner tamper must still fail. LICENSE is the first file.
    for (const change of ["contents", "traversal", "symlink", "hardlink", "extra", "omitted"]) {
      let tar = gunzipSync(original);
      if (change === "contents") tar[512] = 33;
      else if (change === "omitted") tar = omitDelivery(tar);
      else if (change === "extra") tar = Buffer.concat([tar, tar.subarray(0, 512)]);
      else {
        if (change === "traversal") {
          tar.fill(0, 0, 100);
          tar.write("../escaped");
        } else tar[156] = change === "symlink" ? 50 : 49;
        tar.fill(32, 148, 156);
        const sum = tar.subarray(0, 512).reduce((a, b) => a + b, 0);
        tar.write(`${sum.toString(8).padStart(6, "0")}\0 `, 148);
      }
      const bytes = gzipSync(tar, { level: 1 });
      writeFileSync(archive, bytes);
      writeFileSync(
        descriptor,
        JSON.stringify({ ...desc, size: bytes.length, sha256: digest(bytes) }),
      );
      const error =
        change === "omitted"
          ? /unexpected bundle inventory/
          : change === "contents"
            ? /bundle.json/
            : /tar/;
      await expect(install(...beta)).rejects.toThrow(error);
      intact();
    }
    rmSync(archive);
    rmSync(descriptor);
    pack("0.1.812");
    await expect(install(...beta)).rejects.toThrow(/binary version mismatch/);
    intact();
    expect(requests.every((path) => path.startsWith(`/download/${tag}/`))).toBe(true);
    expect(existsSync(join(home, "calls"))).toBe(false);
    writeFileSync(oc, JSON.stringify({ ...doc(oc), updatedByUser: true }));
    const user = join(data, "pi", version, "mine");
    writeFileSync(user, "keep");
    const replacement = join(pi, "package.json");
    writeFileSync(replacement, '{"name":"mine"}');
    writeFileSync(archive, original);
    writeFileSync(descriptor, JSON.stringify(desc));
    await expect(install(...beta)).rejects.toThrow(/modified/);
    intact();
    await install("--uninstall");
    expect(contents(replacement)).toBe('{"name":"mine"}');
    expect(contents(user)).toBe("keep");
    expect(doc(oc)).toEqual({ plugin: ["user"], theme: "custom", updatedByUser: true });
    for (const file of [
      owned,
      history,
      launcher,
      current,
      join(env.SQUEAL_NATIVE_HOME, "versions"),
      link,
      join(pi, "shims"),
      join(pi, "entry.mjs"),
      join(home, ".codex/hooks.json"),
    ])
      expect(lstatSync(file, { throwIfNoEntry: false })).toBeUndefined();
  } finally {
    server.close();
  }
});
