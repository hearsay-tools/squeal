import { writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { connectionOf } from "../../../src/core/store/store.js";
import { rootFiles } from "../policy-facts/root-files.js";
import { dumpRows } from "../store/row-dump.js";
import { type Built, CASES } from "./cases.js";
import { policyFacts } from "./facts.js";
import { NOW, Scratch } from "./fixture.js";
import { statesSections } from "./sections.js";
import { slotProbes } from "./slot-probe.js";

/*
 * Row 032-13 (spec 032 D10, Slice 1b): `states.jsonl`, one line per case:
 * `{"kind":"states","name","input","output"}`. `input` holds the store's rows
 * as `test/contracts/store/rows.jsonl` types them, the worktree, the moment,
 * the daemon view, the host load, the harness processes found gone, each
 * worktree's policy facts (`facts.ts`) and the files at its root they are
 * computed from (`../policy-facts/root-files.ts`); `output` holds what `sections.ts`
 * makes of them. `status-states.test.ts` fails when the file drifts:
 * `pnpm exec tsx test/contracts/status-states/generate.ts --write`.
 */

const HERE = dirname(fileURLToPath(import.meta.url));
export const STATES_FILE = join(HERE, "states.jsonl");

/** The write markers' value: random on every write (`write-markers.ts`), pinned before the dump. */
const MARKER_VALUE = "00000000000000ff";

/** What a scratch path or worktree id reads as in the golden: no temporary path or real hash. */
const MAIN_ROOT = "/fixture/main";
const MAIN_ID = "1111111111111111";

export async function generateStatesContract(): Promise<string> {
  const lines: string[] = [];
  for (const entry of CASES) lines.push(await caseLine(entry.name, entry.build));
  return `${lines.join("\n")}\n`;
}

/**
 * How Rust reads stored fingerprints again (`FingerprintRules`). TypeScript reads its own
 * process's temp roots and Node's terminal-control pattern; no case's message holds a temp path or
 * a control sequence, so neither changes an output, and the declared pair stands in for them.
 */
const FINGERPRINT = { tempRoots: ["/tmp"], vt: "node24.21" } as const;

async function caseLine(name: string, build: (scratch: Scratch) => Built): Promise<string> {
  const scratch = new Scratch();
  const realNow = Date.now;
  // Repositories stamp rows with `Date.now()` (a check's `first_seen_at`); pinned to the case's moment.
  Date.now = () => NOW;
  // The slow slot's directory and the user's config are read from these: each case's own, empty.
  const env = { runtime: process.env.XDG_RUNTIME_DIR, config: process.env.XDG_CONFIG_HOME };
  process.env.XDG_RUNTIME_DIR = scratch.dir("squeal-xdg-");
  process.env.XDG_CONFIG_HOME = scratch.dir("squeal-config-");
  try {
    const built = build(scratch);
    const { repo, store } = built;
    const inputs = {
      worktreeId: repo.mainId,
      root: repo.main,
      now: built.now ?? NOW,
      daemon: built.daemon,
      load: built.load ?? { oneMinute: 1.5, cpus: 8 },
      pidNamespace: built.pidNamespace ?? null,
      fingerprint: FINGERPRINT,
    };
    const output = statesSections(store, inputs);
    const slot = output.slowSlot as { readonly permits: number } | undefined;
    const probes = slot === undefined ? {} : slotProbes(repo.commonDir, slot);
    built.release?.();
    const conn = connectionOf(store);
    const refs = conn
      .all(
        `SELECT project, test_path AS path FROM checks
         UNION SELECT project, path FROM test_file_keys
         UNION SELECT json_extract(f.value, '$.project'), json_extract(f.value, '$.path')
           FROM runs, json_each(runs.test_files) f ORDER BY 1, 2`,
      )
      .map((row) => ({ project: String(row.project), path: String(row.path) }));
    const roots = conn
      .all("SELECT root FROM worktrees ORDER BY root")
      .map((row) => String(row.root));
    const policies = Object.fromEntries(roots.map((root) => [root, policyFacts(root, refs)]));
    // Row 032-15: what Rust computes the facts from; the recorded facts stay as a cross-check.
    const files = Object.fromEntries(roots.map((root) => [root, rootFiles(root)]));
    conn.run("UPDATE meta SET value = ? WHERE key LIKE 'states-marker.%'", MARKER_VALUE);
    conn.run("UPDATE meta SET value = ? WHERE key = 'closure-writes'", MARKER_VALUE);
    store.close();
    const rows = dumpRows("store.sqlite", join(repo.commonDir, "squeal", "store.sqlite"), new Set())
      .map((line) => JSON.parse(line) as { table: string; row: unknown })
      .map(({ table, row }) => ({ table, row }));
    const input = {
      ...inputs,
      gone: built.gone ?? [],
      ...probes,
      policies,
      rootFiles: files,
      rows,
    };
    const line = JSON.stringify({ kind: "states", name, input, output });
    return pinned(line, [
      ...(built.others ?? []).map((o) => [o.root, `/fixture/${o.name}`, o.id, o.fixedId] as const),
      [repo.main, MAIN_ROOT, repo.mainId, MAIN_ID] as const,
    ]);
  } finally {
    restore("XDG_RUNTIME_DIR", env.runtime);
    restore("XDG_CONFIG_HOME", env.config);
    Date.now = realNow;
    scratch.dispose();
  }
}

function restore(name: string, value: string | undefined): void {
  if (value === undefined) delete process.env[name];
  else process.env[name] = value;
}

/** `line` with each scratch root and worktree id replaced by its fixed stand-in. */
function pinned(
  line: string,
  swaps: readonly (readonly [string, string, string, string])[],
): string {
  let out = line;
  for (const [root, fixedRoot, id, fixedId] of swaps) {
    out = out.split(root).join(fixedRoot).split(id).join(fixedId);
  }
  if (out.includes(tmpdir()) || out.includes("squeal-states-"))
    throw new Error(`a scratch path is left in ${out}`);
  return reordered(out);
}

/**
 * `line` with each table's rows in the order of their pinned text. The dump orders a table's
 * rows by their values, so a scratch worktree id, a random hash, would order two worktrees' rows
 * differently from run to run; their fixed ids order them the same every time.
 */
function reordered(line: string): string {
  const parsed = JSON.parse(line) as { input: { rows: { table: string }[] } };
  const tables = [...new Set(parsed.input.rows.map((r) => r.table))];
  const text = (row: unknown) => JSON.stringify(row);
  parsed.input.rows = tables.flatMap((table) =>
    parsed.input.rows
      .filter((r) => r.table === table)
      .sort((a, b) => (text(a) < text(b) ? -1 : text(a) > text(b) ? 1 : 0)),
  );
  return JSON.stringify(parsed);
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const text = await generateStatesContract();
  if (process.argv.includes("--write")) writeFileSync(STATES_FILE, text);
  else process.stdout.write(text);
}
