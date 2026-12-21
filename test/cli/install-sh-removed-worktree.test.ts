// 032-427: install.sh discovery with a native clone daemon that still
// registers a linked worktree `git worktree remove` deleted, beside a live
// sibling. The installer names it from its hash-proven store row, retires it
// only with its whole clone, and refuses with the PID, clone, worktree and
// recovery when no safe read names it. Disposable HOME and real registrations.
import { execFileSync } from "node:child_process";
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
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { expect, it, onTestFinished } from "vitest";

const native = process.env.SQUEAL_BIN ?? resolve("rust/target/debug/squeal");
const version = "0.2.0-beta.5";
const script = resolve("install.sh");
const host = resolve("plugins/claude-code/dist/cli/squeal.mjs");
const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
const id = (path: string) => createHash("sha256").update(path).digest("hex").slice(0, 16);
const REMOVED = " (removed from Git)";
const CONFIG = `{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}`;

function fixture() {
  const home = realpathSync(mkdtempSync("/tmp/sq-427-"));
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
    SQUEAL_NATIVE_HOME: join(home, "native"),
    SQUEAL_RUNNER_HOST: host,
    GIT_NO_REPLACE_OBJECTS: "1",
    PATH: `${tools}:/usr/bin:/bin`,
  };
  const assets = join(home, "assets");
  for (const dir of [tools, env.TMPDIR, env.XDG_RUNTIME_DIR, env.SQUEAL_BIN_DIR])
    mkdirSync(dir, { mode: 0o700 });
  symlinkSync(process.execPath, join(tools, "node"));
  // The daemons run a copy of the native build from this HOME.
  const squeal = join(tools, "squeal");
  copyFileSync(native, squeal);
  // The TypeScript build to roll back to: this checkout's 0.1.812 bundle.
  const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
  writeFileSync(
    launcher,
    `#!/bin/sh\n# squeal-launcher format 10\nexec node --disable-warning=ExperimentalWarning '${host}' "$@"\n`,
    { mode: 0o755 },
  );
  const binary = join(home, "packed");
  writeFileSync(binary, `#!/bin/sh\nif [ "$1" = --version ]; then echo ${version}; fi\n`, {
    mode: 0o755,
  });
  execFileSync(
    process.execPath,
    ["--import", "tsx", "scripts/package-rust-bundle.ts", "--binary", binary].concat([
      "--target",
      target,
      "--version",
      version,
      "--out",
      assets,
    ]),
    { env },
  );
  const run = (...args: string[]) =>
    execFileSync("sh", [script, ...args], {
      env: { ...env, SQUEAL_RELEASE_SOURCE: assets },
      cwd: home,
      encoding: "utf8",
      stdio: "pipe",
    });
  const at = (cwd: string, bin: string, ...args: string[]) =>
    execFileSync(bin, args, { cwd, env, encoding: "utf8", stdio: "pipe" });
  const main = join(home, "main tree");
  mkdirSync(main);
  writeFileSync(join(main, "squeal.config.json"), CONFIG);
  writeFileSync(join(main, "a.test.mjs"), "import test from 'node:test'; test('x',()=>{});");
  const git = (...args: string[]) => at(main, "git", ...args);
  git("init", "-q");
  git("add", ".");
  git("-c", "user.name=t", "-c", "user.email=t@example.org", "commit", "-qm", "fixture");
  const linked = (name: string) => {
    git("worktree", "add", "--detach", "-q", join(home, name));
    return join(home, name);
  };
  const live = linked("live sibling");
  const gone = linked("removed sibling");
  onTestFinished(() => {
    for (const [cwd, args] of [
      [main, ["stop", gone]],
      [live, ["stop"]],
      [main, ["stop"]],
      [main, ["stop"]],
    ] as const) {
      try {
        at(cwd, existsSync(launcher) ? launcher : squeal, ...args);
      } catch {}
    }
    rmSync(home, { recursive: true, force: true });
  });
  for (const dir of [main, live, gone]) at(dir, squeal, "start");
  git("worktree", "remove", "--force", gone);
  expect(existsSync(gone)).toBe(false);
  const store = join(main, ".git/squeal");
  const names = () => readdirSync(store).sort();
  // The listing of a non-interactive run, which stops at the confirmation.
  const listed = () => {
    try {
      run("--native", "--version", version, "--pi");
    } catch (e) {
      const stderr = String((e as { stderr?: string }).stderr);
      expect(stderr).toContain("confirmation requires a terminal or --yes");
      return stderr.split("\n").filter((l) => l.startsWith("Rust clone daemon PID "));
    }
    throw Error("installed without confirmation");
  };
  return { home, env, tools, squeal, launcher, main, live, gone, store, names, listed, run, at };
}

