// 032-427: install.sh discovery with a native clone daemon that still
// registers a linked worktree `git worktree remove` deleted, beside a live
// sibling. The installer names it from its hash-proven store row, retires it
// only with its whole clone, and refuses with the PID, clone and worktree,
// naming no path to stop, when no safe read names it. Disposable HOME and
// real registrations; the store-read proofs use the emulated Darwin census.
import { execFileSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect, it } from "vitest";
import { base, census, id, version } from "./removed-worktree-fixture.js";

const native = process.env.SQUEAL_BIN ?? resolve("rust/target/debug/squeal");
const REMOVED = " (removed from Git)";
const CONFIG = `{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}`;
// The TypeScript build a rollback restores: this checkout's, stamped or not.
const checkoutVersion = JSON.parse(readFileSync("package.json", "utf8")).version;

function fixture() {
  const { home, env, tools, launcher, run, cleanups } = base();
  // The daemons run a copy of the native build from this HOME.
  const squeal = join(tools, "squeal");
  copyFileSync(native, squeal);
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
  cleanups.push(() => {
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
  "names a removed linked worktree, retires it with its clone and rolls back to the checkout's TS build",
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
    expect(f.at(f.main, f.launcher, "--version").trimEnd()).toBe(checkoutVersion);
    f.at(f.main, f.launcher, "start");
    const status = JSON.parse(
      f.at(f.main, f.launcher, "status", "--json", "--wait", "30000", "a.test.mjs"),
    );
    expect(status.selection.result).toBe("pass");
  },
);

it.skipIf(!existsSync(native))(
  "refuses an unnamed removed worktree with its PID, clone and worktree, naming no path",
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
    expect(stderr).toMatch(/cannot verify daemon root for PID \d+: its clone /);
    for (const part of [
      `its clone ${f.main} holds worktree ${id(f.gone)}, which Git no longer lists (`,
      "); cannot verify its path, so nothing was stopped; retry",
    ])
      expect(stderr).toContain(part);
    expect(stderr).not.toContain("squeal stop");
    expect(
      lstatSync(join(f.env.SQUEAL_NATIVE_HOME, "current"), { throwIfNoEntry: false }),
    ).toBeUndefined();
    // Once the store is readable again, the listing names it.
    expect(f.listed().filter((l) => l.endsWith(`: ${f.gone}${REMOVED}`))).toHaveLength(1);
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

function schema(db: DatabaseSync) {
  db.exec(
    "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; PRAGMA user_version=1; CREATE TABLE worktrees(id TEXT PRIMARY KEY, root TEXT NOT NULL);",
  );
}
const insert = (db: DatabaseSync, path: string) =>
  db.prepare("INSERT INTO worktrees VALUES (?, ?)").run(id(path), path);

// A crash copy: the store and its WAL while a writer still has them open.
function crashed(dir: string, gone: string, checkpointed: boolean) {
  const live = join(dir, "..", "live");
  mkdirSync(live);
  const db = new DatabaseSync(join(live, "store.sqlite"));
  schema(db);
  if (checkpointed) insert(db, gone);
  db.exec("PRAGMA wal_checkpoint(TRUNCATE)");
  insert(db, checkpointed ? "/other" : gone);
  for (const name of ["store.sqlite", "store.sqlite-wal"])
    copyFileSync(join(live, name), join(dir, name));
  db.close();
  rmSync(live, { recursive: true });
  expect(statSync(join(dir, "store.sqlite-wal")).size).toBeGreaterThan(0);
}

it("names a removed worktree from a closed store without creating a sidecar", {
  timeout: 30000,
}, async () => {
  const { stderr, gone, files } = await census({
    store: (dir, gone) => {
      const db = new DatabaseSync(join(dir, "store.sqlite"));
      schema(db);
      insert(db, gone);
      db.close();
    },
  });
  expect(files).toEqual(["store.sqlite"]);
  expect(stderr).toContain(`Rust clone daemon PID 4242: ${gone}${REMOVED}`);
  expect(stderr).toContain("confirmation requires a terminal or --yes");
});

it("names a checkpointed row beside a WAL without -shm, never opening the WAL", {
  timeout: 30000,
}, async () => {
  const { stderr, gone, files } = await census({ store: (dir, gone) => crashed(dir, gone, true) });
  expect(files).toEqual(["store.sqlite", "store.sqlite-wal"]);
  expect(stderr).toContain(`Rust clone daemon PID 4242: ${gone}${REMOVED}`);
});

it("refuses a row only in a WAL without -shm, creating no sidecar and naming no path", {
  timeout: 30000,
}, async () => {
  const { stderr, main, gone, files } = await census({
    store: (dir, gone) => crashed(dir, gone, false),
  });
  expect(files).toEqual(["store.sqlite", "store.sqlite-wal"]);
  expect(stderr).toContain(
    `cannot verify daemon root for PID 4242: its clone ${main} holds worktree ${id(gone)}, which Git no longer lists (store WAL has no shared memory file); cannot verify its path, so nothing was stopped; retry`,
  );
});
