import { execFileSync } from "node:child_process";

export const GOLDEN = new URL("./vectors.jsonl", import.meta.url);
// squealRepo uses Vitest's disposable fixture cleanup.
if (import.meta.main) {
  execFileSync("pnpm", ["exec", "vitest", "run", "test/contracts/hooks-before/before.test.ts"], {
    cwd: new URL("../../../", import.meta.url),
    env: { ...process.env, SQUEAL_GENERATE_HOOKS_BEFORE: "1" },
    stdio: "inherit",
  });
}
