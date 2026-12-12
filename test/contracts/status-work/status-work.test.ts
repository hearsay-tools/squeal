import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { stored } from "./generate.js";

/*
 * Row 032-19: `work.jsonl` is what the TypeScript work-line renderers give now.
 * The generator sets `process.env.TZ` per case, which Node applies only on
 * a main thread, so it runs here as a child process. A change that moves
 * any output fails until the file is rewritten
 * (`pnpm exec tsx test/contracts/status-work/generate.ts --write`), and the
 * rewrite then fails `cargo test -p squeal-text` (tests/work_golden.rs) until the port follows.
 */

const GENERATOR = fileURLToPath(new URL("generate.ts", import.meta.url));

const caseOf = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind?: string; name?: string };
  return kind === undefined ? "the header" : `${kind} "${name}"`;
};

describe("status work golden file (row 032-19)", () => {
  it("work.jsonl is what the TypeScript functions give now", () => {
    const generated = execFileSync(process.execPath, ["--import", "tsx", GENERATOR], {
      encoding: "utf8",
      env: { ...process.env, TZ: "UTC" },
      maxBuffer: 64 * 1024 * 1024,
    });
    const committed = stored();
    if (generated === committed) return;
    const ours = generated.split("\n");
    const theirs = committed.split("\n");
    const differing = ours
      .map((line, i) => (line === theirs[i] ? null : caseOf(line)))
      .filter((d) => d !== null);
    expect.fail(
      `work.jsonl differs from the TypeScript functions (${theirs.length - 1} stored lines, ` +
        `${ours.length - 1} generated); differing: ` +
        `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
        "Rewrite it with `pnpm exec tsx test/contracts/status-work/generate.ts --write` " +
        "for a deliberate change, then follow it in `rust/crates/squeal-text`.",
    );
  }, 120_000);
});
