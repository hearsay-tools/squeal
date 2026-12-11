import { SETTLED_VARIABLE } from "../../src/core/ci/certify.js";

/**
 * `env` for a `squeal ci record` whose fixtures are written just before the
 * command: each read counts as settled (`SETTLED_VARIABLE`), so a read is
 * certified when its file is as it was at the end. `test/ci/certify.test.ts`
 * holds the settled rule itself (row 018-107).
 */
export function settled(env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  return { ...env, [SETTLED_VARIABLE]: "-Infinity" };
}
