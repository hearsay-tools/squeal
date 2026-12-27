// TEMPORARY (032-1051): a run, a pause, stop, start with nothing changed. Is a test needlessly run again?
// usage: restart-after-run.mjs <fresh repos per case> <name=binary or .mjs>...   (one process per binary)
import { execFile } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const [fresh, ...bins] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
await Promise.all(bins.map(async (b) => {
  const [name, bin] = b.split("=");
  const lead = bin.endsWith(".mjs") ? [process.execPath, bin] : [bin];
  let shown = 0;
  for (const link of [true, false])
    for (const pause of [0, 1000, 5000]) {
      const sum = { first: 0, edit: 0 }, again = { first: 0, edit: 0 }, n = { first: 0, edit: 0 };
      const before = { first: 0, edit: 0 };
      for (let i = 0; i < Number(fresh); i++) {
        const home = mkdtempSync("/tmp/rr-"), root = join(home, "repo"), log = join(home, "runs");
        const env = { PATH: process.env.PATH, HOME: home, TMPDIR: home, XDG_RUNTIME_DIR: home, SQUEAL_RUNNER_HOST: process.env.SQUEAL_RUNNER_HOST };
        const run = (cmd, ...args) => new Promise((r) => execFile(cmd, args, { cwd: root, env }, (e, out, err) => r({ code: e ? e.code : 0, text: out + err })));
        const squeal = (...a) => run(lead[0], ...lead.slice(1), ...a);
        const count = () => { try { return readFileSync(log, "utf8").length; } catch { return 0; } };
        mkdirSync(join(root, "src"), { recursive: true });
        const at = link ? join(home, "shared") : join(root, "node_modules");
        mkdirSync(join(at, "dep"), { recursive: true });
        writeFileSync(join(at, "dep/index.js"), "export default 1;");
        writeFileSync(join(at, "dep/package.json"), '{"name":"dep","version":"1.0.0","type":"module"}');
        writeFileSync(join(at, ".package-lock.json"), '{"packages":{"node_modules/dep":{"version":"1.0.0"}}}');
        if (link) symlinkSync(at, join(root, "node_modules"));
        writeFileSync(join(root, ".gitignore"), "node_modules\n");
        writeFileSync(join(root, "squeal.config.json"), '{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false}}');
        const put = (v) => writeFileSync(join(root, "a.test.mjs"), `import fs from "node:fs"; import test from "node:test"; import n from "dep"; fs.appendFileSync(${JSON.stringify(log)}, "x"); test("a", () => { if (n !== 1) throw Error("${v}"); });\n`);
        put("first");
        await run("chmod", "700", home); await run("git", "init", "-q"); await run("git", "add", "."); await run("git", "-c", "user.name=T", "-c", "user.email=t@example.org", "commit", "-qm", "x");
        await squeal("start");
        for (const kind of ["first", "edit"]) {
          if (kind === "edit") put("edit " + i);
          const base = kind === "first" ? 0 : count();
          const w = await squeal("status", "--wait", "30000", "a.test.mjs");
          if (w.code !== 0) console.log("ODD", name, link, pause, kind, w.text);
          await sleep(pause);
          await squeal("stop");
          const runs = count();
          before[kind] += runs - base;
          const s = await squeal("start");
          await squeal("status", "--wait", "30000", "a.test.mjs");
          await sleep(700);
          n[kind]++;
          if (count() > runs) again[kind]++;
          if (!s.text.includes("all 1 test file current")) sum[kind]++ || shown++ || console.log(`TEXT ${name} link=${link} pause=${pause} ${kind}\n${s.text}`);
        }
        await squeal("stop");
        rmSync(home, { recursive: true, force: true });
      }
      console.log(`RESTART ${name} link=${link} pause=${pause} n=${n.first}: start not "all current": first ${sum.first}, after an edit ${sum.edit}; ran again after the start: ${again.first}, ${again.edit}; runs before the stop: ${before.first}, ${before.edit}`);
    }
}));
