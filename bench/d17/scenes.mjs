// What the runner jobs do not show: `node scenes.mjs <arm> <install> <lane> <files> <out.json>`, started by job.sh.
// Each lane is a project of its own with Vitest 5.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { project, put } from "../runners/project.mjs";
import { now, sleep } from "../runners/side.mjs";
import { Kit, said, seconds } from "./kit.mjs";

const [arm, install, lane, count, out] = process.argv.slice(2);
const files = Number(count);
const plan = project("vitest", files, false);
const kit = new Kit({ arm, install, lane, out, total: files });
const { side, meter, first } = kit;

let version = 0;
const change = (i, broken) => put(first, plan.modulePath(i), plan.moduleText(i, broken, ++version));
const config = (more) => put(first, "squeal.config.json", `${JSON.stringify(more, null, 2)}\n`);
const LOOKUP = { baseline: { onStart: "lookup-only" } };

/** An edit and the wait for its result; without one in `limit` ms the cell holds the limit, and the table says so. */
async function edit(cell, i, broken, ask, limit = 120_000) {
  const name = `${broken ? "break" : "fix"}, ${cell}`;
  const used = meter.seconds();
  change(i, broken);
  const from = now();
  await side.toolCall("Edit", plan.modulePath(i), first);
  const args = ["status", "--wait", String(limit), ...ask];
  const reply = await side.squeal(args, { cwd: first, ms: limit + 60_000 });
  kit.cell(name, seconds(from));
  kit.cell(`processor seconds, ${name}`, meter.seconds() - used);
  if (reply.code !== (broken ? 1 : 0)) kit.wrong(name, `exit ${reply.code} ${reply.text}`);
}
const ofTest = (i) => [plan.testPath(i)];
const ofSource = (i) => [plan.modulePath(i)];

