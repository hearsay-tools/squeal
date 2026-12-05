import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { ANTIGRAVITY_PLUGIN_DIR, ANTIGRAVITY_SKILL } from "../../src/harness/antigravity/build.js";
import { PLUGIN_DIR } from "../../src/harness/claude-code/build.js";
import { CODEX_RUNTIME_DIR, CODEX_SKILL } from "../../src/harness/codex/build.js";
import { PI_PLUGIN_DIR, PI_SKILL } from "../../src/harness/pi/build.js";

/*
 * Row 026-108 S3 (#343 comment of 2026-12-01: a worker ran Vitest by hand
 * because step 7 says a result left unknown is one to run yourself): each
 * harness copy of the skill says that a file a lost remote left unknown is
 * not such a result, what the outage means, and the command that retries.
 * The Codex seed is a frozen runtime (0.1.368, hash-pinned in its
 * `runtime.json`, with no remote support) and keeps its own text.
 */

const COPIES = {
  "claude-code": join(PLUGIN_DIR, "skills/squeal"),
  antigravity: join(ANTIGRAVITY_PLUGIN_DIR, ANTIGRAVITY_SKILL),
  "codex-runtime": join(CODEX_RUNTIME_DIR, CODEX_SKILL),
  pi: join(PI_PLUGIN_DIR, PI_SKILL),
};

const LINE =
  'A file a lost remote left unknown (`unreachable`, `whenLost "not-run"`) is not one: the remote has no answer, not the test; `squeal retry <file>` asks Squeal to reach it again.';

describe("the skill on a file a lost remote left unknown (row 026-108 S3)", () => {
  it.each(Object.entries(COPIES))(
    "%s: step 7 says it is no hand run, and retry reaches it",
    (_, dir) => {
      const body = readFileSync(join(dir, "SKILL.md"), "utf8");
      const step = body.split("\n").find((l) => l.startsWith("7. **Run tests yourself only**"));
      expect(step).toContain(LINE);
      // After the cases that are hand runs, before the line about files no test reads.
      expect(step?.indexOf(LINE)).toBeGreaterThan(
        step?.indexOf("Squeal's run left a result unknown") ?? 0,
      );
      expect(step?.indexOf(LINE)).toBeLessThan(step?.indexOf("A SQUEAL line `No result for") ?? 0);
    },
  );
});
