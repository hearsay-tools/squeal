import { describe, expect, it } from "vitest";
import { withSide } from "../../src/cli/proof-side.js";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { commitEntries } from "../../src/core/commit/at-keys-verify.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { testFileId } from "../../src/core/keys/reverse-index.js";
import { NO_CONDITIONS } from "../../src/core/proof/conditions.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { fixture, git, keying, link, linkInstall, ref, write } from "../commit/at-keys-fixture.js";
import {
  installChanged,
  installFailed,
  KEY_A,
  mockDaemons,
  proofRepo,
  putClosure,
  putKeyRow,
  putResult,
  seedRedFailure,
  TEST,
} from "./commit-side-pins-kit.js";
import { prove } from "./proof-kit.js";
import { RELAUNCH, testOf } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3): command-level pins of `squeal proof`'s
 * temporary-checkout words (`proof-side.ts`, `proof-run.ts`), pairs W2
 * (checkout), W8, W9, W10 (unconditioned and conditioned), W11 (checkout),
 * W17 (checkout), W19 (a checkout's failure detail), and W20 (`withSide`).
 */

const EXCLUDE_OTHER =
  'import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { exclude: ["**/excluded.test.ts", "**/node_modules/**"] } });\n';

describe("proof temporary-checkout wording pins (row 023-95)", () => {
  it("W2 proof (checkout): no runner lists it at <head>", async () => {
    const EXCLUDED = ref("test/excluded.test.ts");
    const repo = proofRepo(
      { "vitest.config.ts": EXCLUDE_OTHER },
      { [EXCLUDED.path]: testOf("a", 2) },
    );
    const res = await prove(
      repo.f,
      { files: [EXCLUDED.path], base: repo.base, repeat: 2 },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install },
    );
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: `no runner lists it at ${repo.head.slice(0, 9)}`,
    });
  });

  it("W8 proof: checkout failure prints detail without '<reason>: ' prefix", async () => {
    const repo = proofRepo();
    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base, repeat: 2 },
      { cacheRoot: repo.f.cacheRoot, install: installFailed("exit 1") },
    );
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: "install: exit 1",
    });
  });

  it("W9 proof: version lacks the file reads '<path> does not exist at <base>'", async () => {
    const NEW = ref("test/new.test.ts");
    const repo = proofRepo({}, { [NEW.path]: testOf("a", 2) });
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, NEW, KEY_A);
    putClosure(repo.f, tree, NEW, ["src/a.ts", NEW.path]);
    putResult(repo.f, NEW, KEY_A, { worktreeId: idOf(tree) });

    const res = await prove(
      repo.f,
      { files: [NEW.path], base: repo.base, case: "test" },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
    );
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: `${NEW.path} does not exist at ${repo.base}`,
    });
  });

  it("W10 proof: changed checkout runs unstored without condition, and reads unknown under condition", {
    timeout: 30_000,
  }, async () => {
    const repo = proofRepo();
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree) });

    const uncond = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      {
        cacheRoot: repo.f.cacheRoot,
        install: installChanged("src/a.ts", "export const value = 1; // changed\n"),
        daemons: ports,
      },
    );
    expect(uncond.files[0]?.red, uncond.why).toMatchObject({
      end: "fail",
      from: "run",
      stored: false,
      notStored: "install changed the checkout: src/a.ts",
      runs: 1,
    });

    const cond = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base, env: [{ name: "PROOF_PIN", value: "1" }] },
      {
        cacheRoot: repo.f.cacheRoot,
        install: installChanged("src/a.ts", "export const value = 99;\n"),
      },
    );
    expect(cond.files[0]?.red, cond.why).toMatchObject({
      end: "unknown",
      reason: "install changed the checkout: src/a.ts; the condition is not known to hold",
    });
  });

  it("W11 proof (checkout): needs a path git does not hold at red's code version", async () => {
    const GEN = ref("test/gen.test.ts");
    const f = fixture({
      "squeal.config.json": "{}\n",
      ".gitignore": "node_modules/\nsrc/gen.ts\n",
      "src/a.ts": "export const value = 1;\n",
    });
    const base = git(f.root, "rev-parse", "HEAD").trim();
    const head = f.commit({
      "src/a.ts": "export const value = 2;\n",
      [GEN.path]: testOf("gen", 2),
    });
    const { tree, ports } = mockDaemons(f);
    putKeyRow(f, tree, GEN, KEY_A);
    putClosure(f, tree, GEN, ["src/a.ts", GEN.path]);
    putResult(f, GEN, KEY_A, { worktreeId: idOf(tree) });

    const install = async (t: AbsolutePath) => {
      link(t);
      write(t, { "src/gen.ts": "export const value = 1;\n" });
      return { ok: true, command: "link", ms: 0 } as const;
    };
    const res = await prove(
      f,
      { files: [GEN.path], base, case: "source" },
      { cacheRoot: f.cacheRoot, install, daemons: ports },
    );
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: "needs src/gen.ts",
    });
    expect(head).not.toBe(base);
  });

  it("W17 proof (checkout): stored failure with no stage is not reused and runs again", {
    timeout: 30_000,
  }, async () => {
    const repo = proofRepo();
    await seedRedFailure(repo.f, repo.base, repo.head, TEST, false);
    const { tree, ports } = mockDaemons(repo.f);
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree) });

    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base },
      { cacheRoot: repo.f.cacheRoot, install: linkInstall().install, daemons: ports },
    );
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "fail",
      from: "run",
      runs: 1,
    });
  });

  // Row 026-74: a checkout's failure detail is printed as it is. No producer of that detail (git, the
  // install, `--without`) writes a not-run sentence, so proof reads none back from it.
  it("W19 proof (checkout): a failed install's detail is printed as it is", async () => {
    const repo = proofRepo();
    const outage =
      'remote cmd:lan-1 refused (degraded disk: 12 MB/s); not run here (whenLost "not-run")';
    const res = await prove(
      repo.f,
      { files: [TEST.path], base: repo.base, repeat: 2 },
      { cacheRoot: repo.f.cacheRoot, install: installFailed(outage) },
    );
    expect(res.files[0]?.red, res.why).toMatchObject({
      end: "unknown",
      reason: `install: ${outage}`,
    });
  });

  it("W20 proof (checkout): file left undecided by body reads not run (not needed)", async () => {
    // Lowest exported function (`withSide`): `proof-files.ts:84` hides `green` when `!decides && from === null`.
    const repo = proofRepo();
    const entries = await commitEntries(repo.f.root, repo.head);
    const answer = await withSide(
      {
        root: repo.f.root,
        own: worktreeIdFor(repo.f.root),
        side: { code: repo.head, tests: repo.head },
        files: [TEST],
        also: [],
        tests: entries,
        code: entries,
        named: new Set([TEST.path]),
        keying: keying(repo.f),
        relaunch: RELAUNCH,
        env: process.env,
        deadline: performance.now() + 60_000,
        forward: () => {},
        conditions: NO_CONDITIONS,
        repeat: 1,
      },
      async () => undefined,
    );
    expect(answer.files.get(testFileId(TEST))).toEqual({
      end: { end: "unknown", reason: "not run (not needed)" },
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });
  });
});