// Every file under `dir`, with its bytes.
function tree(dir: string): [string, string][] {
  return readdirSync(dir, { recursive: true, encoding: "utf8" })
    .map((p) => join(dir, p))
    .filter((p) => statSync(p).isFile())
    .sort()
    .map((p) => [p, readFileSync(p, "base64")]);
}

it.skipIf(!existsSync(native))(
  "names a removed linked worktree, retires it with its clone and rolls back to 0.1.812",
  { timeout: 90000 },
  () => {
    const f = fixture();
    const before = f.names();
    const lines = f.listed();
    expect(f.names(), "a declined run creates no store file").toEqual(before);
    const pid = lines[0]?.match(/PID (\d+):/)?.[1];
    expect(lines.map((l) => l.replace(/^.*?: /, "")).sort()).toEqual(
      [f.gone + REMOVED, f.live, f.main].sort(),
    );
    expect(lines.every((l) => l.startsWith(`Rust clone daemon PID ${pid}: `))).toBe(true);

    // A new clone at the former path is only a label for the old row.
    execFileSync("git", ["init", "-q", f.gone], { env: f.env });
    writeFileSync(join(f.gone, "keep.txt"), "new clone");
    const untouched = tree(f.gone);
    expect(f.listed()).toEqual(lines);

    f.run("--native", "--version", version, "--pi", "--yes");
    expect(() => process.kill(Number(pid), 0)).toThrow(/ESRCH/);
    expect(tree(f.gone)).toEqual(untouched);
    for (const name of ["store", "code", "lint"]) {
      const wal = join(f.store, `${name}.sqlite-wal`);
      expect(!existsSync(wal) || statSync(wal).size === 0, wal).toBe(true);
    }
    f.run("--rollback", "--yes");
    expect(
      lstatSync(join(f.env.SQUEAL_NATIVE_HOME, "current"), { throwIfNoEntry: false }),
    ).toBeUndefined();
    expect(f.at(f.main, f.launcher, "--version")).toContain("0.1.812");
    f.at(f.main, f.launcher, "start");
    const status = JSON.parse(
      f.at(f.main, f.launcher, "status", "--json", "--wait", "30000", "a.test.mjs"),
    );
    expect(status.selection.result).toBe("pass");
  },
);

it.skipIf(!existsSync(native))(
  "refuses an unnamed removed worktree with its PID, clone, worktree and recovery",
  { timeout: 60000 },
  () => {
    const f = fixture();
    // Hide the row from the installer only: the daemon keeps its open file.
    const db = join(f.store, "store.sqlite");
    const mode = statSync(db).mode & 0o777;
    chmodSync(db, 0);
    let stderr = "";
    try {
      f.run("--native", "--version", version, "--pi", "--yes");
    } catch (e) {
      stderr = String((e as { stderr?: string }).stderr);
    } finally {
      chmodSync(db, mode);
    }
    expect(stderr).toMatch(
      new RegExp(
        `cannot verify daemon root for PID \\d+: its clone ${f.main} holds worktree ${id(f.gone)}, which Git no longer lists \\(.+\\); run \`squeal stop <its former path>\` inside ${f.main}, then retry`,
      ),
    );
    expect(
      lstatSync(join(f.env.SQUEAL_NATIVE_HOME, "current"), { throwIfNoEntry: false }),
    ).toBeUndefined();
    // The recovery: stop only the removed root, from inside its clone.
    f.at(f.main, f.squeal, "stop", f.gone);
    expect(f.listed().some((l) => l.endsWith(REMOVED))).toBe(false);
  },
);

it.skipIf(!existsSync(native))(
  "refuses when a registration changes between confirmation and the stop",
  { timeout: 60000 },
  () => {
    const f = fixture();
    const third = join(f.home, "third");
    execFileSync("git", ["worktree", "add", "--detach", "-q", third], { cwd: f.main, env: f.env });
    // The second census (the stop's) first registers one more worktree.
    writeFileSync(
      join(f.tools, "ps"),
      `#!/bin/sh
if [ "$2" = -U ] || [ "$3" = -U ]; then
  if [ -f "$HOME/scanned" ] && [ ! -f "$HOME/started" ]; then
    touch "$HOME/started"; (cd '${third}' && '${f.squeal}' start >/dev/null 2>&1)
  fi
  touch "$HOME/scanned"
fi
exec /bin/ps "$@"
`,
      { mode: 0o755 },
    );
    expect(() => f.run("--native", "--version", version, "--pi", "--yes")).toThrow(
      "daemon list changed; retry",
    );
    expect(existsSync(join(f.home, "started"))).toBe(true);
    expect(
      lstatSync(join(f.env.SQUEAL_NATIVE_HOME, "current"), { throwIfNoEntry: false }),
    ).toBeUndefined();
    rmSync(join(f.tools, "ps"));
    expect(f.listed().filter((l) => l.endsWith(REMOVED))).toHaveLength(1);
  },
);
