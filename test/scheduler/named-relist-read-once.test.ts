import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { SLOW } from "./cleanup.js";
import { createRepo, openRepoStore } from "./repo.js";
import { openHarness } from "./vitest-harness.js";

/*
 * Review 0.1.767 B2 (row 011-493, 011 C4 case 2): a named request asks the
 * runner after a test file its listing may lack, and nothing on disk
 * changed. It never replaces the Vitest instance, also for a file the
 * instance read once when it started (`sortTouched`: a `package.json`, a
 * `tsconfig*.json`, an `.env*` file). A touch from the disk still does.
 *
 * Fixture `barrel`, whose config appends to a marker outside the worktree
 * each time an instance loads it.
 */

const READ_ONCE = ["package.json", "tsconfig.json", ".env.local"];

async function counted() {
  const repo = createRepo("barrel");
  const marker = join(repo.commonDir, "config-loads");
  writeFileSync(marker, "");
  writeFileSync(
    join(repo.main, "vitest.config.ts"),
    `import { appendFileSync } from "node:fs";\nimport { defineConfig } from "vitest/config";\n\nappendFileSync(${JSON.stringify(marker)}, "x");\n\nexport default defineConfig({\n  test: { include: ["test/**/*.test.ts"], testTimeout: 60_000 },\n});\n`,
  );
  writeFileSync(join(repo.main, "tsconfig.json"), "{}\n");
  writeFileSync(join(repo.main, ".env.local"), "A=1\n");
  const store = openRepoStore(repo.commonDir);
  const h = await openHarness(repo.main, store, repo.commonDir, { tierSize: 1 });
  await h.scheduler.start();
  await h.quiet();
  return { h, loads: () => readFileSync(marker, "utf8").length };
}

describe("review 0.1.767 B2: a named request for a file the instance read once", SLOW, () => {
  it("keeps the instance on a named wait and a narrow run; a disk touch still replaces it", async () => {
    const { h, loads } = await counted();
    const readers = h.scheduler.readers;
    if (readers === undefined) throw new Error("the scheduler answers no named wait");
    const before = loads();
    expect(before).toBeGreaterThan(0);

    await readers.call(h.scheduler, READ_ONCE, "wait");
    await h.quiet();
    expect(loads()).toBe(before);

    await h.scheduler.requestGroupPaths?.("tests", READ_ONCE);
    await h.quiet();
    expect(loads()).toBe(before);

    // The control: the same file touched on disk, its bytes as they were, is heard as before.
    h.write("package.json", readFileSync(join(h.root, "package.json"), "utf8"));
    await h.batch("package.json");
    await h.quiet();
    expect(loads()).toBeGreaterThan(before);
  });
});
