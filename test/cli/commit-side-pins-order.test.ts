import { describe, expect, it } from "vitest";
import { idOf } from "../../src/cli/commit-daemon/worktree-id.js";
import { linkInstall } from "../commit/at-keys-fixture.js";
import {
  atOf,
  KEY_A,
  mockDaemons,
  OTHER,
  proofRepo,
  putClosure,
  putKeyRow,
  putResult,
  runDaemon,
  seedRedFailure,
  TEST,
  twoCommitRepo,
} from "./commit-side-pins-kit.js";
import { prove } from "./proof-kit.js";
import { testOf, withStore } from "./status-at-kit.js";

/*
 * Row 023-95 (spec 023, card 3): pins of rule-precedence order in today's
 * readers (`status-at-commit-rows.ts:127-133`, `proof-green-run.ts:143-145`):
 * - O1 (status): a file with a row keeps its result or unkeyed state
 *   whatever the setup says (only `changed` overrides every file).
 * - O2 (status and proof): the daemon's refusal precedes a missing row and
 *   a `key: null` row.
 */

describe("commit-side rule-order pins O1 and O2 (row 023-95)", () => {
  it("O1a status: row keeps pass when commitAsk is refused; unlisted file reads refusal", async () => {
    const repo = twoCommitRepo({ [OTHER.path]: testOf("a", 2) });
    const { tree, ports } = mockDaemons(repo.f, {
      commitAsk: async () => "commit daemon busy",
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree) });

    const res = await runDaemon(repo, ports, { paths: [TEST.path, OTHER.path] });
    expect(atOf(res.out, TEST.path), res.err).toMatchObject({
      state: "pass",
      key: KEY_A,
      origin: { kind: "commit" },
    });
    expect(atOf(res.out, OTHER.path), res.err).toEqual({
      state: "not determined",
      reason: "commit daemon busy",
    });
  });

  it("O1b status: row keeps pass when setup failed; unlisted file reads not run (setup)", async () => {
    const repo = twoCommitRepo({ [OTHER.path]: testOf("a", 2) });
    const { tree, ports } = mockDaemons(repo.f, {
      setup: { phase: "failed", text: "install: exit 1" },
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree) });

    const res = await runDaemon(repo, ports, { paths: [TEST.path, OTHER.path] });
    expect(atOf(res.out, TEST.path), res.err).toMatchObject({
      state: "pass",
      key: KEY_A,
      origin: { kind: "commit" },
    });
    expect(atOf(res.out, OTHER.path), res.err).toEqual({
      state: "not run",
      reason: "setup",
      setup: "install: exit 1",
    });
  });

  it("O1c status: row keeps pass when setup is install; unlisted file reads setting up", async () => {
    const repo = twoCommitRepo({ [OTHER.path]: testOf("a", 2) });
    const { tree, ports } = mockDaemons(repo.f, {
      setup: { phase: "install" },
      askPhase: "waiting",
    });
    putKeyRow(repo.f, tree, TEST, KEY_A);
    putResult(repo.f, TEST, KEY_A, { worktreeId: idOf(tree) });

    const res = await runDaemon(repo, ports, { paths: [TEST.path, OTHER.path], waitMs: 0 });
    expect(atOf(res.out, TEST.path), res.err).toMatchObject({
      state: "pass",
      key: KEY_A,
      origin: { kind: "commit" },
    });
    expect(atOf(res.out, OTHER.path), res.err).toEqual({
      state: "no result",
      key: "",
      pending: "setting up",
    });
  });

  it("O1d status: unkeyed row keeps 'its commit daemon could not key it' when setup failed", async () => {
    const repo = twoCommitRepo();
    const { tree, ports } = mockDaemons(repo.f, {
      setup: { phase: "failed", text: "install: exit 1" },
    });
    putKeyRow(repo.f, tree, TEST, null);

    const res = await runDaemon(repo, ports, { paths: [TEST.path] });
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not determined",
      reason: "its commit daemon could not key it",
    });
  });

  it("O2 status: daemon refusal precedes absent row and key: null", async () => {
    const repo = twoCommitRepo({ [OTHER.path]: testOf("a", 2) });
    const { tree, ports } = mockDaemons(repo.f, {
      select: () => [],
      refused: [
        { ref: TEST, reason: "needs src/gen-absent.ts" },
        { ref: OTHER, reason: "needs src/gen-unkeyed.ts" },
      ],
    });
    // TEST has no row in the store; OTHER has a row with key: null.
    putKeyRow(repo.f, tree, OTHER, null);

    const res = await runDaemon(repo, ports, { paths: [TEST.path, OTHER.path] });
    expect(atOf(res.out, TEST.path), res.err).toEqual({
      state: "not comparable",
      reason: "needs src/gen-absent.ts",
    });
    expect(atOf(res.out, OTHER.path), res.err).toEqual({
      state: "not comparable",
      reason: "needs src/gen-unkeyed.ts",
    });
  });

  it("O2 proof: daemon refusal precedes absent row and key: null", async () => {
    // Case 1: row removed after keying / ask, while ask lists it under refused.
    const repoAbsent = proofRepo();
    await seedRedFailure(repoAbsent.f, repoAbsent.base, repoAbsent.head, TEST, true);
    const absent = mockDaemons(repoAbsent.f, {
      select: () => [],
      refused: [{ ref: TEST, reason: "needs src/gen-absent.ts" }],
      onAsk: (t) => withStore(repoAbsent.f, (s) => s.testFileKeys.remove(idOf(t), [TEST])),
    });
    putKeyRow(repoAbsent.f, absent.tree, TEST, KEY_A);
    putClosure(repoAbsent.f, absent.tree, TEST, ["src/a.ts", TEST.path]);

    const resAbsent = await prove(
      repoAbsent.f,
      { files: [TEST.path], base: repoAbsent.base },
      { cacheRoot: repoAbsent.f.cacheRoot, install: linkInstall().install, daemons: absent.ports },
    );
    expect(resAbsent.files[0]?.green, resAbsent.why).toMatchObject({
      end: "unknown",
      reason: "needs src/gen-absent.ts",
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });

    // Case 2: row becomes key: null after keying / ask, while ask lists it under refused.
    const repoUnkeyed = proofRepo();
    await seedRedFailure(repoUnkeyed.f, repoUnkeyed.base, repoUnkeyed.head, TEST, true);
    const unkeyed = mockDaemons(repoUnkeyed.f, {
      select: () => [],
      refused: [{ ref: TEST, reason: "needs src/gen-unkeyed.ts" }],
      onAsk: (t) => putKeyRow(repoUnkeyed.f, t, TEST, null),
    });
    putKeyRow(repoUnkeyed.f, unkeyed.tree, TEST, KEY_A);
    putClosure(repoUnkeyed.f, unkeyed.tree, TEST, ["src/a.ts", TEST.path]);

    const resUnkeyed = await prove(
      repoUnkeyed.f,
      { files: [TEST.path], base: repoUnkeyed.base },
      {
        cacheRoot: repoUnkeyed.f.cacheRoot,
        install: linkInstall().install,
        daemons: unkeyed.ports,
      },
    );
    expect(resUnkeyed.files[0]?.green, resUnkeyed.why).toMatchObject({
      end: "unknown",
      reason: "needs src/gen-unkeyed.ts",
      from: null,
      stored: false,
      notStored: null,
      runs: 0,
    });
  });
});
