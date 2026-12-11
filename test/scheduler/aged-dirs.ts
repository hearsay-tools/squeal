import { readdirSync, statSync, utimesSync } from "node:fs";
import { join } from "node:path";

/**
 * Row 025-58: ages every directory under `root` (`.git` aside) changed in the
 * last few seconds, as a directory edited well before a start is. A start
 * that reads a listed directory changed within `RACY_WINDOW_MS` cannot tell a
 * later same-tick change from none, so the next start walks its lists
 * (`listing-snapshot.test.ts`). Setting the times moves the identity too, so
 * a test edits, then ages, then starts; never between a racing walk and the
 * start that must find what it raced.
 */
export function aged(root: string): void {
  const past = new Date(Date.now() - 60_000);
  const visit = (dir: string) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.isDirectory() && entry.name !== ".git") visit(join(dir, entry.name));
    }
    if (Date.now() - statSync(dir).mtimeMs < 5_000) utimesSync(dir, past, past);
  };
  visit(root);
}
