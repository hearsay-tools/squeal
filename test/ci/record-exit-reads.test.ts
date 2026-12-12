import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { project, temp } from "../runners/node-test/ci-record-kit.js";
import { ENTRY, inside, run, SLOW, STALL, until } from "./record-exit-kit.js";

/*
 * Row 018-107 (review 0.1.803-r2 B6, spec 018 D30, D20.2): `ci record`
 * certifies each hooked read against the file after the command; every
 * such end read is taken in a child under the endpoint hashing's limit,
 * never in `ci record`'s own process. The command reads `stall.txt`, whose
 * every read after it never ends (`stall-read.mjs`), in `ci record`'s
 * process too. Tracked or untracked, the second endpoint hashes stall on
 * it and give up; when `HEAD` moved, there are none, and the end reads'
 * own child gives up. Each time the process exits with the command's code
 * soon after the limit, leaves no process behind, and the part counts
 * `stall.txt` as touched (D31), never certified.
 */

/** A node:test file whose passing test reads `stall.txt`'s metadata, after `before` runs. */
function passing(before = "") {
  return {
    "test/one.test.mjs": [
      'import { execFileSync } from "node:child_process";',
      'import { existsSync } from "node:fs";',
      'import { test } from "node:test";',
      `test("reads stall.txt", () => { ${before}if (!existsSync("stall.txt")) throw new Error("none"); });`,
      "",
    ].join("\n"),
    "squeal.config.json": `${JSON.stringify({ nodeTest: [{ name: "unit", include: ["test/*.test.mjs"] }] })}\n`,
  };
}
/** Moves `HEAD` during the command. */
const COMMIT =
  'execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "moved"]); ';
const STALLED = "stall.txt";

/** `root` recorded with every later read of `stall.txt` stalled, and a 1 s floor. */
function stalled(root: string) {
  const fifo = join(temp(), "fifo");
  execFileSync("mkfifo", [fifo]);
  const env = {
    ...process.env,
    NODE_OPTIONS: `--import ${STALL}`,
    SQUEAL_TEST_STALL_FIFO: fifo,
    SQUEAL_TEST_HASHING_FLOOR_MS: "1000",
  };
  return run(ENTRY, root, env, 30_000);
}

describe.skipIf(process.platform === "win32")("ci record's end reads of a stalled file", () => {
  it("gives up with the endpoint hashes on a tracked file, and touches it", SLOW, async () => {
    const root = project({ ...passing(), [STALLED]: "tracked\n" });
    const ran = await stalled(root);
    expect(ran.signal, ran.stderr).toBeNull();
    // The test passed: node --test's code, not Squeal's (D20.2).
    expect(ran.code, ran.stderr).toBe(0);
    expect(ran.stderr).not.toContain("SYNC_FALLBACK_REOPEN");
    expect(ran.stderr).toMatch(/no endpoint hashes: hashing the checkout passed its limit/);
    const [part] = ran.parts;
    expect(part?.header.runner).toBe("node-test");
    expect(part?.stable).toBeUndefined();
    expect(part?.touched).toEqual(expect.arrayContaining([STALLED]));
    expect(JSON.stringify(part?.evidence ?? {})).not.toContain(STALLED);
    expect(ran.ms).toBeLessThan(20_000);
    expect(await until(() => inside(root).length === 0, 3000), `left: ${inside(root)}`).toBe(true);
  });

  it("gives up with the endpoint hashes on an untracked file, and touches it", SLOW, async () => {
    const root = project(passing());
    writeFileSync(join(root, STALLED), "untracked\n");
    const ran = await stalled(root);
    expect(ran.signal, ran.stderr).toBeNull();
    expect(ran.code, ran.stderr).toBe(0);
    expect(ran.stderr).not.toContain("SYNC_FALLBACK_REOPEN");
    expect(ran.stderr).toMatch(/no endpoint hashes: hashing the checkout passed its limit/);
    const [part] = ran.parts;
    expect(part?.header.runner).toBe("node-test");
    expect(part?.stable).toBeUndefined();
    expect(part?.touched).toEqual(expect.arrayContaining([STALLED]));
    expect(JSON.stringify(part?.evidence ?? {})).not.toContain(STALLED);
    expect(ran.ms).toBeLessThan(20_000);
    expect(await until(() => inside(root).length === 0, 3000), `left: ${inside(root)}`).toBe(true);
  });

  it(
    "gives up with the end reads' own child when HEAD moved, and touches the file",
    SLOW,
    async () => {
      const root = project(passing(COMMIT));
      writeFileSync(join(root, STALLED), "untracked\n");
      const ran = await stalled(root);
      expect(ran.signal, ran.stderr).toBeNull();
      expect(ran.code, ran.stderr).toBe(0);
      expect(ran.stderr).not.toContain("SYNC_FALLBACK_REOPEN");
      expect(ran.stderr).toMatch(/no endpoint hashes: HEAD moved during the command/);
      expect(ran.stderr).toMatch(/no end reads: hashing the checkout passed its limit/);
      const [part] = ran.parts;
      expect(part?.header.runner).toBe("node-test");
      expect(part?.touched).toEqual(expect.arrayContaining([STALLED]));
      expect(JSON.stringify(part?.evidence ?? {})).not.toContain(STALLED);
      expect(ran.ms).toBeLessThan(20_000);
      expect(await until(() => inside(root).length === 0, 3000), `left: ${inside(root)}`).toBe(
        true,
      );
    },
  );
});
