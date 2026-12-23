import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { meta, pair } from "./paired-fixture.js";

const { summarize } = await import("../../bench/summarize.mjs" as string);

export interface UsedCell {
  backend: string;
  errors: string[];
  lostCoverage?: Record<string, string[]>;
  final: [Record<string, unknown>];
}
/** The report of the paired fixture as a used-store pair, after `change` to each leg's cell. */
export function usedPair(change: (cell: UsedCell) => void) {
  const dir = mkdtempSync(join(tmpdir(), "bench-used-"));
  try {
    pair(dir);
    for (const c of meta.cells) {
      const file = join(dir, "cells", c.name, "cell.json");
      const cell = { ...JSON.parse(readFileSync(file, "utf8")), used: {} };
      change(cell);
      writeFileSync(file, JSON.stringify(cell));
    }
    const written = JSON.parse(readFileSync(join(dir, "meta.json"), "utf8"));
    for (const c of written.cells) c.used = "full";
    writeFileSync(join(dir, "meta.json"), JSON.stringify(written));
    return summarize(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
