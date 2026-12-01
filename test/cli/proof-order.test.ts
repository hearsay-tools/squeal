import { describe, expect, it } from "vitest";
import { linkInstall } from "../commit/at-keys-fixture.js";
import {
  KEY_A,
  mockDaemons,
  proofRepo,
  putClosure,
  putKeyRow,
  TEST,
} from "./commit-side-pins-kit.js";
import { prove } from "./proof-kit.js";
import { clean } from "./status-at-kit.js";

/*
 * Row 023-106 (spec 023, D5.7 (b) and D7.6): pin that `squeal proof` asks
 * the commit daemon for the green side before it makes the red side's
 * temporary checkout.
 */

describe("squeal proof step order (row 023-106, D5.7)", { timeout: 120_000 }, () => {
  it("asks the commit daemon for the green side before the red side's checkout (D5.7 b)", async () => {
    const repo = proofRepo();
    try {
      const log: string[] = [];
      const { tree, ports } = mockDaemons(repo.f, { onAsk: () => log.push("green ask") });
      putKeyRow(repo.f, tree, TEST, KEY_A);
      putClosure(repo.f, tree, TEST, ["src/a.ts", TEST.path]);
      const link = linkInstall().install;
      const install: typeof link = async (...at) => {
        log.push("red checkout");
        return link(...at);
      };
      const res = await prove(
        repo.f,
        { files: [TEST.path], base: repo.base },
        { cacheRoot: repo.f.cacheRoot, install, daemons: ports },
      );
      expect(log, res.why).toEqual(["green ask", "red checkout"]);
    } finally {
      clean(repo.f);
    }
  });
});
