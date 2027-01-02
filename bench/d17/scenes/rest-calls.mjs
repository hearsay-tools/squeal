// The scene of rest-30-1000.mjs with each call of git counted, by phase, minute and worktree. Read no time here. (032-1429)
import { execFileSync } from "node:child_process";
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { scene } from "./rest-30-1000.mjs";

const log = (s) => join(s.side.env.HOME, "git-calls.log");
const phases = new Map();
export default scene(30, 1000, {
  write(s) {
    const real = execFileSync("sh", ["-c", "command -v git"], { encoding: "utf8" }).trim();
    const dir = join(s.side.env.HOME, "counted");
    mkdirSync(dir, { recursive: true });
    writeFileSync(log(s), "");
    writeFileSync(join(dir, "git"), `#!/bin/bash\nprintf '%s\\t%s\\t%s\\n' "$EPOCHSECONDS" "$PWD" "$*" >> '${log(s)}'\nexec '${real}' "$@"\n`);
    chmodSync(join(dir, "git"), 0o755);
    s.side.env.PATH = `${dir}:${s.side.env.PATH}`;
  },
  phase: (_s, name) => phases.set(name, Date.now() / 1000),
  end(s) {
    const counts = new Map();
    const trees = new Map();
    for (const line of readFileSync(log(s), "utf8").split("\n").filter(Boolean)) {
      const [at, cwd, args] = line.split("\t");
      const phase = [...phases].filter(([, from]) => from <= Number(at)).at(-1);
      if (!phase) continue;
      const minute = Math.floor((Number(at) - phase[1]) / 60);
      const words = (args ?? "").split(" ").filter((w, i, all) => !["-C", "-c", "--git-dir", "--work-tree"].includes(all[i - 1]) && !w.startsWith("-"));
      const tree = /-C (\S+)/.exec(args ?? "")?.[1] ?? cwd;
      const key = `${phase[0]} | git ${words[0]}${args.includes("--untracked-files=no") ? " tracked" : ""} | minute ${minute}`;
      counts.set(key, (counts.get(key) ?? 0) + 1);
      const own = `${phase[0]} | git calls by ${basename(tree)}`;
      trees.set(own, (trees.get(own) ?? 0) + 1);
    }
    for (const [key, n] of [...counts, ...trees]) s.row(key, n);
  },
});
