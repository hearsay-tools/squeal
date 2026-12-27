// The project of scripts/macos-state/use.mjs: one short test for each module, no setup file.
import { put } from "./project.mjs";
export function plain(runner, files) {
  const vitest = runner === "vitest";
  const moduleText = (i, broken) => `export const v = "${broken ? "bad" : "ok"}";\n`;
  return {
    origin: "https://example.invalid/project.git",
    modulePath: (i) => `src/m${i}.mjs`,
    moduleText,
    write(root) {
      put(root, ".gitignore", "node_modules\n");
      put(root, "src/shared.mjs", 'export const shared = "ok";\n');
      put(root, "package.json", JSON.stringify({ name: "p", private: true, type: "module" }));
      for (let i = 0; i < files; i++) {
        put(root, `src/m${i}.mjs`, moduleText(i, false));
        put(root, `tests/t${i}.test.mjs`, `import { test } from "${vitest ? "vitest" : "node:test"}";\nimport { v } from "../src/m${i}.mjs";\nimport { shared } from "../src/shared.mjs";\ntest("case${i}x", () => { if (v !== "ok" || shared !== "ok") throw new Error("RED " + v + shared); });\n`);
      }
      const own = vitest ? {} : { nodeTest: [{ name: "app", include: ["tests/*.test.mjs"] }] };
      put(root, "squeal.config.json", JSON.stringify({ ...own, ...(process.env.KEEP ? { runner: { ...own.runner, hostIdleMinutes: Number(process.env.KEEP) } } : {}), baseline: { onStart: "lookup-then-run-missing" } }));
      if (vitest) put(root, "vitest.config.mjs", 'export default { test: { include: ["tests/*.test.mjs"] } };\n');
    },
  };
}
