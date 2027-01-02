// The scene of looks-eight.mjs with each call of git counted, which costs time of its own: read no time here. (032-1422)
import { execFileSync } from "node:child_process";
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { scene } from "./looks-eight.mjs";

const log = (s) => join(s.side.env.HOME, "git-calls.log");
const KINDS = ["status of all", "status of tracked files", "other"];
const kind = (line) =>
  !/ status /.test(` ${line} `) ? KINDS[2] : line.includes("--untracked-files=no") ? KINDS[1] : KINDS[0];
export default scene({
  write(s) {
    const real = execFileSync("sh", ["-c", "command -v git"], { encoding: "utf8" }).trim();
    const dir = join(s.side.env.HOME, "counted");
    mkdirSync(dir, { recursive: true });
    writeFileSync(log(s), "");
    writeFileSync(join(dir, "git"), `#!/bin/sh\necho "$*" >> '${log(s)}'\nexec '${real}' "$@"\n`);
    chmodSync(join(dir, "git"), 0o755);
    s.side.env.PATH = `${dir}:${s.side.env.PATH}`;
  },
  calls(s) {
    const all = new Map(KINDS.map((k) => [k, 0]));
    for (const line of readFileSync(log(s), "utf8").split("\n").filter(Boolean)) all.set(kind(line), all.get(kind(line)) + 1);
    return all;
  },
});
