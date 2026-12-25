// 032-427: install.sh discovery with a native clone daemon that still
// registers a linked worktree `git worktree remove` deleted, beside a live
// sibling. The installer names it from its hash-proven store row, retires it
// only with its whole clone, and refuses with the PID, clone and worktree,
// naming no path to stop, when no safe read names it. Disposable HOME and
// real registrations; the store-read proofs use the emulated Darwin census.
// 032-449 adds real rollbacks past a checkout deleted while Git still lists
// it; its census cases are in install-sh-unpruned-worktree.test.ts.
import { execFileSync, spawn } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  rmdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect, it } from "vitest";
import { base, census, host, id, version } from "./removed-worktree-fixture.js";

const native = process.env.SQUEAL_BIN ?? resolve("rust/target/debug/squeal");
const REMOVED = " (removed from Git)";
const MISSING = " (checkout missing)";
const CONFIG = `{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}`;
// The TypeScript build a rollback restores: this checkout's, stamped or not.
const checkoutVersion = JSON.parse(readFileSync("package.json", "utf8")).version;

// "prune": `git worktree remove` deletes the sibling's checkout and its Git
// entry (032-427). "keep": the test deletes what it needs to (032-449).
function fixture(remove: "prune" | "keep" = "prune") {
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
  // Each worktree's daemon, whichever build started it: the installed launcher
  // runs one build only, and after a native install that is the packed stub.
  cleanups.push(() => {
    const listed = git("worktree", "list", "--porcelain").matchAll(/^worktree (.+)$/gm);
    for (const root of new Set([gone, ...[...listed].map((m) => m[1] ?? main)]))
      for (const [bin, ...args] of [[squeal], [process.execPath, host]] as [string, ...string[]][])
        try {
          at(main, bin, ...args, "stop", root);
        } catch {} // Not this build's daemon. `base` names a process that is left.
  });
  for (const dir of [main, live, gone]) at(dir, squeal, "start");
  if (remove === "prune") {
    git("worktree", "remove", "--force", gone);
    expect(existsSync(gone)).toBe(false);
  }
  const store = join(main, ".git/squeal");
  // The daemon makes `logs` with its first line, whenever that is.
  const names = () =>
    readdirSync(store)
      .filter((name) => name !== "logs")
      .sort();
  // The listing of a non-interactive run, which stops at the confirmation.
  const listed = (...args: string[]) => {
    try {
      run(...(args.length ? args : ["--native", "--version", version, "--pi"]));
    } catch (e) {
      const stderr = String((e as { stderr?: string }).stderr);
      expect(stderr).toContain("confirmation requires a terminal or --yes");
      return stderr.split("\n").filter((l) => l.startsWith("Rust clone daemon PID "));
    }
    throw Error("installed without confirmation");
  };
  return {
    home,
    env,
    tools,
    squeal,
    launcher,
    main,
    live,
    gone,
    store,
    names,
    listed,
    run,
    at,
    git,
  };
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
    restored(f);
  },
);

// The checkout's TypeScript build is back and validates.
function restored(f: ReturnType<typeof fixture>) {
  expect(
    lstatSync(join(f.env.SQUEAL_NATIVE_HOME, "current"), { throwIfNoEntry: false }),
  ).toBeUndefined();
  expect(f.at(f.main, f.launcher, "--version").trimEnd()).toBe(checkoutVersion);
  f.at(f.main, f.launcher, "start");
  const status = JSON.parse(
    f.at(f.main, f.launcher, "status", "--json", "--wait", "30000", "a.test.mjs"),
  );
  expect(status.selection.result).toBe("pass");
}

