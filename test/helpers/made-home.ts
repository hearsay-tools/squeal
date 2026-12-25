// A HOME that a test makes for processes it does not hold, such as the daemons
// an installer starts: what still runs in it at the end is ended and named,
// and the folder goes. Node also runs this file by itself, as the guard of one
// HOME (see `guard`), so it imports nothing but Node's own modules.
import { execFileSync, spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { lstatSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";

// `runtime` is for XDG_RUNTIME_DIR. Its name is random, and a native daemon
// keeps that variable alone: its environment has no HOME. `node` tells the
// folder from one made later at its path, which can get the same inode.
export type Home = { home: string; runtime: string; node: string };
type Process = { pid: number; start: string; name: string };

const NAME = /^sq-[\w-]+-\w{6}$/;

function nodeOf(path: string) {
  const at = lstatSync(path, { bigint: true, throwIfNoEntry: false });
  return at?.isDirectory() ? `${at.dev}:${at.ino}:${at.birthtimeNs}` : undefined;
}

export function make(prefix: string): Home {
  const home = realpathSync(mkdtempSync(`/tmp/${prefix}`));
  const runtime = join(home, `run-${randomBytes(6).toString("hex")}`);
  return { home, runtime, node: nodeOf(home) as string };
}

// Only the folder this fixture made: no link, and not another one at its path.
export function remove({ home, node }: Home) {
  const made = NAME.test(basename(home)) && dirname(home) === realpathSync("/tmp");
  if (made && nodeOf(home) === node) rmSync(home, { recursive: true, force: true });
}

// This process, when its environment holds one of the fixture's own entries
// whole. "unread" when that cannot be told, undefined when it is another's.
function read(pid: number, { home, runtime }: Home, proc: string): Process | "unread" | undefined {
  if (!home || !runtime || pid === process.pid) return;
  try {
    if (lstatSync(join(proc, `${pid}`)).uid !== process.getuid?.()) return;
    const env = readFileSync(join(proc, `${pid}/environ`), "utf8").split("\0");
    if (!env.includes(`HOME=${home}`) && !env.includes(`XDG_RUNTIME_DIR=${runtime}`)) return;
    const stat = readFileSync(join(proc, `${pid}/stat`), "utf8");
    // The fields after the command, which may hold spaces and brackets itself.
    const [state, ...rest] = stat.slice(stat.lastIndexOf(")") + 2).split(" ");
    if (state === "Z") return;
    const command = readFileSync(join(proc, `${pid}/cmdline`), "utf8");
    const name = `${pid} ${command.replaceAll("\0", " ").slice(0, 200)}`;
    return { pid, start: rest[18] as string, name };
  } catch (e) {
    const { code } = e as NodeJS.ErrnoException;
    return code === "ENOENT" || code === "ESRCH" ? undefined : "unread";
  }
}

// The processes of this HOME. `unproven` names those that only mention it
// where no environment can be read: a test fails on them, nothing ends them.
export function running(of: Home, proc = "/proc") {
  const own: Process[] = [];
  let unproven: string[] = [];
  const unread = new Set<number>();
  let pids: number[] | undefined;
  try {
    pids = readdirSync(proc)
      .filter((n) => /^\d+$/.test(n))
      .map(Number);
  } catch {}
  for (const pid of pids ?? []) {
    const found = read(pid, of, proc);
    if (found === "unread") unread.add(pid);
    else if (found) own.push(found);
  }
  if (of.home && (!pids?.length || unread.size > 0)) {
    const text = execFileSync("ps", ["axeww", "-o", "pid=,command="], {
      encoding: "utf8",
      maxBuffer: 1 << 28,
    });
    unproven = text
      .split("\n")
      .filter((line) => line.split(/[\s=:'"]/).some((w) => `${w}/`.startsWith(`${of.home}/`)))
      .filter((line) => !pids?.length || unread.has(Number.parseInt(line, 10)))
      .map((line) => line.trim().slice(0, 200));
  }
  return { own, unproven };
}

// Signals the process that was found, not a later one with its number.
export function signal(found: Process, of: Home, name: NodeJS.Signals, proc = "/proc") {
  const now = read(found.pid, of, proc);
  if (!now || now === "unread" || now.start !== found.start) return false;
  try {
    process.kill(found.pid, name);
    return true;
  } catch {
    return false;
  }
}

// Waits until nothing runs in this HOME. Names what still did after `wait`
// milliseconds, and ends it: a daemon stops itself on SIGTERM.
export async function end(of: Home, wait = 10_000, proc = "/proc") {
  const quiet = async (ms: number) => {
    for (const by = Date.now() + ms; ; await delay(50)) {
      const now = running(of, proc);
      if (now.own.length + now.unproven.length === 0 || Date.now() >= by) return now;
    }
  };
  const left = await quiet(wait);
  for (const name of ["SIGTERM", "SIGKILL"] as const) {
    const { own } = running(of, proc);
    if (own.length === 0) break;
    for (const found of own) signal(found, of, name, proc);
    await quiet(3000);
  }
  return [...left.own.map((p) => p.name), ...left.unproven];
}

// Squeal kills a run whose files change, and then no cleanup runs. This process
// outside the run sees its pipe close without a word, and cleans up instead.
export function guard(of: Home) {
  const child = spawn(process.execPath, [fileURLToPath(import.meta.url), "guard"], {
    detached: true,
    stdio: ["pipe", "ignore", "ignore"],
    env: { PATH: "/usr/bin:/bin" },
  });
  child.unref();
  child.stdin.on("error", () => {});
  child.stdin.write(`${JSON.stringify(of)}\n`);
  return { child, done: () => child.stdin.end("done\n") };
}

if (process.argv[1] === fileURLToPath(import.meta.url) && process.argv[2] === "guard") {
  let said = "";
  for await (const part of process.stdin) said += part;
  const [of, done] = said.split("\n");
  if (of && done !== "done") {
    const home = JSON.parse(of) as Home;
    await end(home, 0);
    remove(home);
  }
}

// A HOME for one test. `close` ends and names what outlived the test. It
// releases the guard first, so that never acts beside or after it.
export function madeHome(prefix: string) {
  const of = make(prefix);
  const { child, done } = guard(of);
  const close = async () => {
    done();
    const left = await end(of);
    remove(of);
    return left;
  };
  return { ...of, child, close };
}
