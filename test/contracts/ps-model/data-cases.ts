import { mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { antigravityInstalled } from "../../../src/core/ps/discover.js";
import { hostOf, parseMark } from "../../../src/core/ps/processes.js";
import { storeProcessLines, storeProcessOf } from "../../../src/core/ps/store-processes.js";
import { put, stringify } from "./host.js";
import { measureLines } from "./measure-cases.js";
import { readTree } from "./tree.js";

/*
 * Row 032-20: the pure stages over data: marks (`parseMark`), runner-host
 * command lines (`hostOf`), store-process command lines (`storeProcessOf`,
 * `storeProcessLines`), then the measure cases over two fixture samples.
 */

const MARKS = [
  "tok",
  "tok:",
  "tok:slow",
  "tok:slow:vitest#r1",
  "tok:#r2",
  "tok:fast#",
  ":x",
  "",
  "a:b:c#d#e",
];

const HOSTS: readonly (readonly string[])[] = [
  ["node", "/x/squeal.mjs", "runner-host", "/r", "--runner", "pytest"],
  ["node", "/x/squeal.mjs", "runner-host", "/r"],
  ["node", "/x/squeal.mjs", "runner-host", "/r", "--runner"],
  ["runner-host", "/r", "--runner", "a"],
  ["/usr/bin/ssh", "-T", "box", "cd /r && squeal runner-host /r --runner pytest"],
  ["ssh", "box", "squeal runner-host /r"],
  ["ssh", "squeal runner-host /r --runner x"],
  ["ssh", "box", "runner-host /r"],
  ["/usr/bin/ssh", "runner-host", "--runner", "a"],
  ["sshd", "box", " runner-host "],
  // One argument, both the program and the command: no target before it.
  ["x runner-host /ssh"],
  [],
];

const STORES: readonly (readonly string[])[] = [
  ["node", "/x/dist/cli/squeal.mjs", "store-process", "/r/.git", "--store", "code"],
  ["node", "/x/squeal", "store-process", "/r/.git"],
  ["node", "/x/squeal/dist/cli/index.js", "store-process", "/r/.git", "--store"],
  ["node", "squeal", "store-process"],
  ["node", "/x/other.mjs", "store-process", "/r/.git"],
  ["store-process", "/r/.git"],
  ["node", "/x/squeal.mjs", "daemon", "/r"],
];

function line(kind: string, input: unknown, output: unknown): object {
  return JSON.parse(stringify({ kind, name: kind, input, output })) as object;
}

/**
 * `antigravityInstalled(script)` (`discover.ts`, read by `flags.ts`): the
 * manifest beside an Antigravity install and its version, over manifests
 * under a temp dir written `$FIXTURE`.
 */
function antigravityLine(): object {
  const base = realpathSync(mkdtempSync(join(tmpdir(), "squeal-ps-antigravity-")));
  try {
    const manifest = (root: string, text: string) =>
      put(base, `${root}/.gemini/config/plugins/squeal/plugin.json`, text);
    manifest("g1", JSON.stringify({ version: "1.2.3" }));
    manifest("g2", JSON.stringify({ version: "" }));
    manifest("g3", JSON.stringify({ version: 7 }));
    manifest("g4", "{ not json");
    manifest("g6", "null");
    manifest("g7", '{"version":"\\ud800x"}');
    manifest("g8", `\ufeff${JSON.stringify({ version: "1.0.0" })}`);
    const scripts = [
      `${base}/g1/.gemini/config/plugins/squeal/dist/cli/squeal.mjs`,
      `${base}/g2/.gemini/antigravity-cli/plugin_data/squeal/versions/0.9/dist/cli/squeal.mjs`,
      `${base}/g3/.gemini/config/plugins/squeal/dist/x.mjs`,
      `${base}/g4/.gemini/config/plugins/squeal/dist/x.mjs`,
      `${base}/g5/.gemini/config/plugins/squeal/dist/x.mjs`,
      `${base}/g6/.gemini/config/plugins/squeal/dist/x.mjs`,
      `${base}/g7/.gemini/config/plugins/squeal/dist/x.mjs`,
      `${base}/g8/.gemini/config/plugins/squeal/dist/x.mjs`,
      `${base}/a/.gemini/b/.gemini/config/plugins/squeal/dist/x.mjs`,
      `${base}/g1/.gemini/config/plugins/squeal/x.mjs`,
      "/home/user/.claude/plugins/cache/hearsay/squeal/0.1.235/dist/cli/squeal.mjs",
    ];
    const line = stringify({
      kind: "antigravityInstalled",
      name: "antigravityInstalled",
      input: { tree: readTree(base), scripts },
      output: scripts.map(antigravityInstalled),
    });
    return JSON.parse(line.replaceAll(base, "$FIXTURE")) as object;
  } finally {
    rmSync(base, { recursive: true, force: true });
  }
}

export function dataLines(): object[] {
  const stores = STORES.map((args, i) => storeProcessOf(10 + i, args));
  return [
    line("parseMark", MARKS, MARKS.map(parseMark)),
    line("hostOf", HOSTS, HOSTS.map(hostOf)),
    line("storeProcessOf", STORES, stores),
    line("storeProcessLines", null, [
      storeProcessLines([]),
      storeProcessLines(stores.flatMap((s) => s ?? [])),
    ]),
    antigravityLine(),
    ...measureLines(),
  ];
}
