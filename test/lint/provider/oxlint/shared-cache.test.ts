import { execFileSync } from "node:child_process";
import { dirname } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";

/*
 * Spec 025 D19, review 0.1.788 B2: the real oxlint provider's default config
 * cache (spec 026 D3) keeps its entries in `lint.sqlite` through the lint
 * passes' one connection, so the daemon's idle release shrinks every
 * lint.sqlite connection it holds, and a retired or closed pass leaves none
 * open. The test sees each connection through a recording `DatabaseSync`.
 */

interface Made {
  readonly path: string;
  readonly ran: string[];
  readonly db: { readonly isOpen: boolean };
}
const made = vi.hoisted(() => [] as Made[]);
vi.mock("node:sqlite", async (original) => {
  const sqlite = await original<typeof import("node:sqlite")>();
  class Recorded extends sqlite.DatabaseSync {
    readonly ran: string[] = [];
    constructor(...args: ConstructorParameters<typeof sqlite.DatabaseSync>) {
      super(...args);
      made.push({ path: String(args[0]), ran: this.ran, db: this });
    }
    override exec(sql: string): void {
      this.ran.push(sql);
      super.exec(sql);
    }
  }
  return { ...sqlite, DatabaseSync: Recorded };
});

import { shareLintStore } from "../../../../src/core/lint/pass/shared-store.js";
import { oxlintProvider } from "../../../../src/core/lint/provider/oxlint/provider.js";
import { lintStorePath } from "../../../../src/core/lint/store/open.js";
import { Connection } from "../../../../src/core/store/connection.js";
import { HeldConnections } from "../../../../src/core/store/held.js";
import type { AbsolutePath } from "../../../../src/core/types/common.js";
import type { Policy } from "../../../../src/core/types/policy.js";
import { LINT_ON } from "../../helpers.js";
import { project } from "../../oxlint/helpers.js";
import { lintPass, lintTree, storeOf } from "../../pass/helpers.js";

const OXLINT_ON: Policy = { ...LINT_ON, lint: { ...LINT_ON.lint, tools: ["oxlint"] } };
const ESLINT_ONLY: Policy = { ...LINT_ON, lint: { ...LINT_ON.lint, tools: ["eslint"] } };

const passes: { close(): Promise<void> }[] = [];
afterEach(async () => {
  for (const pass of passes.splice(0)) await pass.close();
});

describe("oxlint's default cache over the lint passes' connection (025 D19, review 0.1.788 B2)", () => {
  it("keeps its entry through the one connection the idle release shrinks; a retired pass leaves none open", async () => {
    const tree = lintTree()
      .write(".oxlintrc.json", `${JSON.stringify({ rules: { "no-debugger": "error" } })}\n`)
      .write("src/a.js", "export const a = 1;\n");
    project({}, tree.root);
    // A real repository whose common dir is the tree's, so the old default backing found this
    // lint.sqlite through `git rev-parse` and opened a second connection to it.
    execFileSync("git", ["init", "-q", dirname(tree.commonDir)], {
      env: { PATH: process.env.PATH },
    });
    tree.revise();
    const path = lintStorePath(tree.commonDir);
    const open = () => made.filter((m) => m.db.isOpen && m.path === path);
    const held = new HeldConnections();
    const share = shareLintStore({ connection: (db) => new Connection(held.hold(db)) });
    let policy = OXLINT_ON;
    // The real provider with its default cache, as `squeal daemon` makes it.
    const provider = oxlintProvider({
      root: tree.root as AbsolutePath,
      env: { PATH: process.env.PATH },
    });
    const run = lintPass(tree, provider, { tool: "oxlint", share, policy: () => policy });
    passes.push(run.pass);
    run.pass.nudge();
    await run.pass.idle();
    expect(run.errors).toEqual([]);

    expect(open()).toHaveLength(1);
    expect(held.shrink()).toEqual({ shrunk: 1, inTransaction: 0 });
    const [only] = open();
    expect(only?.ran.filter((sql) => sql === "PRAGMA shrink_memory")).toHaveLength(1);

    // D11: oxlint leaves `lint.tools`: the pass retires it and closes its provider and store.
    policy = ESLINT_ONLY;
    run.pass.nudge();
    await run.pass.idle();
    expect(open()).toHaveLength(0);

    const store = storeOf(tree);
    expect(store.meta.get(`oxlint.cache:${tree.root}`)).toEqual(expect.stringContaining('"key"'));
  });
});
