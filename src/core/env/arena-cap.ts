/*
 * Spec 025 D26 (row 025-63): on Linux the daemon and the code store process
 * start with glibc's malloc pools capped at two, `MALLOC_ARENA_MAX=2`, so
 * their worker threads and libuv's pool share two arenas instead of one
 * each. glibc reads the setting once, as the process starts, so it is in
 * the environment the process is spawned with, marked by
 * `SQUEAL_ARENA_CAP=1`. Each process takes both out of its own environment
 * first thing (`dropArenaCap`): everything it starts from then on (test
 * runners, lint, the code gate, installs, a successor daemon's spawn) sees
 * the caller's environment as it was. A user's own `MALLOC_ARENA_MAX`, or an
 * `arena_max` in `GLIBC_TUNABLES`, is left as it is and no cap is added.
 */

/** glibc's switch for the number of malloc arenas. */
export const ARENA_MAX = "MALLOC_ARENA_MAX";
/** `"1"` when Squeal's spawn set `ARENA_MAX`, not the user. */
export const ARENA_CAP = "SQUEAL_ARENA_CAP";
/** The arenas a capped process shares. */
const CAPPED_ARENAS = "2";

/** True when the user chose the arena count: `MALLOC_ARENA_MAX`, or glibc's tunable for it. */
function userArenas(env: NodeJS.ProcessEnv): boolean {
  return env[ARENA_MAX] !== undefined || /glibc\.malloc\.arena_max=/.test(env.GLIBC_TUNABLES ?? "");
}

/**
 * The environment to spawn Squeal's own daemon or store process with: on
 * Linux, with no arena count of the user's, a copy of `env` with
 * `MALLOC_ARENA_MAX=2` and `SQUEAL_ARENA_CAP=1`; else `env` itself.
 */
export function withArenaCap(
  env: NodeJS.ProcessEnv,
  platform: NodeJS.Platform = process.platform,
): NodeJS.ProcessEnv {
  if (platform !== "linux" || userArenas(env)) return env;
  return { ...env, [ARENA_MAX]: CAPPED_ARENAS, [ARENA_CAP]: "1" };
}

/**
 * Takes the cap `withArenaCap` set out of `env` in place, so nothing this
 * process starts inherits it. glibc read it at the start; this process
 * keeps its two arenas. Without the mark, `MALLOC_ARENA_MAX` is the user's
 * and stays.
 */
export function dropArenaCap(env: NodeJS.ProcessEnv = process.env): void {
  if (env[ARENA_CAP] !== "1") return;
  Reflect.deleteProperty(env, ARENA_MAX);
  Reflect.deleteProperty(env, ARENA_CAP);
}
