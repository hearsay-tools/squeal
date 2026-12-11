import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { codeStorePath } from "../../../src/core/code/store/open.js";
import { codeState, fn, fnCheck, putFile } from "../../code/delivery/helpers.js";
import { seed } from "../../status/slow-tier-seed.js";
import { codeStore } from "./code-recipes.js";

/*
 * Spec 032 D7: stores `squeal code` cannot answer from, or answers from
 * without a live daemon: no main store, complexity off, no code store, a
 * code store at another schema version, a daemon that is gone.
 */

/** No `store.sqlite`: the repository's layout alone. */
export function noStoreRecipe(): string {
  const { repo, store } = seed();
  store.close();
  execFileSync("rm", ["-rf", join(repo.commonDir, "squeal")]);
  return repo.main;
}

/** `complexity.enabled` false. */
export function complexityOffRecipe(): string {
  return seed({ complexity: { enabled: false } }).repo.main;
}

/** A main store and no `code.sqlite`. */
export function codeMissingRecipe(): string {
  return seed({ complexity: { enabled: true } }).repo.main;
}

/** `code.sqlite` at `user_version` `version`; `null` leaves an empty file (version 0, no tables). */
export function codeVersionRecipe(version: number | null): () => string {
  return () => {
    const { repo } = seed({ complexity: { enabled: true } });
    const path = codeStorePath(repo.commonDir);
    if (version === null) {
      mkdirSync(join(repo.commonDir, "squeal"), { recursive: true });
      writeFileSync(path, "");
      return repo.main;
    }
    codeStore(repo).close();
    const db = new DatabaseSync(path);
    db.exec(`PRAGMA user_version = ${version}`);
    db.close();
    return repo.main;
  };
}

/**
 * No live daemon; with `hashes`, the stat cache holds a file no longer on
 * disk in a real git repository, so TypeScript's text leads with its notice.
 */
export function deadDaemonRecipe(hashes: boolean): () => string {
  return () => {
    const { repo, store } = seed({ complexity: { enabled: true } }, { alive: false });
    if (hashes) {
      execFileSync("git", ["init", "-q"], { cwd: repo.main });
      store.fileHashes.upsertMany(repo.mainId, [
        { path: "src/gone.ts", mtimeMs: 1, ctimeMs: 1, size: 3, inode: 7, hash: "a".repeat(40) },
      ]);
    }
    const code = codeStore(repo);
    putFile(code, repo.mainId, "src/a.ts", [fn("hot", 25, 3)]);
    code.states.upsertMany([
      codeState(repo.mainId, fnCheck("hot", "src/a.ts"), 25, { revision: 2 }),
    ]);
    code.close();
    return repo.main;
  };
}
