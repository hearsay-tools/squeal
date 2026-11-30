import { describe, expect, it } from "vitest";
import { keysAtCommit } from "../../src/core/commit/at-keys.js";
import { fixture, git, keying, linkInstall, ref } from "../commit/at-keys-fixture.js";
import {
  CALLER_WT,
  installChanged,
  installFailed,
  putResult,
  TEST,
  twoCommitRepo,
} from "./commit-side-pins-kit.js";
import { run, testOf } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3): command-level pins of plain `status --at`'s
 * temporary-checkout words (`status-at-commit.ts`, through the commit side
 * module since row 023-97) for wording pairs W2, W8, W9, W10, W17, W21.
 */

interface SideJson {
  readonly state: string;
  readonly key?: string;
  readonly reason?: string;
  readonly failed?: readonly string[];
}

const atOf = (out: string, path: string): SideJson | undefined =>
  (JSON.parse(out).files as { path: string; at: SideJson }[]).find((x) => x.path === path)?.at;

const EXCLUDE_OTHER =
  'import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { exclude: ["**/excluded.test.ts", "**/node_modules/**"] } });\n';
const INCLUDE_ALL =
  'import { defineConfig } from "vitest/config";\nexport default defineConfig({});\n';

describe("status --at temporary-checkout wording pins (row 023-95)", () => {
  it("W2 status (checkout): no runner lists it when file exists at commit", async () => {
    const EXCLUDED = ref("test/excluded.test.ts");
    const f = fixture({
      "squeal.config.json": "{}\n",
      "vitest.config.ts": EXCLUDE_OTHER,
      "src/a.ts": "export const value = 1;\n",
      [TEST.path]: testOf("a", 1),
      [EXCLUDED.path]: testOf("a", 1),
    });
    const base = git(f.root, "rev-parse", "HEAD").trim();
    f.commit({ "vitest.config.ts": INCLUDE_ALL });

    const res = await run(f, { commit: base, paths: [EXCLUDED.path], json: true });
    expect(atOf(res.out, EXCLUDED.path), res.err).toEqual({
      state: "not determined",
      reason: `no runner lists it at ${base.slice(0, 9)}`,
    });
  });

  it("W8 status: checkout install failure prints '<reason>: <detail>'", async () => {
    const repo = twoCommitRepo();
    const res = await run(
      repo.f,
      { commit: repo.base, paths: [TEST.path], json: true },
      { cacheRoot: repo.f.cacheRoot, install: installFailed("exit 1", "install broke") },
    );
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not determined",
      reason: "install: install: exit 1",
    });
  });

  it("W9 status (checkout): commit lacks the file reads absent", async () => {
    const NEW = ref("test/new.test.ts");
    const repo = twoCommitRepo({}, { [NEW.path]: testOf("a", 2) });
    const res = await run(repo.f, { commit: repo.base, paths: [NEW.path], json: true });
    expect(atOf(res.out, NEW.path), res.err).toEqual({ state: "absent" });
  });

  it("W10 status: keyed file in a changed checkout reads not comparable", async () => {
    const repo = twoCommitRepo();
    const res = await run(
      repo.f,
      { commit: repo.base, paths: [TEST.path], json: true },
      {
        cacheRoot: repo.f.cacheRoot,
        install: installChanged("src/a.ts", "export const value = 99;\n"),
      },
    );
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not comparable",
      reason: "install changed the checkout: src/a.ts",
    });
  });

  it("W17 status (checkout): stored failure with no stage is read as stored", async () => {
    const repo = twoCommitRepo();
    const keyed = await keysAtCommit({ ...keying(repo.f), root: repo.f.root, commit: repo.base });
    const found = [...keyed.files.values()][0];
    if (found === undefined || !("key" in found)) throw new Error("expected keyed file");
    putResult(repo.f, TEST, found.key, {
      worktreeId: CALLER_WT,
      outcome: "fail",
      withStage: false,
    });

    const res = await run(
      repo.f,
      { commit: repo.base, paths: [TEST.path], json: true },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install },
    );
    expect(atOf(res.out, TEST.path), res.err).toMatchObject({
      state: "fail",
      key: found.key,
      failed: ["value"],
    });
  });

  it("W21 status: unlisted files in a changed checkout stay absent or not determined", async () => {
    const EXCLUDED = ref("test/excluded.test.ts");
    const NEW = ref("test/new.test.ts");
    const f = fixture({
      "squeal.config.json": "{}\n",
      "vitest.config.ts": EXCLUDE_OTHER,
      "src/a.ts": "export const value = 1;\n",
      [TEST.path]: testOf("a", 1),
      [EXCLUDED.path]: testOf("a", 1),
    });
    const base = git(f.root, "rev-parse", "HEAD").trim();
    f.commit({ "vitest.config.ts": INCLUDE_ALL, [NEW.path]: testOf("a", 1) });

    const res = await run(
      f,
      { commit: base, paths: [TEST.path, EXCLUDED.path, NEW.path], json: true },
      {
        cacheRoot: f.cacheRoot,
        install: installChanged("src/a.ts", "export const value = 99;\n"),
      },
    );
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not comparable",
      reason: "install changed the checkout: src/a.ts",
    });
    expect(atOf(res.out, NEW.path), res.err).toEqual({ state: "absent" });
    expect(atOf(res.out, EXCLUDED.path), res.err).toEqual({
      state: "not determined",
      reason: `no runner lists it at ${base.slice(0, 9)}`,
    });
  });
});