// A hook or `squeal status` of a running session can still read the store when
// its daemon has just stopped. The reader leaves 1 s after the daemon.
it.skipIf(!existsSync(native))(
  "waits for a reader that outlives the stopped daemon, then rolls back",
  { timeout: 90000 },
  () => {
    const f = fixture();
    f.run("--native", "--version", version, "--pi", "--yes");
    f.at(f.main, f.squeal, "start");
    const pid = f.listed("--rollback")[0]?.match(/PID (\d+):/)?.[1];
    const ready = join(f.home, "reader-ready");
    const reader = spawn(
      process.execPath,
      [
        "-e",
        `const db = new (require("node:sqlite").DatabaseSync)(process.argv[1], { readOnly: true });
         db.exec("BEGIN");
         db.prepare("SELECT count(*) FROM worktrees").get();
         require("node:fs").writeFileSync(process.argv[3], "");
         const wait = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
         const alive = () => { try { return process.kill(Number(process.argv[2]), 0); } catch { return false; } };
         for (const end = Date.now() + 60000; alive() && Date.now() < end; ) wait(20);
         wait(1000);
         db.close();`,
        join(f.store, "store.sqlite"),
        String(pid),
        ready,
      ],
      { stdio: "ignore" },
    );
    try {
      while (!existsSync(ready)) execFileSync("sleep", ["0.05"]);
      f.run("--rollback", "--yes");
    } finally {
      reader.kill();
    }
    expect(statSync(join(f.store, "store.sqlite")).size).toBeGreaterThan(0);
    restored(f);
  },
);

// 032-449: after the native install, the clone daemon serves all three and
// the sibling's checkout is deleted while Git still lists it (no prune).
function deletedAfterInstall(sibling: boolean) {
  const f = fixture("keep");
  f.run("--native", "--version", version, "--pi", "--yes");
  for (const dir of [f.main, f.live, f.gone]) f.at(dir, f.squeal, "start");
  rmSync(f.gone, { recursive: true });
  if (!sibling) f.at(f.live, f.squeal, "stop");
  const entry = join(f.main, ".git/worktrees/removed-sibling");
  expect(readFileSync(join(entry, "gitdir"), "utf8")).toBe(`${f.gone}/.git\n`);
  const lines = f.listed("--rollback");
  const pid = Number(lines[0]?.match(/PID (\d+):/)?.[1]);
  expect(lines.every((l) => l.startsWith(`Rust clone daemon PID ${pid}: `))).toBe(true);
  expect(lines.map((l) => l.replace(/^.*?: /, "")).sort()).toEqual(
    [f.gone + MISSING, f.main, ...(sibling ? [f.live] : [])].sort(),
  );
  return { ...f, entry, pid };
}

for (const sibling of [true, false])
  it.skipIf(!existsSync(native))(
    `rolls back past a deleted checkout Git still lists, ${sibling ? "beside" : "without"} a live sibling`,
    { timeout: 90000 },
    () => {
      const f = deletedAfterInstall(sibling);
      f.run("--rollback", "--yes");
      expect(() => process.kill(f.pid, 0)).toThrow(/ESRCH/);
      // Nothing pruned: Git still lists the deleted checkout.
      expect(existsSync(join(f.entry, "gitdir"))).toBe(true);
      expect(existsSync(f.gone)).toBe(false);
      restored(f);
    },
  );

it.skipIf(!existsSync(native))(
  "refuses a reappeared path or a duplicate Git record without a change, then rolls back",
  { timeout: 90000 },
  () => {
    const f = deletedAfterInstall(true);
    const current = join(f.env.SQUEAL_NATIVE_HOME, "current");
    const before = readlinkSync(current);
    const unchanged = () => {
      expect(readlinkSync(current)).toBe(before);
      expect(() => process.kill(f.pid, 0)).not.toThrow();
    };
    const lists = `its clone ${f.main} lists worktree ${id(f.gone)}, but `;
    mkdirSync(f.gone);
    expect(() => f.run("--rollback", "--yes")).toThrow(
      `${lists}${f.gone} exists and is not its checkout; retry once ${f.gone} is free or holds that checkout again`,
    );
    unchanged();
    rmdirSync(f.gone);
    cpSync(f.entry, `${f.entry}-copy`, { recursive: true });
    expect(() => f.run("--rollback", "--yes")).toThrow(
      `${lists}Git lists it 2 times; retry once \`git worktree list\` in ${f.main} shows it once`,
    );
    unchanged();
    rmSync(`${f.entry}-copy`, { recursive: true });
    // A prune now makes it 032-427's case, named from the store row.
    f.git("worktree", "prune");
    expect(f.listed("--rollback").filter((l) => l.endsWith(`: ${f.gone}${REMOVED}`))).toHaveLength(
      1,
    );
    unchanged();
    f.run("--rollback", "--yes");
    expect(() => process.kill(f.pid, 0)).toThrow(/ESRCH/);
    restored(f);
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
