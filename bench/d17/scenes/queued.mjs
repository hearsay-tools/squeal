// An edited test waits behind a slow test of an earlier edit. How long, and what does the agent read meanwhile?
// node:test, where Squeal cannot stop the slow one. (032-1412)
const slow = (ms, n) =>
  `import test from "node:test";\n// ${n}\ntest("slow", async () => {\n  await new Promise((done) => setTimeout(done, ${ms}));\n});\n`;

export default {
  runner: "node-test",
  files: 6,
  write(s) {
    s.put(s.test(5), slow(10_000, 0));
  },
  async run(s) {
    const { agent } = s;
    await agent.squeal("run", "--all", "--wait", 120_000); // now its duration is known
    await agent.edit(s.test(5), slow(10_000, 1));
    await agent.work(1500);
    const since = Date.now();
    await agent.edit(...s.module(1, true));
    await agent.work(1000);
    const { text } = await agent.squeal("status");
    s.row("status names the test that runs before it", /queued behind/.test(text));
    await s.until(() => s.results(since).has(s.test(1)), 60_000);
    const took = s.results(since).get(s.test(1));
    s.row("edit until its result behind a test of 10 s", took === undefined ? null : took / 1000);
    const told = await agent.work(30_000, { until: (said) => said.includes("FAIL") });
    s.planted("the failure behind the slow test", told !== null);
    await agent.edit(...s.module(1));
    await agent.squeal("status", "--wait", 60_000, s.test(1));
  },
};
