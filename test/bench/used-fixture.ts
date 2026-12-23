import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { meta, pair } from "./paired-fixture.js";

const { summarize } = await import("../../bench/summarize.mjs" as string);

const ms = [{ ms: 5, attempts: [{}] }];
/** What each leg of a used-store pair measured. */
const used = () => ({
  before: { store: { bytes: 5e9 }, code: { bytes: 2e9 } },
  firstMessage: ms,
  listed: ms,
  locks: { samples: 9, maxMs: 40, over250ms: 0 } as object,
});

export interface UsedCell {
  sampleMs?: number;
  used: Partial<ReturnType<typeof used>>;
  backend: string;
  errors: string[];
  lostCoverage?: Record<string, string[]>;
  final: [Record<string, unknown>];
}
/**
 * The report of the paired fixture as a used-store pair, after `change` to each leg's cell and
 * `damage` to its folder.
 */
export function usedPair(
  change: (cell: UsedCell) => void,
  damage: (path: string, backend: string) => void = () => {},
) {
  const dir = mkdtempSync(join(tmpdir(), "bench-used-"));
  try {
    pair(dir);
    for (const c of meta.cells) {
      const file = join(dir, "cells", c.name, "cell.json");
      const cell = { ...JSON.parse(readFileSync(file, "utf8")), sampleMs: 500, used: used() };
      if (cell.logs) cell.logs.store.longWriteHoldsMs = [300];
      change(cell);
      writeFileSync(file, JSON.stringify(cell));
      damage(join(dir, "cells", c.name), c.backend);
    }
    const written = JSON.parse(readFileSync(join(dir, "meta.json"), "utf8"));
    for (const c of written.cells) c.used = "full";
    writeFileSync(join(dir, "meta.json"), JSON.stringify(written));
    return summarize(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
