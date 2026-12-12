import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { KEY_FORMAT_VERSION } from "../../../src/core/keys/key-format.js";
import { writeSquealMismatch } from "../../../src/core/shared/refused.js";
import { SLOW_POLICY, seed } from "../../status/slow-tier-seed.js";
import { adopt, bundle, here, imported } from "../status-sections/imports-fixture.js";
import { WORKTREE } from "../store/fixture.js";
import type { CliCase } from "./cases.js";

/** An older Node-only mismatch, then the import that decides whether D19 runs. */
export function sharedRecipe(
  newest: "same" | "mixed" | "node-only",
  pin?: string,
  policy: object = {},
): () => string {
  return () => {
    const { repo, store } = seed({ ...SLOW_POLICY, shared: { ref: "refs/squeal" }, ...policy });
    if (pin !== undefined) writeFileSync(join(repo.main, ".node-version"), pin);
    here(store);
    imported(store, bundle({ ci: { nodeVersion: "v26.13.0" } }), "imp", 5);
    const ci =
      newest === "same"
        ? {}
        : {
            nodeVersion: "v22.19.0",
            ...(newest === "mixed" ? { platform: "darwin" } : {}),
          };
    imported(store, bundle({ ci, ciHash: "env-ci-2" }), "imp2", 6);
    adopt(store);
    // Check key order and both messages together, including the two Node-only imports.
    if (newest === "node-only") {
      writeSquealMismatch(store, repo.mainId, {
        ci: { version: "0.0.1", keyFormat: KEY_FORMAT_VERSION + 1 },
        here: { version: "0.0.0", keyFormat: KEY_FORMAT_VERSION },
        commit: "b".repeat(40),
        at: 7,
      });
    }
    store.close();
    rehome(join(repo.commonDir, "squeal", "store.sqlite"), WORKTREE, repo.mainId);
    return repo.main;
  };
}

/** Every `worktree_id` column's `from` set to `to`. */
function rehome(path: string, from: string, to: string): void {
  const db = new DatabaseSync(path);
  const tables = db.prepare("SELECT name FROM sqlite_schema WHERE type = 'table'").all() as {
    name: string;
  }[];
  for (const { name } of tables) {
    const columns = db.prepare(`PRAGMA table_info("${name}")`).all() as { name: string }[];
    if (columns.some((c) => c.name === "worktree_id")) {
      db.prepare(`UPDATE "${name}" SET worktree_id = ? WHERE worktree_id = ?`).run(to, from);
    }
  }
  db.close();
}

/** Give both processes the same isolated manager directories and no Node on PATH. */
export function managerPin(
  version: string,
  installed: boolean,
): Pick<CliCase, "recipe" | "env" | "ownProcess"> {
  const env: Record<string, string> = { PATH: "" };
  return {
    env,
    ownProcess: true,
    recipe() {
      const root = sharedRecipe("node-only", `v${version} # exact`)();
      for (const name of [
        "NVM_DIR",
        "FNM_DIR",
        "VOLTA_HOME",
        "ASDF_DATA_DIR",
        "MISE_DATA_DIR",
        "N_PREFIX",
      ]) {
        env[name] = root;
      }
      if (installed) {
        const dir = join(root, "versions", "node", `v${version}`, "bin");
        mkdirSync(dir, { recursive: true });
        writeFileSync(join(dir, "node"), `#!/bin/sh\necho v${version}\n`, { mode: 0o755 });
      }
      return root;
    },
  };
}
