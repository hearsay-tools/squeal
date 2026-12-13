import { execFileSync } from "node:child_process";

export const GOLDEN = new URL("./cases.jsonl", import.meta.url);
// The oracle needs Vitest's isolated module graph to substitute the shared decisions.
if (import.meta.main) {
  execFileSync("pnpm", ["exec", "vitest", "run", "test/contracts/hooks-shell/shell.test.ts"], {
    cwd: new URL("../../../", import.meta.url),
    env: { ...process.env, SQUEAL_GENERATE_HOOKS_SHELL: "1" },
    stdio: "inherit",
  });
}
