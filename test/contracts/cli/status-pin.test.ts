import { execFile } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { promisify } from "node:util";
import { describe, expect, it, vi } from "vitest";
import { squealBin } from "../../helpers/squeal-bin.js";
import { NOW } from "../../status/slow-tier-seed.js";
import { binaryOf } from "../binary-gaps.js";
import { sharedRecipe } from "./status-shared.js";

const bin = squealBin();

// Rust must release the WAL before the wait. TypeScript still probes inside its read.
describe.skipIf(!bin || binaryOf() !== "rust")("pathless status pin boundary (032-49)", () => {
  function status(root: string, flags: string[]) {
    const cwd = join(root, "nested");
    mkdirSync(cwd, { recursive: true });
    return promisify(execFile)(bin as string, ["status", ...flags], {
      cwd,
      env: { HOME: root, PATH: root, N_PREFIX: root, SQUEAL_TEST_NOW_MS: String(NOW) },
      timeout: 8000,
    });
  }

  it("resets the scratch WAL while the PATH shim waits and keeps the original snapshot", async () => {
    const root = sharedRecipe("mixed", "v99.2.3")();
    writeFileSync(
      join(root, "node"),
      `#!/bin/sh
[ "$1" = -p ] || exit 1
echo "$PWD" >> "$HOME/probes"
while [ ! -f "$HOME/release" ]; do /bin/sleep 0.01; done
printf 'v99.2.3\\n%s/node\\n' "$HOME"
`,
      { mode: 0o755 },
    );
    const writer = new DatabaseSync(join(root, ".git/squeal/store.sqlite"));
    try {
      writer.exec("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; PRAGMA busy_timeout=0");
      writer.exec("INSERT INTO meta VALUES ('pin-test', 'first')");
      const resetWhileBlocked = async () => {
        try {
          await vi.waitFor(() => expect(existsSync(join(root, "probes"))).toBe(true), {
            interval: 5,
            timeout: 5000,
          });
          writer.exec("UPDATE revisions SET number=3 WHERE number=2");
          return writer.prepare("PRAGMA wal_checkpoint(TRUNCATE)").get();
        } finally {
          writeFileSync(join(root, "release"), "");
        }
      };
      const [{ stdout }, reset] = await Promise.all([
        status(root, ["--json"]),
        resetWhileBlocked(),
      ]);
      expect(reset).toEqual({ busy: 0, log: 0, checkpointed: 0 });
      expect(readFileSync(join(root, "probes"), "utf8")).toBe(`${root}\n`);
      expect(JSON.parse(stdout)).toMatchObject({
        revision: 2,
        shared: { node: { pin: { state: "pinned", wanted: "99.2.3" } } },
      });
    } finally {
      writer.close();
    }
  }, 15000);

  it.each(["agreement", "no ref"])("does not start Node on %s", async (gate) => {
    const root =
      gate === "agreement"
        ? sharedRecipe("same", "v99.2.3")()
        : sharedRecipe("mixed", "v99.2.3", { shared: {} })();
    writeFileSync(join(root, "node"), '#!/bin/sh\necho called >> "$HOME/probes"\n', {
      mode: 0o755,
    });
    for (const flags of [["--json"], ["--full"]]) await status(root, flags);
    expect(existsSync(join(root, "probes"))).toBe(false);
  });
});
