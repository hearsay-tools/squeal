import { execFile, execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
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
  function session(cwd: string, owner = randomUUID()) {
    const queue = async (...args: string[]) => {
      const { stdout } = await run(process.execPath, [script, ...args], {
        cwd,
        env: { ...env, HSQ_TASK_ID: owner },
      });
      return JSON.parse(stdout);
    };
    return { owner, queue };
  }
  return { root, git, sha, session, a: session(root), b: session(linked) };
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
