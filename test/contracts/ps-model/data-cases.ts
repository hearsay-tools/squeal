import { hostOf, parseMark } from "../../../src/core/ps/processes.js";
import { storeProcessLines, storeProcessOf } from "../../../src/core/ps/store-processes.js";
import { stringify } from "./host.js";
import { measureLines } from "./measure-cases.js";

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
    ...measureLines(),
  ];
}