const LANES = {
  /** 200 test files run for a second and a half each; the agent edits something else meanwhile. */
  beside: {
    write() {
      put(first, "src/slow.js", "export const ms = 1500;\n");
      for (let i = 0; i < 200; i++) {
        const text = `import { expect, test } from "vitest";\nimport { ms } from "../src/slow.js";\nimport { f } from "../src/m${i}.js";\ntest("slow", async () => {\n  await new Promise((done) => setTimeout(done, ms));\n  expect(f(1)).toBe(${i + 2});\n});\n`;
        put(first, plan.testPath(i), text);
      }
    },
    async session() {
      for (let n = 0; n < 3; n++) {
        put(first, "src/slow.js", `export const ms = ${1501 + n};\n`);
        await side.toolCall("Edit", "src/slow.js", first);
        await sleep(4000);
        const before = await kit.open(first);
        const i = 205 + n;
        await edit("wait for the test while 200 others run", i, true, ofTest(i));
        await sleep(2000);
        await edit("wait for the source file while 200 others run", i, false, ofSource(i));
        const after = await kit.open(first);
        if (!(before > 20 && after > 20))
          kit.note(`not beside 200: ${before} before, ${after} after`);
        await kit.all(first, 0, "after the 200");
      }
    },
  },

  /** A program writes eight times a second into an ignored folder that one test lists. */
  writer: {
    write() {
      put(first, ".gitignore", "node_modules\n.tmp\n");
      put(first, "scratch/keep", "");
      const text = `import { readdirSync } from "node:fs";\nimport { join } from "node:path";\nimport { expect, test } from "vitest";\nimport { f } from "../src/m0.js";\ntest("lists", () => {\n  readdirSync(join(import.meta.dirname, "../scratch"), { recursive: true });\n  expect(f(1)).toBe(2);\n});\n`;
      put(first, plan.testPath(0), text);
    },
    async session() {
      const folder = join(first, "scratch/.tmp");
      let n = 0;
      const timer = setInterval(() => {
        const at = join(folder, `p${n++ % 5}`);
        rmSync(at, { recursive: true, force: true });
        mkdirSync(at, { recursive: true });
        writeFileSync(join(at, "x.js"), String(n));
      }, 125);
      try {
        await sleep(3000);
        const used = meter.seconds();
        const daemon = meter.look().daemon;
        await sleep(Number(process.env.SILENT ?? 30) * 1000);
        kit.cell("processor seconds in half a minute of writing, no edit", meter.seconds() - used);
        kit.cell("processor, of them the daemon", meter.look().daemon - daemon);
        for (let n = 0; n < (process.env.SILENT ? 0 : 8); n++) {
          const i = 20 + Math.floor(n / 2);
          await edit(
            "edit until its result while a program writes",
            i,
            n % 2 === 0,
            ofTest(i),
            40_000,
          );
          await sleep(2000);
        }
      } finally {
        clearInterval(timer);
      }
      const last = now();
      const seen = { at: null, said: [] };
      const watch = async (limit) => {
        let before = "";
        while (seconds(last) < limit) {
          const { json } = await side.status(first, [plan.testPath(0)]);
          const all = await side.counts(first);
          const text = JSON.stringify({ sel: json?.selection, missing: json?.missing, files: json?.testFiles, phases: json?.testFilesByPhase, all });
          if (text !== before) console.log("SEEN", arm, seconds(last).toFixed(1), text.slice(0, 1500));
          before = text;
          if (all?.passing === files) return seconds(last);
          await sleep(500);
        }
        return null;
      };
      if (process.env.SILENT) {
        let without = 0;
        let before = "";
        while (seconds(last) < 100) {
          const all = await side.counts(first);
          const { json } = await side.status(first, [plan.testPath(0)]);
          const at = seconds(last);
          const row = json?.testFiles ?? json?.selection?.testFiles;
          const text = `${all?.passing === files} ${JSON.stringify(json?.selection?.testFiles?.[0]?.state ?? row)} ${json?.selection?.testFiles?.[0]?.reason ?? ""}`.slice(0, 300);
          if (text !== before) console.log("TELLS", process.env.SIDE, at.toFixed(1), text);
          before = text;
          if (all?.passing !== files) without = at;
          await sleep(400);
        }
        console.log("SILENT", process.env.SIDE, process.env.SILENT, without > 99 ? "no result within 100 s" : `last moment without a result ${without.toFixed(1)}`);
      } else if (process.env.ASK === "no") kit.cell("UNASKED seconds after the last write", await watch(200));
      else {
        const asked = side.squeal(["run", "--all", "--wait", "200000"], { cwd: first, ms: 260_000 });
        kit.cell("ASKED seconds after the last write", await watch(200));
        const reply = await asked;
        console.log("ASK", arm, reply.code, (reply.ms / 1000).toFixed(1), reply.text.slice(0, 600));
      }
      const { text } = await side.squeal(["status", "--full", plan.testPath(0)], { cwd: first });
      console.log("FULL", arm, text.slice(0, 1500));
    },
  },

  /** Every fourth test file writes a file into the repository, with other bytes each time. */
  writes: {
    write() {
      for (let i = 0; i < files; i += 4) {
        const text = `import { mkdirSync, writeFileSync } from "node:fs";\nimport { join } from "node:path";\nimport { expect, test } from "vitest";\nimport { f } from "../src/m${i}.js";\ntest("writes", () => {\n  const made = join(import.meta.dirname, "../made");\n  mkdirSync(made, { recursive: true });\n  writeFileSync(join(made, "m${i}.json"), JSON.stringify({ at: Date.now(), v: f(1) }));\n  expect(f(1)).toBe(${i + 2});\n});\n`;
        put(first, plan.testPath(i), text);
      }
    },
    async session() {
      for (let n = 0; n < 8; n++) {
        const i = 20 + 4 * Math.floor(n / 2);
        await edit("edit until its result, the test writes a file", i, n % 2 === 0, ofTest(i));
        const used = meter.seconds();
        await sleep(20_000);
        kit.cell("processor seconds in the 20 s after it", meter.seconds() - used);
      }
      put(first, "src/core.js", "export const core = (x) => 1 + x;\n");
      const from = now();
      await side.toolCall("Edit", "src/core.js", first);
      const { ok, ended } = await kit.all(first, 0, "edit that reaches all");
      kit.cell("edit that reaches all tests, all results", ok ? (ended - from) / 1000 : null);
      const still = now();
      await kit.quiet(first, 120_000);
      kit.cell("from there until nothing runs", seconds(still));
      await kit.rest(30_000);
    },
  },

  /** Oxlint beside the tests, and two named check groups: one after each edit, one at Stop. */
  lint: {
    write() {
      const half = (from, to) =>
        Array.from({ length: to - from }, (_, k) => plan.testPath(from + k));
      const check = (name, at, from, to) => ({ name, at, runner: "vitest", tests: half(from, to) });
      config({
        ...LOOKUP,
        lint: { enabled: true, tools: ["oxlint"], include: ["**"] },
        checks: [check("quick", "edit", 0, files / 2), check("late", "stop", files / 2, files)],
      });
      put(first, ".oxlintrc.json", `${JSON.stringify({ rules: { "no-debugger": "error" } })}\n`);
    },
    async session() {
      for (let n = 0; n < 10; n++) {
        const path = plan.modulePath(90);
        const broken = n % 2 === 0;
        const used = meter.seconds();
        put(first, path, `${plan.moduleText(90, false, ++version)}${broken ? "debugger;\n" : ""}`);
        const from = now();
        let told = said(await side.toolCall("Edit", path, first), broken);
        while (!told && seconds(from) < 60) {
          await sleep(250);
          told = said(await side.toolCall("Read", path, first), broken);
        }
        if (!told) kit.wrong(`lint ${broken ? "fault" : "repair"} never told`);
        const what = `${broken ? "fault" : "repair"} until the agent is told of the lint result`;
        kit.cell(what, told ? seconds(from) : null);
        kit.cell("processor seconds, edit with a lint result", meter.seconds() - used);
        await sleep(1500);
      }
      for (let n = 0; n < 6; n++) {
        const i = 10 + Math.floor(n / 2);
        await edit("group after each edit, edit until its result", i, n % 2 === 0, ofTest(i));
      }
      await side.stop(first); // what is still to tell keeps an agent from its pause, and then the group waits
      await sleep(1500);
      for (let n = 0; n < 6; n++) {
        const i = files / 2 + 10 + Math.floor(n / 2);
        const broken = n % 2 === 0;
        change(i, broken);
        await side.toolCall("Edit", plan.modulePath(i), first);
        await sleep(2000);
        const from = now();
        const held = await side.stop(first);
        const ask = ["status", "--wait", "120000", plan.testPath(i)];
        const reply = await side.squeal(ask, { cwd: first, ms: 180_000 });
        const right = reply.code === (broken ? 1 : 0);
        const cell = `${broken ? "break" : "fix"}, group at Stop, from Stop until its result`;
        kit.cell(cell, right ? seconds(from) : null);
        if (!right)
          kit.wrong("group at Stop", `exit ${reply.code} ${reply.text} Stop said: ${held}`);
        await sleep(1500);
      }
    },
  },
};

const scene = LANES[lane];
plan.write(first);
config(LOOKUP);
scene.write();
kit.commit(plan.origin, lane);
await kit.measure(async () => {
  if (!(await kit.begin(first, "first run"))) return;
  await kit.quiet(first);
  await sleep(3000);
  await scene.session();
});
