import { runGit } from "../../core/fs/git.js";
import type { AbsolutePath } from "../../core/types/common.js";

/*
 * Spec 023 D7.1: the commit's own `env.allowlist` and the allow-listed
 * environment slice that fingerprints a commit worktree.
 */

/**
 * D7.1: the commit's own `env.allowlist`, which its daemon reads; none when it has no such config.
 * With `timeoutMs` (row 023-42, review 0.1.597 B3), a read that does not end by then rejects:
 * an allowlist not read is no empty one, whose fingerprint names another commit worktree.
 */
export async function commitAllowlist(
  root: AbsolutePath,
  commit: string,
  timeoutMs?: number,
): Promise<readonly string[]> {
  if (timeoutMs !== undefined && timeoutMs <= 0)
    throw new Error("no time left to read the commit's squeal.config.json");
  const started = performance.now();
  let text: string;
  try {
    const bound = timeoutMs === undefined ? {} : { timeoutMs };
    text = await runGit(root, ["show", `${commit}:squeal.config.json`], bound);
  } catch (error) {
    if (timeoutMs !== undefined && performance.now() - started >= timeoutMs) throw error;
    return [];
  }
  try {
    const list = (JSON.parse(text) as { env?: { allowlist?: unknown } }).env?.allowlist;
    return Array.isArray(list) ? list.filter((name) => typeof name === "string") : [];
  } catch {
    return [];
  }
}

/** The allow-listed variables `env` sets: what a daemon puts in its environment hash. */
export function environmentOf(
  allowlist: readonly string[],
  env: NodeJS.ProcessEnv,
): Record<string, string> {
  const out: Record<string, string> = {};
  for (const name of allowlist) {
    const value = env[name];
    if (value !== undefined) out[name] = value;
  }
  return out;
}
