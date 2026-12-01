import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { bridgeDeps, opencodeCommand, prompt } from "../../../src/harness/opencode/bridge.js";
import type { OcConsumer } from "../../../src/harness/opencode/protocol.js";
import { HandOff } from "../../../src/harness/shared/hand-off.js";
import { PRIMER_OPENING } from "../../../src/harness/shared/primer.js";
import { fakeRepo } from "../../status/helpers.js";
import { outsideGit } from "../bundle-helpers.js";
import { type ServedWrites, serveWrites } from "../daemon-writes-helpers.js";
import { SESSION, type SquealRepo, squealRepo } from "../helpers.js";

/*
 * Row 011-470 (P5): OpenCode `prompt` (`src/harness/opencode/bridge.ts`) on an
 * unregistered consumer with a daemon serving writes, outside Git, and in a
 * repository with no store.
 */

const BUNDLE = new URL("file:///pkg/dist/hooks/prompt.mjs");
const COMMAND = opencodeCommand("/pkg/dist/cli/squeal.mjs");
const ocDeps = (handOff?: HandOff) => ({
  ...bridgeDeps(BUNDLE, { worktree: "/", pid: process.pid }),
  env: {},
  ensureDaemon: async () => "alive" as const,
  ...(handOff === undefined ? {} : { handOff }),
});

const ROOT: OcConsumer = { sessionId: SESSION };
const about = (r: SquealRepo | string) => ({
  consumer: ROOT,
  worktree: typeof r === "string" ? r : r.root,
  pid: process.pid,
});

const served: ServedWrites[] = [];
afterEach(async () => {
  for (const daemon of served.splice(0)) {
    daemon.release();
    await daemon.close();
  }
});

describe("OpenCode prompt registration and store opens (P5)", () => {
  it("first prompt on an unregistered consumer with a daemon serving writes answers a non-null primer", async () => {
    const r = squealRepo();
    r.apply(r.pass());
    const daemon = await serveWrites(r);
    served.push(daemon);

    expect(r.store.consumers.get(r.consumer())).toBeNull();

    const answer = await prompt({ kind: "prompt", ...about(r) }, ocDeps());

    expect(answer.text).toMatch(/^SQUEAL · registered at revision 1\n/);
    expect(answer.primer).not.toBeNull();
    expect(answer.primer?.startsWith(PRIMER_OPENING)).toBe(true);
    expect(answer.primer).toContain(COMMAND);
    expect(answer.primer).not.toContain("Read the squeal skill");
    expect(daemon.batches.length).toBeGreaterThan(0);
    expect(r.store.consumers.get(r.consumer())).not.toBeNull();
  });

  it("first prompt on an unregistered consumer with a daemon serving writes and a HandOff answers a non-null primer", async () => {
    const r = squealRepo();
    r.apply(r.pass());
    const daemon = await serveWrites(r);
    served.push(daemon);
    const handOff = new HandOff();

    const answer = await prompt({ kind: "prompt", ...about(r) }, ocDeps(handOff));
    handOff.settle(true);
    await handOff.sent();

    expect(answer.text).toMatch(/^SQUEAL · registered at revision 1\n/);
    expect(answer.primer).not.toBeNull();
    expect(answer.primer?.startsWith(PRIMER_OPENING)).toBe(true);
    expect(answer.primer).toContain(COMMAND);
    expect(daemon.batches.length).toBeGreaterThan(0);
    expect(r.store.consumers.get(r.consumer())).not.toBeNull();
  });

  it("outside Git answers { text: null }", async () => {
    expect(await prompt({ kind: "prompt", ...about(outsideGit()) }, ocDeps())).toEqual({
      text: null,
    });
  });

  it("in a repository with no store and no squeal config answers null text and null primer", async () => {
    const repo = fakeRepo();
    const answer = await prompt({ kind: "prompt", ...about(repo.main) }, ocDeps());
    expect(answer).toMatchObject({ text: null, primer: null });
  });

  it("in a repository with squeal.config.json but no store answers null text and null primer", async () => {
    const repo = fakeRepo();
    writeFileSync(join(repo.main, "squeal.config.json"), "{}\n");
    const answer = await prompt({ kind: "prompt", ...about(repo.main) }, ocDeps());
    expect(answer).toMatchObject({ text: null, primer: null });
  });
});
