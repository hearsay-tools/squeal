import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { stored } from "./generate.js";

/*
 * Row 032-21: `detail.jsonl` is what the TypeScript detail and
 * configuration lines give now. The generator runs as a child process with
 * `LC_ALL=C`, so the `localeCompare` signs it records are the same on every
 * host. A change that moves any output fails until the file is rewritten
 * (`LC_ALL=C pnpm exec tsx test/contracts/status-detail/generate.ts --write`),
 * and the rewrite then fails `cargo test -p squeal-text` until the port follows.
 */

const GENERATOR = fileURLToPath(new URL("generate.ts", import.meta.url));

const caseOf = (line: string | undefined) => {
  if (line === undefined) return "(no line)";
  const { kind, name } = JSON.parse(line) as { kind?: string; name?: string };
  return kind === undefined ? "the header" : `${kind} "${name}"`;
};

describe("status detail golden file (row 032-21)", () => {
  it("detail.jsonl is what the TypeScript functions give now", () => {
    const generated = execFileSync(process.execPath, ["--import", "tsx", GENERATOR], {
      encoding: "utf8",
      env: { ...process.env, LC_ALL: "C", TZ: "UTC" },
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
      `detail.jsonl differs from the TypeScript functions (${theirs.length - 1} stored lines, ` +
        `${ours.length - 1} generated); differing: ` +
        `${differing.slice(0, 10).join(", ") || "only lines past the generated ones"}. ` +
        "Rewrite it with `LC_ALL=C pnpm exec tsx test/contracts/status-detail/generate.ts --write` " +
        "for a deliberate change, then follow it in `rust/crates/squeal-text`.",
    );
  }, 120_000);
});
