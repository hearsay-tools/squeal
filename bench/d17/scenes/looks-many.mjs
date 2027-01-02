// A prompt, a turn end and an edit beside 30 worktrees with a session each. 6,000 more files in 1,000 folders. (032-1422)
import { sleep } from "../../runners/side.mjs";
import { fill, looked, memory, quiet, timed } from "./looks.mjs";

export default {
  files: 60,
  write: (s) => fill(s, 1000, 6),
  async run(s) {
    const { agent } = s;
    await agent.squeal("run", "--all", "--wait", 300_000);
    for (let n = 0; n < 30; n++) await s.another(`w${n}`);
    await quiet(s, 180_000);
    const idle = s.kit.meter.seconds();
    await sleep(60_000);
    s.row("a minute of rest: processor seconds", s.kit.meter.seconds() - idle);
    s.row("memory of the daemon and its store, MiB", memory(s));
    const used = s.kit.meter.seconds();
    for (let n = 0; n < 10; n++) {
      await timed(s, "prompt without news, ms", () => agent.prompt());
      await sleep(300);
      await timed(s, "turn end without news, ms", () => agent.stop());
      await sleep(300);
    }
    s.row("10 prompts and turn ends: processor seconds", s.kit.meter.seconds() - used);
    for (let n = 0; n < 6; n++) {
      const since = Date.now();
      await agent.edit(...s.module(3, n % 2 === 0));
      await s.until(() => s.results(since).has(s.test(3)), 60_000, 50);
      s.row("edit until its result", (s.results(since).get(s.test(3)) ?? null) / 1000 || null);
      await sleep(1500);
    }
    looked(s);
  },
};
