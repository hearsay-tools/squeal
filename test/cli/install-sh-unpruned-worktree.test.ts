// 032-449: install.sh discovery with a native clone daemon that still
// registers a linked worktree whose checkout was deleted while Git still
// lists it (no `git worktree prune`). An absent checkout is named from Git's
// hash-proven entry and retired only with its whole clone. A path that
// exists again, a broken link, a foreign clone or invalid metadata refuses
// before any change. 032-427 covers the pruned case.
import { execFileSync } from "node:child_process";
import {
  chmodSync,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { expect, it } from "vitest";
import { census, host, id } from "./removed-worktree-fixture.js";

const MISSING = " (checkout missing)";

// A store like the daemon's: the row still names the deleted root.
function store(dir: string, gone: string) {
  const db = new DatabaseSync(join(dir, "store.sqlite"));
  db.exec(
    "PRAGMA user_version=1; CREATE TABLE worktrees(id TEXT PRIMARY KEY, root TEXT NOT NULL);",
  );
  db.prepare("INSERT INTO worktrees VALUES (?, ?)").run(id(gone), gone);
  db.close();
}

// Register `gone tree` as a linked worktree, then shape what is left of it.
function registered(after: (gone: string, entry: string) => void) {
  return ({ main, gone, env }: { main: string; gone: string; env: Record<string, string> }) => {
    const git = (...args: string[]) => execFileSync("git", args, { cwd: main, env });
    writeFileSync(join(main, "a.txt"), "a");
    git("add", ".");
    git("-c", "user.name=t", "-c", "user.email=t@example.org", "commit", "-qm", "fixture");
    git("worktree", "add", "--detach", "-q", gone);
    after(gone, join(main, ".git/worktrees/gone-tree"));
  };
}
const deleted = registered((gone) => rmSync(gone, { recursive: true }));

// The reason, then advice to retry once the conflict is resolved: never a
// prune, a deletion or a claim about what was stopped.
type Why = "present" | "invalid" | "twice";
function refusal(stderr: string, main: string, gone: string, why: Why, confirmed = false) {
  const reason = {
    present: `${gone} exists and is not its checkout; retry once ${gone} is free or holds that checkout again`,
    invalid: `its Git entry is invalid; retry once \`git worktree list\` in ${main} shows that worktree as expected`,
    twice: `Git lists it 2 times; retry once \`git worktree list\` in ${main} shows it once`,
  }[why];
  expect(stderr).toContain(
    `cannot verify daemon root for PID 4242: its clone ${main} lists worktree ${id(gone)}, but ${reason}\n`,
  );
  expect(stderr.includes("Rust clone daemon PID 4242:")).toBe(confirmed);
  expect(stderr).not.toMatch(/prune|nothing was stopped/);
}

it("names a deleted checkout Git still lists and asks to stop its clone", {
  timeout: 30000,
}, async () => {
  const { stderr, main, gone } = await census({ store, setup: deleted });
  expect(existsSync(join(main, ".git/worktrees/gone-tree/gitdir"))).toBe(true);
  const lines = stderr.split("\n").filter((l) => l.startsWith("Rust clone daemon PID "));
  expect(lines).toEqual([
    `Rust clone daemon PID 4242: ${gone}${MISSING}`,
    `Rust clone daemon PID 4242: ${main}`,
  ]);
  expect(stderr).toContain("confirmation requires a terminal or --yes");
});

it("does not need the store row: Git's entry proves the path", { timeout: 30000 }, async () => {
  const { stderr, gone } = await census({ store: () => {}, setup: deleted });
  expect(stderr).toContain(`Rust clone daemon PID 4242: ${gone}${MISSING}`);
});

const deletedThen = (more: (gone: string, entry: string) => void) =>
  registered((gone, entry) => {
    rmSync(gone, { recursive: true });
    more(gone, entry);
  });
for (const [name, setup, why] of [
  [
    "a broken link: the directory is back without its .git file",
    registered((gone) => rmSync(join(gone, ".git"))),
    "present",
  ],
  ["a reused path: a plain directory", deletedThen((gone) => mkdirSync(gone)), "present"],
  [
    "a dangling symlink at the path",
    deletedThen((gone) => symlinkSync("/nonexistent", gone)),
    "present",
  ],
  [
    "a foreign clone at the path",
    deletedThen((gone) => execFileSync("git", ["init", "-q", gone])),
    "present",
  ],
  [
    "a .git file pointing to another entry",
    registered((gone) => writeFileSync(join(gone, ".git"), "gitdir: /elsewhere\n")),
    "present",
  ],
  [
    "invalid metadata for a deleted checkout",
    deletedThen((_, entry) => writeFileSync(join(entry, "commondir"), "../../..\n")),
    "invalid",
  ],
  [
    "a world-writable entry for a deleted checkout",
    deletedThen((_, entry) => chmodSync(entry, 0o777)),
    "invalid",
  ],
  [
    "a deleted checkout Git lists twice, one copy invalid",
    deletedThen((_, entry) => {
      cpSync(entry, `${entry}2`, { recursive: true });
      rmSync(join(`${entry}2`, "HEAD"));
    }),
    "twice",
  ],
] as const) {
  it(`refuses ${name}, naming the reason`, { timeout: 30000 }, async () => {
    const { stderr, main, gone } = await census({ store, setup });
    refusal(stderr, main, gone, why);
  });
}

// --yes: the stop's own census refuses before any signal or install change.
async function changedBeforeStop(second: string, churn = false) {
  const f = await census({ store, setup: deleted, yes: true, second, churn });
  expect(f.stderr).not.toContain("unexpected signal");
  expect(
    lstatSync(join(f.env.SQUEAL_NATIVE_HOME, "current"), { throwIfNoEntry: false }),
  ).toBeUndefined();
  expect(readFileSync(f.launcher, "utf8")).toBe(
    `#!/bin/sh\n# squeal-launcher format 10\nexec node --disable-warning=ExperimentalWarning '${host}' "$@"\n`,
  );
  return f;
}

it("refuses before any change when the path reappears before the stop", {
  timeout: 30000,
}, async () => {
  const { stderr, main, gone } = await changedBeforeStop("mkdir 'gone tree'");
  expect(existsSync(gone)).toBe(true);
  // Confirmed with the checkout missing, then refused by the stop's census.
  expect(stderr).toContain(`Rust clone daemon PID 4242: ${gone} (checkout missing)`);
  refusal(stderr, main, gone, "present", true);
});

it("stops at three rounds of a changing inventory after Git prunes it", {
  timeout: 30000,
}, async () => {
  // Now 032-427's case: the same row, labelled from the store instead.
  const { stderr, gone } = await changedBeforeStop("git -C 'work tree' worktree prune", true);
  expect(stderr).toContain(`${gone} (removed from Git)`);
  expect(stderr.match(/retrying/g)).toHaveLength(2);
  expect(stderr).toContain("daemon list changed; retry");
});
