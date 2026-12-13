import { execFile, execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { expect, onTestFinished, test } from "vitest";
import { landingRef as ref } from "../scripts/landing-queue.js";

const run = promisify(execFile);
const script = fileURLToPath(new URL("../scripts/landing-queue.ts", import.meta.url));

function fixture() {
  const root = mkdtempSync(join(tmpdir(), "landing-queue-"));
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const env = {
    PATH: process.env.PATH,
    HOME: root,
    GIT_CONFIG_NOSYSTEM: "1",
    GIT_AUTHOR_NAME: "Test",
    GIT_AUTHOR_EMAIL: "test@example.org",
    GIT_COMMITTER_NAME: "Test",
    GIT_COMMITTER_EMAIL: "test@example.org",
  };
  const git = (...args: string[]) =>
    execFileSync("git", args, { cwd: root, env, encoding: "utf8" }).trim();
  git("init", "-q");
  git("commit", "-qm", "candidate", "--allow-empty");
  const sha = git("rev-parse", "HEAD");
  const linked = join(root, "linked");
  git("worktree", "add", "-q", "--detach", linked);
  function session(cwd: string, owner: string = randomUUID(), extra: NodeJS.ProcessEnv = {}) {
    const queue = async (...args: string[]) => {
      const { stdout } = await run(process.execPath, [script, ...args], {
        cwd,
        env: { ...env, HSQ_TASK_ID: owner, ...extra },
      });
      return JSON.parse(stdout);
    };
    return { owner, queue };
  }
  function blob(contents: string) {
    return execFileSync("git", ["hash-object", "-w", "--stdin"], {
      cwd: root,
      env,
      input: contents,
      encoding: "utf8",
    }).trim();
  }
  return { root, git, sha, session, blob, a: session(root), b: session(linked) };
}

test("linked worktrees race to join once per session and hand off in commit order", async () => {
  const { a, b, sha, git } = fixture();
  const [first, second, retry] = await Promise.all([
    a.queue("join", sha),
    b.queue("join", sha),
    a.queue("join", sha),
  ]);
  expect(retry.mine).toEqual(first.mine);
  const [leader, follower] = first.position === 1 ? [a, b] : [b, a];
  const [head, next] = first.position === 1 ? [first.mine, second.mine] : [second.mine, first.mine];
  expect(head).toEqual({ owner: leader.owner, ticket: expect.any(String), sha });
  expect(next).toEqual({ owner: follower.owner, ticket: expect.any(String), sha });
  const before = git("rev-parse", ref);
  expect(await follower.queue("join", sha)).toMatchObject({
    queue: [head, next],
    head,
    predecessor: head,
    position: 2,
  });
  expect(git("rev-parse", ref)).toBe(before);
  await expect(follower.queue("check", next.ticket, sha)).rejects.toThrow();
  await leader.queue("check", head.ticket, sha);
  expect(await leader.queue("withdraw", head.ticket, sha)).toMatchObject({
    next,
    head: next,
    queue: [next],
  });
  await follower.queue("check", next.ticket, sha);
});

test("cancellation restores the same FIFO but never the same CAS value", async () => {
  const { a, b, git, sha } = fixture();
  const { mine } = await a.queue("join", sha);
  const before = git("rev-parse", ref);
  const { mine: waiting } = await b.queue("join", sha);
  expect(await b.queue("withdraw", waiting.ticket, sha)).toMatchObject({
    queue: [mine],
    next: null,
  });
  expect(git("rev-parse", ref)).not.toBe(before);
  // The writer lost its response. A retry can't remove anyone else, even a new ticket for the same SHA.
  await expect(b.queue("withdraw", waiting.ticket, sha)).rejects.toThrow(/No matching/);
  const { mine: fresh } = await b.queue("join", sha);
  expect(fresh.ticket).not.toBe(waiting.ticket);
  await expect(b.queue("withdraw", waiting.ticket, sha)).rejects.toThrow(/No matching/);
  await expect(a.queue("recover", b.owner, waiting.ticket, sha, "--confirm")).rejects.toThrow(
    /No matching/,
  );
  expect((await b.queue("status")).queue).toEqual([mine, fresh]);
});

test("no takeover without explicit confirmation of the exact stale owner, ticket and SHA", async () => {
  const { a, b, git, sha } = fixture();
  const {
    mine: { ticket },
  } = await a.queue("join", sha);
  const { mine } = await b.queue("join", sha);
  const before = git("rev-parse", ref);
  for (const args of [
    ["withdraw", ticket, sha],
    ["check", ticket, sha],
    ["recover", a.owner, ticket, sha],
    ["recover", b.owner, ticket, sha, "--confirm"],
    ["recover", a.owner, mine.ticket, sha, "--confirm"],
    ["recover", a.owner, ticket, "a".repeat(40), "--confirm"],
    ["recover", a.owner, ticket, sha, "--timeout"],
  ])
    await expect(b.queue(...args)).rejects.toThrow(/landing-queue:/);
  expect(git("rev-parse", ref)).toBe(before);
  const recover = ["recover", a.owner, ticket, sha, "--confirm"];
  expect(await b.queue(...recover)).toMatchObject({ head: mine, next: mine, position: 1 });
  await expect(b.queue(...recover)).rejects.toThrow(/No matching/);
  await b.queue("check", mine.ticket, sha);
});

test("checks require a stable HEAD and Squawk identity; a moved candidate must rejoin", async () => {
  const { a, b, git, sha, root, session } = fixture();
  await expect(session(root, "").queue("join", sha)).rejects.toThrow(/Squawk/);
  await expect(session(root, a.owner, { CEZ_TASK_ID: b.owner }).queue("join", sha)).rejects.toThrow(
    /Squawk/,
  );
  await expect(a.queue("join", sha.slice(0, 8))).rejects.toThrow(/HEAD/);
  const {
    mine: { ticket },
  } = await a.queue("join", sha);
  git("commit", "-qm", "moved", "--allow-empty");
  const changed = git("rev-parse", "HEAD");
  await expect(a.queue("check", ticket, sha)).rejects.toThrow(/HEAD/);
  await expect(a.queue("check", ticket, changed)).rejects.toThrow(/No matching/);
  await expect(a.queue("withdraw", ticket, changed)).rejects.toThrow(/No matching/);
  await expect(a.queue("join", changed)).rejects.toThrow(/Withdraw/);
  await a.queue("withdraw", ticket, sha);
  expect((await a.queue("join", changed)).head.sha).toBe(changed);
});

test("ignores replacement blobs even if they present another owner as first", async () => {
  const { a, b, git, sha, blob } = fixture();
  const { mine: head } = await a.queue("join", sha);
  const { mine: next } = await b.queue("join", sha);
  const state = JSON.parse(git("cat-file", "blob", ref));
  const fake = blob(JSON.stringify({ ...state, queue: [next, head] }));
  git("replace", git("rev-parse", ref), fake);
  expect(JSON.parse(git("cat-file", "blob", ref)).queue[0]).toEqual(next);
  await expect(b.queue("check", next.ticket, sha)).rejects.toThrow(/Waiting/);
  await a.queue("check", head.ticket, sha);
});

test("refuses malformed or ambiguous state without overwriting it", async () => {
  const { a, b, git, sha, blob } = fixture();
  const { mine } = await a.queue("join", sha);
  const state = JSON.parse(git("cat-file", "blob", ref));
  const other = { ...mine, owner: b.owner, ticket: randomUUID() };
  for (const queue of [
    [mine, { ...other, owner: a.owner }],
    [mine, { ...other, ticket: mine.ticket }],
    [{ ...mine, ticket: [mine.ticket] }],
    [{ ...mine, owner: [mine.owner] }],
    [{ ...mine, sha: "0".repeat(40) }],
    [{ ...mine, sha: sha.slice(0, 8) }],
  ]) {
    const bad = blob(JSON.stringify({ ...state, queue }));
    git("update-ref", ref, bad);
    await expect(b.queue("join", sha)).rejects.toThrow(/Malformed/);
    expect(git("rev-parse", ref)).toBe(bad);
  }
  const duplicateKey = blob(JSON.stringify(state).replace("{", '{"queue":[],'));
  git("update-ref", ref, duplicateKey);
  await expect(a.queue("check", mine.ticket, sha)).rejects.toThrow(/Malformed/);
});

test("broken, dangling and symbolic refs never count as an empty or writable queue", async () => {
  const { a, b, git, sha, root } = fixture();
  const { mine } = await a.queue("join", sha);
  const target = "refs/hsq-local/other";
  const before = git("rev-parse", ref);
  git("symbolic-ref", ref, target);
  await expect(b.queue("join", sha)).rejects.toThrow(/direct ref/);
  git("update-ref", target, before);
  await expect(a.queue("withdraw", mine.ticket, sha)).rejects.toThrow(/direct ref/);
  expect(git("rev-parse", target)).toBe(before);
  writeFileSync(join(root, ".git", ref), "not a hash\n");
  await expect(b.queue("join", sha)).rejects.toThrow(/landing-queue:/);
});

test("a lost update-ref response leaves one recoverable ticket, never a skipped turn", async () => {
  const { root, git, sha, session, a, b } = fixture();
  // Simulate interruption immediately after the durable write, before the CLI can acknowledge it.
  writeFileSync(
    join(root, "git"),
    `#!/bin/sh
PATH="$ORIGINAL_PATH"
case " $* " in
  *' update-ref '*) git "$@" || exit $?; echo interrupted >&2; exit 1;;
  *) exec git "$@";;
esac
`,
    { mode: 0o755 },
  );
  const interrupted = session(root, a.owner, {
    PATH: `${root}:${process.env.PATH}`,
    ORIGINAL_PATH: process.env.PATH,
  });
  await expect(interrupted.queue("join", sha)).rejects.toThrow(/interrupted/);
  const before = git("rev-parse", ref);
  const { mine } = await a.queue("join", sha);
  expect(git("rev-parse", ref)).toBe(before);
  const { mine: next } = await b.queue("join", sha);
  await expect(interrupted.queue("withdraw", mine.ticket, sha)).rejects.toThrow(/interrupted/);
  await expect(a.queue("withdraw", mine.ticket, sha)).rejects.toThrow(/No matching/);
  expect((await b.queue("status")).queue).toEqual([next]);
});

test("rejects Git environment overrides that redirect local ownership or writes", async () => {
  const { root, session, sha } = fixture();
  const redirected = session(root, randomUUID(), { GIT_DIR: join(root, ".git") });
  await expect(redirected.queue("join", sha)).rejects.toThrow(/GIT_DIR/);
});
