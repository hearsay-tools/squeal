import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { runOpenCode } from "../helpers/opencode.js";
import { runPi } from "../helpers/pi.js";

// 032-1170, only for the rehearsal: the packages an installer left on the machine (R_PI, R_OC),
// in the real Pi and OpenCode with a scripted model.
const { R_PI = "", R_OC = "", TMPDIR = "", XDG_RUNTIME_DIR = "", PATH = "" } = process.env;
const env = { XDG_RUNTIME_DIR, PATH };

function repository(cwd: string) {
  const files = {
    "package.json": '{"name":"probe","private":true,"type":"module"}',
    ".gitignore": "node_modules\n",
    "squeal.config.json":
      '{"nodeTest":[{"name":"probe","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}',
    "a.mjs": "export const a = 1;\n",
    "a.test.mjs":
      'import test from "node:test"; import {a} from "./a.mjs"; test("flip",()=>{ if (a!==1) throw Error("NEWFAIL"); });\n',
  };
  mkdirSync(join(cwd, "node_modules"), { recursive: true });
  for (const [name, text] of Object.entries(files)) writeFileSync(join(cwd, name), text);
  const git = (...args: string[]) => execFileSync("git", args, { cwd, stdio: "ignore" });
  git("init", "-q");
  git("add", ".");
  git("-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-qm", "fixture");
}
const wait = (s: number) => ({ command: `sleep ${s}; echo waited`, description: "wait" });
const plan = (path: string) => [
  { tools: [{ name: "bash", arguments: wait(12) }] },
  { tools: [{ name: "write", arguments: { [path]: "a.mjs", content: "export const a = 2;\n" } }] },
  { tools: [{ name: "bash", arguments: wait(8) }] },
  { tools: [{ name: "bash", arguments: wait(1) }] },
  ...Array.from({ length: 6 }, () => ({ text: "done" })),
];
const told = (requests: unknown[]) => {
  const at = requests.findIndex((r) => JSON.stringify(r).includes("NEWFAIL"));
  console.log(`requests ${requests.length}, first with the failure ${at}`);
  if (at < 0) console.log(JSON.stringify(requests.at(-1)).slice(-4000));
  return at;
};

it("Pi", { timeout: 150_000 }, async () => {
  const cwd = mkdtempSync(join(TMPDIR, "pi-repo-"));
  repository(cwd);
  const run = await runPi({ mode: "rpc", prompts: ["work"], install: [R_PI], cwd, env, plan: plan("path"), timeoutMs: 120_000 });
  expect(run.exitCode, run.stderr).toBe(0);
  expect(run.events.some((e) => e.type === "extension_error")).toBe(false);
  expect(told(run.requests)).toBeGreaterThan(1);
});

it("OpenCode", { timeout: 150_000 }, async () => {
  const run = await runOpenCode({ mode: "serve", prompt: "work", install: [R_OC], env, setup: repository, plan: plan("filePath"), timeoutMs: 120_000 });
  expect(told(run.requests)).toBeGreaterThan(1);
});
