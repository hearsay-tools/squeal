import { execFileSync } from "node:child_process";

// The oracle needs Vitest's isolated module graph to substitute the shared decisions.
if (import.meta.main) {
  execFileSync("pnpm", ["exec", "vitest", "run", "test/contracts/hooks-shell/shell.test.ts"], {
    env: { ...process.env, SQUEAL_GENERATE_HOOKS_SHELL: "1" },
    stdio: "inherit",
  });
}
